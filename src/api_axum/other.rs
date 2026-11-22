//! All endpoints that have no own implementation in axum yet.
//!
//! They are answered by the same function as in rouille (`do_api_calls`),
//! so the logic exists once and the answers are the same. The answer is
//! built in memory. Endpoints with big answers get an own, streamed
//! implementation step by step (see `stations.rs`).
//!
//! Also here: what rouille does before every endpoint (client address,
//! blacklist, `OPTIONS`).

use super::AppState;
use super::cache::DoNotCache;
use crate::api::all_params::AllParameters;
use crate::api::api_response::ApiResponse;
use crate::api::parameters::RequestParameters;
use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::collections::HashMap;
use std::io::Read;
use std::net::SocketAddr;

/// Max size of a request body with parameters
const MAX_REQUEST_BODY: usize = 2 * 1024 * 1024;

/// Address of the client, the same way rouille determines it: the text of
/// the header `X-Forwarded-For` as it is, otherwise the address of the
/// connection. To be replaced by a function that knows the number of
/// trusted proxies (TODO.md, V-0).
pub fn client_ip(headers: &HeaderMap, addr: &SocketAddr) -> String {
    headers
        .get("X-Forwarded-For")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string())
        .unwrap_or_else(|| addr.ip().to_string())
}

/// `OPTIONS` is answered at once with 204 and the same headers as rouille.
/// Must run outside of the CORS layer, which would answer it with 200.
pub async fn options(req: Request<Body>, next: Next) -> Response {
    if req.method() != Method::OPTIONS {
        return next.run(req).await;
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("origin, x-requested-with, content-type, User-Agent"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET,POST"),
    );
    response
}

/// Runs before every endpoint: blacklisted addresses are rejected.
pub async fn front(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let remote_ip = client_ip(req.headers(), &addr);
    if state.config.api_ip_blacklist.contains(&remote_ip) {
        trace!("Rejected blacklisted IP request from: {}", remote_ip);
        return (
            StatusCode::FORBIDDEN,
            state.config.api_ip_blacklist_message.clone(),
        )
            .into_response();
    }
    next.run(req).await
}

fn insert_first(map: &mut HashMap<String, String>, key: String, value: String) {
    // the first value of a key is the one that counts
    map.entry(key).or_insert(value);
}

fn decode_form(raw: &[u8], map: &mut HashMap<String, String>) {
    for (key, value) in url::form_urlencoded::parse(raw) {
        insert_first(map, key.into_owned(), value.into_owned());
    }
}

/// Values of a json object as text, like rouille does it
fn decode_json(raw: &[u8], map: &mut HashMap<String, String>) {
    let values: HashMap<String, serde_json::Value> = match serde_json::from_slice(raw) {
        Ok(values) => values,
        Err(_) => {
            error!("unable to decode json");
            return;
        }
    };
    for (key, value) in values {
        let text = if let Some(value) = value.as_u64() {
            value.to_string()
        } else if let Some(value) = value.as_i64() {
            value.to_string()
        } else if let Some(value) = value.as_f64() {
            value.to_string()
        } else if let Some(value) = value.as_str() {
            value.to_string()
        } else if let Some(value) = value.as_bool() {
            value.to_string()
        } else if let Some(list) = value.as_array() {
            list.iter()
                .map(|item| item.as_str().map(|s| s.trim()).unwrap_or(""))
                .filter(|item| !item.is_empty())
                .collect::<Vec<&str>>()
                .join(",")
        } else {
            error!("unsupported value type in json");
            continue;
        };
        insert_first(map, key, text);
    }
}

/// Content type of an answer by the first part of the path
fn content_type_for_path(path: &str) -> (&'static str, Option<&'static str>) {
    match path.split('/').nth(1).unwrap_or("") {
        "html" | "" => ("text/html; charset=utf-8", None),
        format => super::stations::headers_for_format(format)
            .unwrap_or(("text/plain; charset=utf-8", None)),
    }
}

fn text_response(status: StatusCode, text: String) -> Response {
    (status, text).into_response()
}

/// Answer of an endpoint that is not cached: tell clients and proxies not to keep it
pub fn no_cache(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-store, must-revalidate"),
    );
    headers.insert(header::EXPIRES, HeaderValue::from_static("0"));
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    response.extensions_mut().insert(DoNotCache);
    response
}

/// The parameters of a request: values of the body (form or json, only for
/// POST) count before values of the query string. Also returns the content
/// type of the request without its parameters, `nothing` if there is none.
pub async fn read_parameters(
    req: Request<Body>,
    config: &crate::config::Config,
) -> Result<(AllParameters, String), Response> {
    let path = req.uri().path().to_string();
    let query = req.uri().query().unwrap_or("").to_string();
    let raw_url = if query.is_empty() {
        path
    } else {
        format!("{}?{}", path, query)
    };
    let content_type = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or("").trim().to_string())
        .unwrap_or_else(|| String::from("nothing"));

    let mut values: HashMap<String, String> = HashMap::new();
    if req.method() == Method::POST {
        let body = match axum::body::to_bytes(req.into_body(), MAX_REQUEST_BODY).await {
            Ok(body) => body,
            Err(_) => return Err(StatusCode::PAYLOAD_TOO_LARGE.into_response()),
        };
        match content_type.as_str() {
            "application/x-www-form-urlencoded" => decode_form(&body, &mut values),
            "application/json" => decode_json(&body, &mut values),
            "nothing" => {}
            _ => {
                return Err(text_response(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    String::from("Content-Type must be JSON or Form"),
                ));
            }
        }
    }
    decode_form(query.as_bytes(), &mut values);

    let params = RequestParameters::from_values(values);
    match AllParameters::from_request_parameters(raw_url, &params, config) {
        Ok(all_params) => Ok((all_params, content_type)),
        Err(err) => Err(text_response(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
    }
}

pub async fn endpoint_other(
    State(appstate): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request<Body>,
) -> Response {
    let method = req.method().clone();
    if method != Method::GET && method != Method::POST {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = req.uri().path().to_string();
    // the old form /v2/<format>/url/<uuid> is not supported anymore
    if path.starts_with("/v2/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let headers = req.headers().clone();
    let base_url = headers
        .get("X-Forwarded-Host")
        .or(headers.get(header::HOST))
        .and_then(|value| value.to_str().ok())
        .map(|host| format!("http://{}", host))
        .unwrap_or_else(|| appstate.config.server_url.clone());
    let remote_ip = client_ip(&headers, &addr);

    let (all_params, content_type) = match read_parameters(req, &appstate.config).await {
        Ok(parameters) => parameters,
        Err(response) => return response,
    };

    let connection_readwrite = appstate.db_readwrite;
    let connection_readonly = appstate.db_readonly;
    let config = (*appstate.config).clone();
    let registry = appstate.registry;
    let result = tokio::task::spawn_blocking(move || {
        crate::api::do_api_calls(
            all_params,
            &connection_readwrite,
            &connection_readonly,
            config,
            registry,
            base_url,
            &content_type,
            remote_ip,
        )
    })
    .await;

    let (do_cache, answer) = match result {
        Ok(Ok(result)) => result,
        Ok(Err(err)) => {
            let text = err.to_string();
            error!("{}", text);
            return text_response(StatusCode::INTERNAL_SERVER_ERROR, text);
        }
        Err(err) => {
            error!("{}", err);
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    match answer {
        ApiResponse::Text(text) => {
            let (content_type, disposition) = content_type_for_path(&path);
            let mut response = Response::new(Body::from(text));
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            if let Some(disposition) = disposition {
                response.headers_mut().insert(
                    header::CONTENT_DISPOSITION,
                    HeaderValue::from_static(disposition),
                );
            }
            if do_cache {
                response
            } else {
                no_cache(response)
            }
        }
        ApiResponse::File(content_type, mut file) => {
            let mut content = vec![];
            if let Err(err) = file.read_to_end(&mut content) {
                error!("{}", err);
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            let mut response = Response::new(Body::from(content));
            if let Ok(content_type) = HeaderValue::from_str(&content_type) {
                response.headers_mut().insert(header::CONTENT_TYPE, content_type);
            }
            // files are not text, the cache can not keep them
            response.extensions_mut().insert(DoNotCache);
            response
        }
        ApiResponse::NotFound => StatusCode::NOT_FOUND.into_response(),
        ApiResponse::UnknownContentType => StatusCode::NOT_ACCEPTABLE.into_response(),
        ApiResponse::ServerError(text) => text_response(StatusCode::INTERNAL_SERVER_ERROR, text),
        ApiResponse::Locked(text) => text_response(StatusCode::LOCKED, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_values_win_and_first_value_counts() {
        let mut map = HashMap::new();
        decode_form(b"limit=5&limit=6&name=a%20b", &mut map);
        decode_form(b"limit=7&order=votes", &mut map);
        assert_eq!(map["limit"], "5");
        assert_eq!(map["name"], "a b");
        assert_eq!(map["order"], "votes");
    }

    #[test]
    fn json_values_become_text() {
        let mut map = HashMap::new();
        decode_json(
            br#"{"a":5,"b":-5,"c":1.5,"d":"x","e":true,"f":["x"," y ","",3],"g":null,"h":{}}"#,
            &mut map,
        );
        assert_eq!(map["a"], "5");
        assert_eq!(map["b"], "-5");
        assert_eq!(map["c"], "1.5");
        assert_eq!(map["d"], "x");
        assert_eq!(map["e"], "true");
        assert_eq!(map["f"], "x,y");
        assert!(!map.contains_key("g"));
        assert!(!map.contains_key("h"));
    }

    #[test]
    fn content_type_follows_the_path() {
        assert_eq!(content_type_for_path("/json/checks").0, "application/json");
        assert_eq!(content_type_for_path("/xml/url/x").0, "text/xml; charset=utf-8");
        assert_eq!(content_type_for_path("/").0, "text/html; charset=utf-8");
        assert_eq!(content_type_for_path("/health").0, "text/plain; charset=utf-8");
        assert_eq!(content_type_for_path("/csv/checks").0, "text/csv; charset=utf-8");
        assert!(content_type_for_path("/m3u/url/x").1.is_some());
    }

    #[test]
    fn client_address() {
        let addr: SocketAddr = "10.0.0.1:5000".parse().unwrap();
        let mut headers = HeaderMap::new();
        assert_eq!(client_ip(&headers, &addr), "10.0.0.1");
        headers.insert("X-Forwarded-For", HeaderValue::from_static("1.2.3.4, 5.6.7.8"));
        assert_eq!(client_ip(&headers, &addr), "1.2.3.4, 5.6.7.8");
    }
}
