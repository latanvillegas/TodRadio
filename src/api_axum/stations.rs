//! PROTOTYPE (TODO.md, package API): list of all stations as a stream.
//!
//! The answer is never complete in memory: a thread reads the rows from
//! the database one by one, serializes them and hands pieces of some KB to
//! the http body through a channel with a fixed size. If the client reads
//! slowly, the thread waits.
//!
//! Only json so far. The endpoint must stay in the router without cache,
//! the cache layer would collect the whole body again.

use super::AppState;
use crate::DbConnection;
use crate::api::data::Station;
use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{Response, StatusCode, header},
    response::IntoResponse,
};
use futures::StreamExt;
use serde::Deserialize;
use tokio::sync::mpsc;

/// Size of one piece of the answer
const CHUNK_SIZE: usize = 32 * 1024;
/// Number of pieces that may wait for the client
const CHANNEL_SIZE: usize = 4;

#[derive(Deserialize, Debug)]
pub struct ApiStationListParameters {
    pub order: Option<String>,
    pub reverse: Option<bool>,
    pub hidebroken: Option<bool>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

type Chunk = Result<Bytes, std::io::Error>;

pub async fn endpoint_get_stations(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiStationListParameters>,
) -> Response<Body> {
    if format != "json" {
        return (StatusCode::NOT_ACCEPTABLE,).into_response();
    }
    let order = params.order.unwrap_or(String::from("name"));
    let reverse = params.reverse.unwrap_or(false);
    let hidebroken = params.hidebroken.unwrap_or(false);
    let offset = params.offset.unwrap_or(0);
    let limit = params
        .limit
        .unwrap_or(appstate.config.api_default_limit)
        .min(appstate.config.api_max_limit);
    let connection = appstate.db_readonly;

    let (tx, mut rx) = mpsc::channel::<Chunk>(CHANNEL_SIZE);
    tokio::task::spawn_blocking(move || {
        let mut buffer: Vec<u8> = Vec::with_capacity(CHUNK_SIZE + 4096);
        buffer.push(b'[');
        let mut first = true;
        let mut client_gone = false;
        let result = connection.stream_stations_by_all(
            &order,
            reverse,
            hidebroken,
            offset,
            limit,
            &mut |item| {
                if !first {
                    buffer.push(b',');
                }
                first = false;
                let station: Station = item.into();
                serde_json::to_writer(&mut buffer, &station)?;
                if buffer.len() >= CHUNK_SIZE {
                    let chunk = std::mem::replace(&mut buffer, Vec::with_capacity(CHUNK_SIZE + 4096));
                    // waits while the channel is full, fails if the client is gone
                    if tx.blocking_send(Ok(Bytes::from(chunk))).is_err() {
                        client_gone = true;
                        return Ok(false);
                    }
                }
                Ok(true)
            },
        );
        if client_gone {
            return;
        }
        match result {
            Ok(_) => {
                buffer.push(b']');
                let _ = tx.blocking_send(Ok(Bytes::from(buffer)));
            }
            Err(err) => {
                error!("Station list stream: {}", err);
                let _ = tx.blocking_send(Err(std::io::Error::other(err.to_string())));
            }
        }
    });

    // Wait for the first piece, so an error of the query can still
    // be answered with a status code.
    let first = match rx.recv().await {
        Some(Ok(chunk)) => chunk,
        _ => return (StatusCode::INTERNAL_SERVER_ERROR,).into_response(),
    };
    let rest = futures::stream::poll_fn(move |cx| rx.poll_recv(cx));
    let stream = futures::stream::once(async move { Chunk::Ok(first) }).chain(rest);
    match Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from_stream(stream))
    {
        Ok(response) => response,
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR,).into_response(),
    }
}
