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
use crate::db::{MysqlConnection, StationQuery, StationSearch};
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

/// All parameters of the station endpoints, from query string or body.
/// A value that can not be understood counts as not sent, like in rouille.
#[derive(Deserialize, Debug, Default)]
pub struct ApiStationListParameters {
    pub order: Option<LooseValue>,
    pub reverse: Option<LooseValue>,
    pub hidebroken: Option<LooseValue>,
    pub offset: Option<LooseValue>,
    pub limit: Option<LooseValue>,
    pub uuids: Option<LooseValue>,
    pub url: Option<LooseValue>,
    pub name: Option<LooseValue>,
    #[serde(rename = "nameExact")]
    pub name_exact: Option<LooseValue>,
    pub country: Option<LooseValue>,
    #[serde(rename = "countryExact")]
    pub country_exact: Option<LooseValue>,
    pub countrycode: Option<LooseValue>,
    pub state: Option<LooseValue>,
    #[serde(rename = "stateExact")]
    pub state_exact: Option<LooseValue>,
    pub language: Option<LooseValue>,
    #[serde(rename = "languageExact")]
    pub language_exact: Option<LooseValue>,
    pub tag: Option<LooseValue>,
    #[serde(rename = "tagExact")]
    pub tag_exact: Option<LooseValue>,
    #[serde(rename = "tagList")]
    pub tag_list: Option<LooseValue>,
    pub codec: Option<LooseValue>,
    #[serde(rename = "bitrateMin")]
    pub bitrate_min: Option<LooseValue>,
    #[serde(rename = "bitrateMax")]
    pub bitrate_max: Option<LooseValue>,
    pub has_geo_info: Option<LooseValue>,
    pub has_extended_info: Option<LooseValue>,
    pub is_https: Option<LooseValue>,
    pub geo_lat: Option<LooseValue>,
    pub geo_long: Option<LooseValue>,
    pub geo_distance: Option<LooseValue>,
}

macro_rules! merge_fields {
    ($self:ident, $other:ident, $($field:ident),*) => {
        $( if $other.$field.is_some() { $self.$field = $other.$field; } )*
    };
}

impl ApiStationListParameters {
    /// Values of the request body win over values of the query string
    fn merge(&mut self, other: Self) {
        merge_fields!(
            self, other, order, reverse, hidebroken, offset, limit, uuids, url, name, name_exact,
            country, country_exact, countrycode, state, state_exact, language, language_exact,
            tag, tag_exact, tag_list, codec, bitrate_min, bitrate_max, has_geo_info,
            has_extended_info, is_https, geo_lat, geo_long, geo_distance
        );
    }
}

fn text(value: &Option<LooseValue>) -> Option<String> {
    value.as_ref().and_then(|v| v.as_text())
}

fn flag(value: &Option<LooseValue>) -> bool {
    value.as_ref().and_then(|v| v.as_bool()).unwrap_or(false)
}

fn number(value: &Option<LooseValue>, default: u64) -> u64 {
    value.as_ref().and_then(|v| v.as_u64()).unwrap_or(default)
}

fn float(value: &Option<LooseValue>) -> Option<f64> {
    value.as_ref().and_then(|v| v.as_f64())
}

fn flag_strict(value: &Option<LooseValue>) -> Result<Option<bool>, std::str::ParseBoolError> {
    match value {
        Some(value) => value.as_bool_strict(),
        None => Ok(None),
    }
}

/// Split a list that is written with commas, without empty items
fn list(value: &Option<LooseValue>) -> Vec<String> {
    text(value)
        .unwrap_or_default()
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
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

/// Content type and content disposition of an output format.
///
/// As the standards say: json has no charset parameter (RFC 8259, it is
/// always UTF-8), the text types name their charset, csv is `text/csv`
/// (RFC 4180), xspf and turtle have registered types. m3u and pls have no
/// registered type, these are the ones in common use.
pub fn headers_for_format(format: &str) -> Option<(&'static str, Option<&'static str>)> {
    match format {
        "json" | "soundtouch" => Some(("application/json", None)),
        "xml" => Some(("text/xml; charset=utf-8", None)),
        "csv" => Some(("text/csv; charset=utf-8", None)),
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
        "ttl" => Some(("text/turtle; charset=utf-8", None)),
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
    query: StationQuery,
    tx: mpsc::Sender<Chunk>,
) -> Result<()> {
    let mut writer = match ListWriter::new(format, ChunkWriter::new(tx))? {
        Some(writer) => writer,
        None => return Ok(()),
    };
    connection.stream_stations(query, &mut |item| {
        writer.item(item.into())?;
        Ok(true)
    })?;
    writer.finish()?;
    Ok(())
}

/// Answer a query for a list of stations as a stream
async fn station_stream(appstate: AppState, format: String, query: StationQuery) -> Response<Body> {
    let inner_format = format.clone();
    stream_response(appstate, format, move |connection, tx| {
        stream_list(connection, &inner_format, query, tx)
    })
    .await
}

/// Answer with a stream: `produce` runs in an own thread, reads from the
/// database and writes the answer into the channel piece by piece.
pub async fn stream_response<F>(appstate: AppState, format: String, produce: F) -> Response<Body>
where
    F: FnOnce(MysqlConnection, mpsc::Sender<Chunk>) -> Result<()> + Send + 'static,
{
    let connection = appstate.db_readonly;

    // Every stream keeps a database connection and a thread until the
    // client has received everything, so their number is limited.
    let permit = match appstate.stream_limit.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR,).into_response(),
    };

    let (tx, mut rx) = mpsc::channel::<Chunk>(CHANNEL_SIZE);
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let tx_error = tx.clone();
        let result = produce(connection, tx);
        if let Err(err) = result {
            if tx_error.is_closed() {
                debug!("List stream: client did not wait for the end");
            } else {
                error!("List stream: {}", err);
                // ends the answer early, the client can see that it is not complete
                let _ = tx_error.blocking_send(Err(std::io::Error::other(err.to_string())));
            }
        }
    });

    // Wait for the first piece, so an error of the query can still
    // be answered with a status code.
    let first = match rx.recv().await {
        Some(Ok(chunk)) => chunk,
        Some(Err(err)) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
        // finished without a single byte, e.g. an empty list as csv
        None => return response_with_headers(&format, Body::empty()),
    };
    let rest = futures::stream::poll_fn(move |cx| rx.poll_recv(cx));
    let stream = futures::stream::once(async move { Chunk::Ok(first) }).chain(rest);
    response_with_headers(&format, Body::from_stream(stream))
}

/// Which list is asked for? None if the path is no list of stations.
///
/// * `command` - part of the path after `stations`, e.g. `topvote`
/// * `search` - part of the path after the command, e.g. the number of
///   rows of the top lists or the search term of `byname`
fn station_query(
    config: &crate::config::Config,
    command: Option<&str>,
    search: Option<&str>,
    params: &ApiStationListParameters,
) -> Result<Option<StationQuery>, std::str::ParseBoolError> {
    // rouille evaluates these for every request, a wrong value is an error
    let has_geo_info = flag_strict(&params.has_geo_info)?;
    let has_extended_info = flag_strict(&params.has_extended_info)?;
    let is_https = flag_strict(&params.is_https)?;

    let order = text(&params.order).unwrap_or(String::from("name"));
    let reverse = flag(&params.reverse);
    let hidebroken = flag(&params.hidebroken);
    let offset = number(&params.offset, 0);
    let limit = number(&params.limit, config.api_default_limit).min(config.api_max_limit);
    // the number of rows in the path is used as it is
    let rows = search.map(|rows| rows.parse::<u64>().unwrap_or(0));

    let by_column = |column: &'static str, exact: bool| {
        search.map(|search| StationQuery::ByColumn {
            column,
            search: search.to_string(),
            exact,
            order: order.clone(),
            reverse,
            hidebroken,
            offset,
            limit,
        })
    };
    let by_column_multiple = |column: &'static str, exact: bool| {
        search.map(|search| StationQuery::ByColumnMultiple {
            column,
            search: Some(search.to_string()),
            exact,
            order: order.clone(),
            reverse,
            hidebroken,
            offset,
            limit,
        })
    };

    Ok(match (command, search) {
        (None, None) => Some(StationQuery::All {
            order,
            reverse,
            hidebroken,
            offset,
            limit,
        }),
        (Some("topvote"), _) => Some(StationQuery::TopVote {
            hidebroken,
            offset,
            limit: rows.unwrap_or(limit),
        }),
        (Some("topclick"), _) => Some(StationQuery::TopClick {
            hidebroken,
            offset,
            limit: rows.unwrap_or(limit),
        }),
        (Some("lastclick"), _) => Some(StationQuery::LastClick {
            hidebroken,
            offset,
            limit: rows.unwrap_or(limit),
        }),
        (Some("lastchange"), _) => Some(StationQuery::LastChange {
            hidebroken,
            offset,
            limit: rows.unwrap_or(limit),
        }),
        (Some("broken"), _) => Some(StationQuery::Broken {
            offset,
            limit: rows.unwrap_or(limit),
        }),
        (Some("byurl"), None) => Some(StationQuery::ByColumnMultiple {
            column: "Url",
            search: text(&params.url),
            exact: true,
            order,
            reverse,
            hidebroken,
            offset,
            limit,
        }),
        (Some("byserveruuid"), None) => Some(StationQuery::ByServerUuids {
            uuids: list(&params.uuids).iter().map(|item| item.to_lowercase()).collect(),
            order,
            reverse,
            hidebroken,
            offset,
            limit,
        }),
        (Some("byuuid"), None) => Some(StationQuery::ByUuids(
            list(&params.uuids).iter().map(|item| item.to_lowercase()).collect(),
        )),
        (Some("search"), None) => Some(StationQuery::Advanced(Box::new(StationSearch {
            name: text(&params.name),
            name_exact: flag(&params.name_exact),
            country: text(&params.country),
            country_exact: flag(&params.country_exact),
            countrycode: text(&params.countrycode),
            state: text(&params.state),
            state_exact: flag(&params.state_exact),
            language: text(&params.language),
            language_exact: flag(&params.language_exact),
            tag: text(&params.tag),
            tag_exact: flag(&params.tag_exact),
            tag_list: list(&params.tag_list),
            codec: text(&params.codec),
            bitrate_min: number(&params.bitrate_min, 0),
            bitrate_max: number(&params.bitrate_max, 1000000),
            has_geo_info,
            has_extended_info,
            is_https,
            geo_lat: float(&params.geo_lat),
            geo_long: float(&params.geo_long),
            geo_distance: float(&params.geo_distance),
            order,
            reverse,
            hidebroken,
            offset,
            limit,
        }))),
        (Some("byname"), Some(_)) => by_column("Name", false),
        (Some("bynameexact"), Some(_)) => by_column("Name", true),
        (Some("bycodec"), Some(_)) => by_column("Codec", false),
        (Some("bycodecexact"), Some(_)) => by_column("Codec", true),
        (Some("bycountry"), Some(_)) => by_column("Country", false),
        (Some("bycountryexact"), Some(_)) => by_column("Country", true),
        (Some("bycountrycodeexact"), Some(_)) => by_column("CountryCode", true),
        (Some("bystate"), Some(_)) => by_column("Subcountry", false),
        (Some("bystateexact"), Some(_)) => by_column("Subcountry", true),
        (Some("byuuid"), Some(_)) => by_column("StationUuid", true),
        (Some("bytag"), Some(_)) => by_column_multiple("Tags", false),
        (Some("bytagexact"), Some(_)) => by_column_multiple("Tags", true),
        (Some("bylanguage"), Some(_)) => by_column_multiple("Language", false),
        (Some("bylanguageexact"), Some(_)) => by_column_multiple("Language", true),
        _ => None,
    })
}

async fn station_list(
    appstate: AppState,
    format: String,
    command: Option<String>,
    search: Option<String>,
    params: ApiStationListParameters,
    headers: HeaderMap,
) -> Response<Body> {
    let query = match station_query(&appstate.config, command.as_deref(), search.as_deref(), &params) {
        Ok(Some(query)) => query,
        Ok(None) => return (StatusCode::NOT_FOUND,).into_response(),
        // like rouille: the text of the error with status 500
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };
    if headers_for_format(&format).is_none() {
        return (StatusCode::NOT_ACCEPTABLE,).into_response();
    }

    // the complete list comes from a file, if there is a current one
    if let StationQuery::All { order, reverse, hidebroken, offset, limit } = &query {
        if let Some(info) = appstate.list_files.get(&format, *hidebroken) {
            if list_files::is_complete_list(order, *reverse, *offset, *limit, info.count) {
                appstate.registry.list_file_hits.inc();
                return list_files::serve(info, &format, &headers, appstate.list_files.interval()).await;
            }
        }
    }
    station_stream(appstate, format, query).await
}

fn merged(mut params: ApiStationListParameters, body: Option<JsonOrForm<ApiStationListParameters>>) -> ApiStationListParameters {
    if let Some(body) = body {
        params.merge(body.into_inner());
    }
    params
}

pub async fn endpoint_get_stations(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
) -> Response<Body> {
    station_list(appstate, format, None, None, params, headers).await
}

pub async fn endpoint_post_stations(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
    body: Option<JsonOrForm<ApiStationListParameters>>,
) -> Response<Body> {
    station_list(appstate, format, None, None, merged(params, body), headers).await
}

pub async fn endpoint_get_stations_command(
    State(appstate): State<AppState>,
    Path((format, command)): Path<(String, String)>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
) -> Response<Body> {
    station_list(appstate, format, Some(command), None, params, headers).await
}

pub async fn endpoint_post_stations_command(
    State(appstate): State<AppState>,
    Path((format, command)): Path<(String, String)>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
    body: Option<JsonOrForm<ApiStationListParameters>>,
) -> Response<Body> {
    station_list(appstate, format, Some(command), None, merged(params, body), headers).await
}

pub async fn endpoint_get_stations_search(
    State(appstate): State<AppState>,
    Path((format, command, search)): Path<(String, String, String)>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
) -> Response<Body> {
    station_list(appstate, format, Some(command), Some(search), params, headers).await
}

pub async fn endpoint_post_stations_search(
    State(appstate): State<AppState>,
    Path((format, command, search)): Path<(String, String, String)>,
    Query(params): Query<ApiStationListParameters>,
    headers: HeaderMap,
    body: Option<JsonOrForm<ApiStationListParameters>>,
) -> Response<Body> {
    station_list(appstate, format, Some(command), Some(search), merged(params, body), headers).await
}
