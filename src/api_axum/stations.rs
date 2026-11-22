//! List of all stations, sent as a stream.
//!
//! The answer is never complete in memory: a thread reads the rows from
//! the database one by one, serializes them and hands pieces of some KB to
//! the http body through a channel with a fixed size. If the client reads
//! slowly, the thread waits.
//!
//! The output is the same as the one of the rouille endpoint. `pls` needs
//! the number of stations in its first lines, so name and url of all
//! stations are collected before the answer starts (about 100 bytes per
//! station). `soundtouch` answers a single station as object instead of a
//! list, so the first station is held back until the second one arrives.

use super::AppState;
use super::list_files;
use crate::DbConnection;
use crate::api::data::Station;
use crate::api::data::StationSoundTouch;
use crate::api_axum::paramtype::{JsonOrForm, LooseValue};
use crate::db::MysqlConnection;
use anyhow::Result;
use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, Response, StatusCode, header},
    response::IntoResponse,
};
use futures::StreamExt;
use serde::Deserialize;
use std::io::Write;
use tokio::sync::mpsc;

/// Size of one piece of the answer
pub const CHUNK_SIZE: usize = 32 * 1024;
/// Number of pieces that may wait for the client
pub const CHANNEL_SIZE: usize = 4;

#[derive(Deserialize, Debug, Default)]
pub struct ApiStationListParameters {
    pub order: Option<LooseValue>,
    pub reverse: Option<LooseValue>,
    pub hidebroken: Option<LooseValue>,
    pub offset: Option<LooseValue>,
    pub limit: Option<LooseValue>,
}

impl ApiStationListParameters {
    /// Values of the request body win over values of the query string
    fn merge(&mut self, other: Self) {
        if other.order.is_some() {
            self.order = other.order;
        }
        if other.reverse.is_some() {
            self.reverse = other.reverse;
        }
        if other.hidebroken.is_some() {
            self.hidebroken = other.hidebroken;
        }
        if other.offset.is_some() {
            self.offset = other.offset;
        }
        if other.limit.is_some() {
            self.limit = other.limit;
        }
    }
}

pub type Chunk = Result<Bytes, std::io::Error>;

/// Target of a `ListWriter`
pub trait ListSink: Write {
    /// Called once after the last byte was written
    fn finish_sink(&mut self) -> std::io::Result<()>;
}

/// Collects written bytes and hands them to the channel in pieces.
/// Writing waits while the channel is full and fails if the client is gone.
pub struct ChunkWriter {
    buffer: Vec<u8>,
    tx: mpsc::Sender<Chunk>,
}

impl ChunkWriter {
    pub fn new(tx: mpsc::Sender<Chunk>) -> Self {
        ChunkWriter {
            buffer: Vec::with_capacity(CHUNK_SIZE + 4096),
            tx,
        }
    }

    fn send(&mut self) -> std::io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let chunk = std::mem::replace(&mut self.buffer, Vec::with_capacity(CHUNK_SIZE + 4096));
        self.tx
            .blocking_send(Ok(Bytes::from(chunk)))
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "client is gone"))
    }
}

impl ListSink for ChunkWriter {
    fn finish_sink(&mut self) -> std::io::Result<()> {
        self.send()
    }
}

impl Write for ChunkWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(buf);
        if self.buffer.len() >= CHUNK_SIZE {
            self.send()?;
        }
        Ok(buf.len())
    }

    /// Does nothing: serializers flush often, pieces are only sent when they are full
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Writes a list of stations in one of the output formats, station by station
pub enum ListWriter<W: ListSink> {
    Json { writer: W, first: bool },
    Xml(xml_writer::XmlWriter<'static, W>),
    Xspf(xml_writer::XmlWriter<'static, W>),
    Csv(csv::Writer<W>),
    M3u(W),
    Ttl(W),
    Pls {
        writer: W,
        /// name and url of every station
        entries: Vec<(String, String)>,
    },
    SoundTouch {
        writer: W,
        /// the first station, as long as it is the only one
        first: Option<StationSoundTouch>,
        count: usize,
    },
}

impl<W: ListSink> ListWriter<W> {
    /// None if the format is not known
    pub fn new(format: &str, mut writer: W) -> Result<Option<Self>> {
        Ok(Some(match format {
            "json" => {
                writer.write_all(b"[")?;
                ListWriter::Json {
                    writer,
                    first: true,
                }
            }
            "xml" => {
                let mut xml = xml_writer::XmlWriter::new(writer);
                xml.begin_elem("result")?;
                ListWriter::Xml(xml)
            }
            "xspf" => {
                let mut xml = xml_writer::XmlWriter::new(writer);
                Station::xspf_write_header(&mut xml)?;
                ListWriter::Xspf(xml)
            }
            "csv" => ListWriter::Csv(csv::Writer::from_writer(writer)),
            "m3u" => {
                writer.write_all(Station::M3U_HEADER.as_bytes())?;
                ListWriter::M3u(writer)
            }
            "ttl" => {
                writer.write_all(Station::TTL_HEADER.as_bytes())?;
                ListWriter::Ttl(writer)
            }
            "pls" => ListWriter::Pls {
                writer,
                entries: vec![],
            },
            "soundtouch" => ListWriter::SoundTouch {
                writer,
                first: None,
                count: 0,
            },
            _ => return Ok(None),
        }))
    }

    pub fn item(&mut self, station: Station) -> Result<()> {
        match self {
            ListWriter::Json { writer, first } => {
                if !*first {
                    writer.write_all(b",")?;
                }
                *first = false;
                serde_json::to_writer(writer, &station)?;
            }
            ListWriter::Xml(xml) => Station::xml_write_station(xml, station)?,
            ListWriter::Xspf(xml) => Station::xspf_write_track(xml, &station)?,
            ListWriter::Csv(csv) => csv.serialize(station)?,
            ListWriter::M3u(writer) => {
                let mut entry = String::with_capacity(256);
                Station::m3u_write_entry(&mut entry, &station, false);
                writer.write_all(entry.as_bytes())?;
            }
            ListWriter::Ttl(writer) => {
                writer.write_all(station.serialize_to_ttl_single().as_bytes())?;
            }
            ListWriter::Pls { entries, .. } => {
                entries.push((station.name, station.url));
            }
            ListWriter::SoundTouch {
                writer,
                first,
                count,
            } => {
                let item: StationSoundTouch = station.into();
                match *count {
                    0 => *first = Some(item),
                    _ => {
                        if let Some(first) = first.take() {
                            writer.write_all(b"[")?;
                            serde_json::to_writer(&mut *writer, &first)?;
                        }
                        writer.write_all(b",")?;
                        serde_json::to_writer(&mut *writer, &item)?;
                    }
                }
                *count += 1;
            }
        }
        Ok(())
    }

    /// Write the end of the list and finish the target, which is handed back
    pub fn finish(self) -> Result<W> {
        let mut writer = match self {
            ListWriter::Json { mut writer, .. } => {
                writer.write_all(b"]")?;
                writer
            }
            ListWriter::Xml(mut xml) => {
                xml.end_elem()?;
                xml.close()?;
                xml.flush()?;
                xml.into_inner()
            }
            ListWriter::Xspf(mut xml) => {
                xml.end_elem()?;
                xml.end_elem()?;
                xml.close()?;
                xml.flush()?;
                xml.into_inner()
            }
            ListWriter::Csv(csv) => csv
                .into_inner()
                .map_err(|err| anyhow::anyhow!("csv: {}", err))?,
            ListWriter::M3u(writer) => writer,
            ListWriter::Ttl(writer) => writer,
            ListWriter::Pls {
                mut writer,
                entries,
            } => {
                let mut text = String::with_capacity(256);
                Station::pls_write_header(&mut text, entries.len());
                writer.write_all(text.as_bytes())?;
                for (index, (name, url)) in entries.iter().enumerate() {
                    text.clear();
                    Station::pls_write_entry(&mut text, index + 1, name, url);
                    writer.write_all(text.as_bytes())?;
                }
                writer
            }
            ListWriter::SoundTouch {
                mut writer,
                first,
                count,
            } => {
                match (count, first) {
                    // a single station is answered as object, not as list
                    (1, Some(first)) => serde_json::to_writer(&mut writer, &first)?,
                    (0, _) => writer.write_all(b"[]")?,
                    _ => writer.write_all(b"]")?,
                }
                writer
            }
        };
        writer.finish_sink()?;
        Ok(writer)
    }
}

/// Content type and content disposition of an output format, like the rouille endpoints
pub fn headers_for_format(format: &str) -> Option<(&'static str, Option<&'static str>)> {
    match format {
        "json" | "soundtouch" => Some(("application/json", None)),
        "xml" => Some(("text/xml", None)),
        // rouille sends answers without an own content type as text
        "csv" => Some(("text/plain; charset=utf-8", None)),
        "m3u" => Some((
            "audio/mpegurl",
            Some(r#"inline; filename="playlist.m3u""#),
        )),
        "pls" => Some((
            "audio/x-scpls",
            Some(r#"inline; filename="playlist.pls""#),
        )),
        "xspf" => Some((
            "application/xspf+xml",
            Some(r#"inline; filename="playlist.xspf""#),
        )),
        "ttl" => Some(("text/turtle", None)),
        _ => None,
    }
}

pub fn response_with_headers(format: &str, body: Body) -> Response<Body> {
    let (content_type, disposition) = match headers_for_format(format) {
        Some(headers) => headers,
        None => return (StatusCode::NOT_ACCEPTABLE,).into_response(),
    };
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Some(disposition) = disposition {
        response.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static(disposition),
        );
    }
    response
}

/// Read the stations from the database and write them to the channel
fn stream_list(
    connection: MysqlConnection,
    format: &str,
    order: &str,
    reverse: bool,
    hidebroken: bool,
    offset: u64,
    limit: u64,
    tx: mpsc::Sender<Chunk>,
) -> Result<()> {
    let mut writer = match ListWriter::new(format, ChunkWriter::new(tx))? {
        Some(writer) => writer,
        None => return Ok(()),
    };
    connection.stream_stations_by_all(order, reverse, hidebroken, offset, limit, &mut |item| {
        writer.item(item.into())?;
        Ok(true)
    })?;
    writer.finish()?;
    Ok(())
}

async fn station_list(
    appstate: AppState,
    format: String,
    params: ApiStationListParameters,
    headers: HeaderMap,
) -> Response<Body> {
    if headers_for_format(&format).is_none() {
        return (StatusCode::NOT_ACCEPTABLE,).into_response();
    }
    let order = params
        .order
        .map(|v| v.as_string())
        .unwrap_or(String::from("name"));
    let reverse = params.reverse.and_then(|v| v.as_bool()).unwrap_or(false);
    let hidebroken = params.hidebroken.and_then(|v| v.as_bool()).unwrap_or(false);
    let offset = params.offset.and_then(|v| v.as_u64()).unwrap_or(0);
    let limit = params
        .limit
        .and_then(|v| v.as_u64())
        .unwrap_or(appstate.config.api_default_limit)
        .min(appstate.config.api_max_limit);
    // the complete list comes from a file, if there is a current one
    if let Some(info) = appstate.list_files.get(&format, hidebroken) {
        if list_files::is_complete_list(&order, reverse, offset, limit, info.count) {
            appstate.registry.list_file_hits.inc();
            return list_files::serve(info, &format, &headers, appstate.list_files.interval()).await;
        }
    }
    let connection = appstate.db_readonly;

    // Every stream keeps a database connection and a thread until the
    // client has received everything, so their number is limited.
    let permit = match appstate.stream_limit.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR,).into_response(),
    };

    let (tx, mut rx) = mpsc::channel::<Chunk>(CHANNEL_SIZE);
    let format_inner = format.clone();
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let tx_error = tx.clone();
        let result = stream_list(
            connection,
            &format_inner,
            &order,
            reverse,
            hidebroken,
            offset,
            limit,
            tx,
        );
        if let Err(err) = result {
            if tx_error.is_closed() {
                debug!("Station list stream: client did not wait for the end");
            } else {
                error!("Station list stream: {}", err);
                // ends the answer early, the client can see that it is not complete
                let _ = tx_error.blocking_send(Err(std::io::Error::other(err.to_string())));
            }
        }
    });

    // Wait for the first piece, so an error of the query can still
    // be answered with a status code.
    let first = match rx.recv().await {
        Some(Ok(chunk)) => chunk,
        Some(Err(_)) => return (StatusCode::INTERNAL_SERVER_ERROR,).into_response(),
        // finished without a single byte, e.g. an empty list as csv
        None => return response_with_headers(&format, Body::empty()),
    };
    let rest = futures::stream::poll_fn(move |cx| rx.poll_recv(cx));
    let stream = futures::stream::once(async move { Chunk::Ok(first) }).chain(rest);
    response_with_headers(&format, Body::from_stream(stream))
}

pub async fn endpoint_get_stations(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
) -> Response<Body> {
    station_list(appstate, format, params, headers).await
}

pub async fn endpoint_post_stations(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(mut params): Query<ApiStationListParameters>,
    headers: HeaderMap,
    body: Option<JsonOrForm<ApiStationListParameters>>,
) -> Response<Body> {
    if let Some(body) = body {
        params.merge(body.into_inner());
    }
    station_list(appstate, format, params, headers).await
}
