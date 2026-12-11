use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{HeaderMap, Request, header},
    middleware::Next,
    response::Response,
};
use std::{net::SocketAddr, time::Instant};

use crate::api_axum::AppState;
use crate::prometheus_exporter::url_label;

fn header_str(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

pub async fn access_log(State(state): State<AppState>, req: Request<Body>, next: Next) -> Response {
    let registry = state.registry;
    let timer = registry
        .timer
        .with_label_values(&[req.method().as_str()])
        .start_timer();

    let url = url_label(req.uri().path());

    let start = Instant::now();

    let method = req.method().clone();
    let path = req.uri().path().to_owned();

    let h = req.headers();
    let referer = header_str(h, header::REFERER).unwrap_or("-").to_string();
    let user_agent = header_str(h, header::USER_AGENT).map(|v| v.to_string());
    let ua = user_agent.as_deref().unwrap_or("-");
    let content_type = header_str(h, header::CONTENT_TYPE)
        .map(|v| v.split(';').next().unwrap_or(v).trim().to_string())
        .unwrap_or_else(|| "none".to_string());
    // the same address as the endpoints use, see `client_ip`
    let remote_ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| {
            super::other::client_ip(h, addr, state.config.trusted_proxies).to_string()
        })
        .unwrap_or_else(|| "-".to_string());

    let res = next.run(req).await;

    let status = res.status().as_u16();
    let secs = start.elapsed().as_secs_f64();

    use time::{OffsetDateTime, format_description::FormatItem, macros::format_description};
    static APACHE_TIME_FMT: &[FormatItem<'static>] =
        format_description!("[day]/[month]/[year]:[hour]:[minute]:[second].[subsecond digits:6]");
    let now = OffsetDateTime::now_utc();
    let ts = now
        .format(&APACHE_TIME_FMT)
        .unwrap_or_else(|_| "-".to_string());

    println!(
        "AXUM {} {} - [{}] \"{} {}\" {} 0 \"{}\" \"{}\"",
        remote_ip, secs, ts, method, path, status, referer, ua
    );

    registry
        .api_calls
        .with_label_values(&[method.as_str(), &url, res.status().as_str()])
        .inc();
    registry
        .content_type_requests
        .with_label_values(&[method.as_str(), &content_type])
        .inc();

    registry.count_client(user_agent.as_deref(), status);

    timer.observe_duration();

    res
}
