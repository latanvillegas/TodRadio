use super::AppState;
use axum::{
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedResponse {
    content_type: String,
    body: String,
}

fn compute_cache_key(path: &str, query: &str, body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(query.as_bytes());
    hasher.update(b"\n");
    hasher.update(body.as_bytes());
    let result = hasher.finalize();
    let hash_string = hex::encode(result);
    format!("cache:{}:{}", path, hash_string)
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
        let bytes = match axum::body::to_bytes(body, usize::MAX).await {
            Ok(b) => b,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        let body_str = String::from_utf8_lossy(&bytes);
        let key = compute_cache_key(&path, &query, &body_str);
        let req = Request::from_parts(parts, Body::from(bytes));
        (key, req)
    } else {
        let key = compute_cache_key(&path, &query, "");
        (key, req)
    };

    // Try to get from cache
    if let Some(cached) = state.cache.get(&cache_key) {
        if let Ok(entry) = serde_json::from_str::<CachedResponse>(&cached) {
            info!("return cached");
            state.registry.cache_hits.inc();
            return (
                StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, entry.content_type)],
                entry.body,
            )
                .into_response();
        }
    }

    // Get response from handler
    let response = next.run(req).await;

    // Extract response body for caching
    let (parts, body) = response.into_parts();
    let content_type = parts
        .headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream");
    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(b) => b,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    // Cache successful responses
    if parts.status == StatusCode::OK {
        if let Ok(body_str) = String::from_utf8(bytes.to_vec()) {
            let entry = CachedResponse {
                content_type: content_type.to_string(),
                body: body_str,
            };
            if let Ok(json) = serde_json::to_string(&entry) {
                state.cache.set(&cache_key, &json);
            }
        }
    }
    info!("return refreshed: {}", content_type);
    state.registry.cache_misses.inc();

    // Reconstruct response
    Response::from_parts(parts, Body::from(bytes))
}
