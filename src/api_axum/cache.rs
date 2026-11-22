//! Cache for the answers of the axum endpoints.
//!
//! An answer is passed on to the client piece by piece. While it passes, a
//! copy is collected, as long as it stays below `cache-max-size`. Only
//! answers below that size are stored. A bigger answer is never held in
//! memory as a whole and is never stored, so streamed answers stay streams.

use super::AppState;
use crate::api::cache::GenericCache;
use axum::{
    body::{Body, Bytes, HttpBody},
    extract::State,
    http::{HeaderValue, Method, Request, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use futures::StreamExt;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Marker in the extensions of an answer that must not be stored in the
/// cache, e.g. because it has headers that the cache does not keep.
#[derive(Clone, Copy, Debug)]
pub struct DoNotCache;

/// Max size of a request body with parameters
const MAX_REQUEST_BODY: usize = 2 * 1024 * 1024;

/// Bring parameters of a query string or form body into a fixed order,
/// so the order in which a client sends them does not matter.
/// The order of repeated keys is kept.
fn normalize_form(raw: &str) -> String {
    let mut pairs: Vec<(String, String)> = url::form_urlencoded::parse(raw.as_bytes())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish()
}

/// Bring the parameters of a json body into a fixed order
fn normalize_json(raw: &[u8]) -> Option<String> {
    let map: BTreeMap<String, serde_json::Value> = serde_json::from_slice(raw).ok()?;
    serde_json::to_string(&map).ok()
}

fn normalize_body(content_type: &str, body: &[u8]) -> String {
    if content_type.starts_with("application/json") {
        if let Some(normalized) = normalize_json(body) {
            return format!("json\n{}", normalized);
        }
    } else if content_type.starts_with("application/x-www-form-urlencoded") {
        return format!("form\n{}", normalize_form(&String::from_utf8_lossy(body)));
    }
    format!("raw\n{}", String::from_utf8_lossy(body))
}

fn compute_cache_key(path: &str, query: &str, body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalize_form(query).as_bytes());
    hasher.update(b"\n");
    hasher.update(body.as_bytes());
    let result = hasher.finalize();
    let hash_string = hex::encode(result);
    // "cache2": the format of the stored value changed
    format!("cache2:{}:{}", path, hash_string)
}

/// Stored value: content type, content disposition (may be empty) and
/// body, split by line breaks. The body is stored as it is.
fn encode_entry(content_type: &str, disposition: &str, body: &str) -> String {
    let mut value = String::with_capacity(content_type.len() + disposition.len() + body.len() + 2);
    value.push_str(content_type);
    value.push('\n');
    value.push_str(disposition);
    value.push('\n');
    value.push_str(body);
    value
}

fn decode_entry(value: String) -> Option<Response> {
    let end_content_type = value.find('\n')?;
    let end_disposition = end_content_type + 1 + value[end_content_type + 1..].find('\n')?;
    let content_type = HeaderValue::from_str(&value[..end_content_type]).ok()?;
    let disposition = &value[end_content_type + 1..end_disposition];
    let disposition = if disposition.is_empty() {
        None
    } else {
        Some(HeaderValue::from_str(disposition).ok()?)
    };
    // the body is not copied
    let body = Bytes::from(value.into_bytes()).slice(end_disposition + 1..);
    let mut response = Response::new(Body::from(body));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, content_type);
    if let Some(disposition) = disposition {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, disposition);
    }
    Some(response)
}

fn store(cache: GenericCache, key: String, content_type: String, disposition: String, body: Vec<u8>) {
    // the cache works with text
    if let Ok(body) = String::from_utf8(body) {
        tokio::task::spawn_blocking(move || {
            cache.set(&key, &encode_entry(&content_type, &disposition, &body));
        });
    }
}

struct Tee {
    stream: axum::body::BodyDataStream,
    /// Copy of the answer so far, None if it got too big or failed
    buffer: Option<Vec<u8>>,
    max_size: usize,
    cache: GenericCache,
    key: String,
    content_type: String,
    disposition: String,
}

// Cache middleware
pub async fn cache_layer(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let query = req.uri().query().unwrap_or("").to_string();
    let method = req.method().clone();

    let (cache_key, req) = if method == Method::POST {
        let (parts, body) = req.into_parts();
        let bytes = match axum::body::to_bytes(body, MAX_REQUEST_BODY).await {
            Ok(b) => b,
            Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        };
        let content_type = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let key = compute_cache_key(&path, &query, &normalize_body(content_type, &bytes));
        let req = Request::from_parts(parts, Body::from(bytes));
        (key, req)
    } else {
        let key = compute_cache_key(&path, &query, "");
        (key, req)
    };

    // Try to get from cache
    if let Some(cached) = state.cache.get(&cache_key) {
        if let Some(response) = decode_entry(cached) {
            state.registry.cache_hits.inc();
            return response;
        }
    }

    // Get response from handler
    let response = next.run(req).await;
    state.registry.cache_misses.inc();

    let max_size = state.config.cache_max_size;
    if response.status() != StatusCode::OK
        || !state.cache.is_enabled()
        || max_size == 0
        || response.extensions().get::<DoNotCache>().is_some()
    {
        return response;
    }

    let (parts, body) = response.into_parts();
    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    let disposition = parts
        .headers
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    // An answer that is complete in memory already and small enough:
    // keep it as it is, so that its length is sent to the client.
    if let Some(size) = body.size_hint().exact() {
        if size as usize > max_size {
            return Response::from_parts(parts, body);
        }
        return match axum::body::to_bytes(body, max_size).await {
            Ok(bytes) => {
                store(state.cache, cache_key, content_type, disposition, bytes.to_vec());
                Response::from_parts(parts, Body::from(bytes))
            }
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }

    // A stream: pass every piece on at once and collect a copy on the way
    let tee = Tee {
        stream: body.into_data_stream(),
        buffer: Some(Vec::new()),
        max_size,
        cache: state.cache,
        key: cache_key,
        content_type,
        disposition,
    };
    let stream = futures::stream::unfold(tee, |mut tee| async move {
        match tee.stream.next().await {
            Some(Ok(chunk)) => {
                let fits = tee
                    .buffer
                    .as_ref()
                    .map(|buffer| buffer.len() + chunk.len() <= tee.max_size)
                    .unwrap_or(false);
                if fits {
                    if let Some(buffer) = tee.buffer.as_mut() {
                        buffer.extend_from_slice(&chunk);
                    }
                } else {
                    // too big for the cache, forget what was collected
                    tee.buffer = None;
                }
                Some((Ok(chunk), tee))
            }
            Some(Err(err)) => {
                tee.buffer = None;
                Some((Err(err), tee))
            }
            None => {
                if let Some(buffer) = tee.buffer.take() {
                    store(
                        tee.cache.clone(),
                        tee.key.clone(),
                        tee.content_type.clone(),
                        tee.disposition.clone(),
                        buffer,
                    );
                }
                None
            }
        }
    });
    Response::from_parts(parts, Body::from_stream(stream))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_of_parameters_does_not_change_the_key() {
        let a = compute_cache_key("/json/stations", "limit=10&offset=0", "");
        let b = compute_cache_key("/json/stations", "offset=0&limit=10", "");
        assert_eq!(a, b);
        let c = compute_cache_key("/json/stations", "offset=1&limit=10", "");
        assert_ne!(a, c);
        let d = compute_cache_key("/json/tags", "limit=10&offset=0", "");
        assert_ne!(a, d);
    }

    #[test]
    fn encoding_of_parameters_does_not_change_the_key() {
        let a = compute_cache_key("/x", "order=name%20x", "");
        let b = compute_cache_key("/x", "order=name+x", "");
        assert_eq!(a, b);
    }

    #[test]
    fn repeated_keys_keep_their_order() {
        // the first value of a repeated key is the one that is used
        let a = compute_cache_key("/x", "limit=1&limit=2", "");
        let b = compute_cache_key("/x", "limit=2&limit=1", "");
        assert_ne!(a, b);
    }

    #[test]
    fn order_inside_a_body_does_not_change_the_key() {
        let json_a = normalize_body("application/json", br#"{"limit":10,"order":"name"}"#);
        let json_b = normalize_body("application/json; charset=utf-8", br#"{ "order":"name", "limit":10 }"#);
        assert_eq!(json_a, json_b);
        let form_a = normalize_body("application/x-www-form-urlencoded", b"limit=10&order=name");
        let form_b = normalize_body("application/x-www-form-urlencoded", b"order=name&limit=10");
        assert_eq!(form_a, form_b);
        // a json body and a form body are different requests
        assert_ne!(json_a, form_a);
    }

    #[test]
    fn stored_entry_can_be_read_again() {
        let value = encode_entry("audio/mpegurl", "inline; filename=\"playlist.m3u\"", "line1\nline2\n");
        let response = decode_entry(value).unwrap();
        assert_eq!(response.headers()[header::CONTENT_TYPE], "audio/mpegurl");
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "inline; filename=\"playlist.m3u\""
        );

        let value = encode_entry("application/json", "", "[]");
        let response = decode_entry(value).unwrap();
        assert!(response.headers().get(header::CONTENT_DISPOSITION).is_none());

        // an entry in the old format is not used
        assert!(decode_entry("{\"content_type\":\"x\"}".to_string()).is_none());
    }
}
