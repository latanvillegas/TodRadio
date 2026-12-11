//! The lists that other servers pull (changes, checks, clicks, local numbers), sent as a
//! stream like the lists of stations: a thread reads the rows from the
//! database one by one and writes them into the answer, so a request for
//! 10000 rows needs as little memory as one for 10.
//!
//! The rows are written by the same functions as the lists that are built
//! in memory (`src/api/data/`), so the output is the same.

use super::AppState;
use super::other::read_parameters;
use super::stations::{ChunkWriter, ListSink, stream_response};
use crate::DbConnection;
use crate::api::data::{StationCheck, StationClick, StationHistoryCurrent, StationLocal};
use anyhow::Result;
use axum::{
    body::Body,
    extract::State,
    http::{Method, Request, Response, StatusCode},
    response::IntoResponse,
};
use serde::Serialize;
use std::io::Write;

/// A row that can be written in all formats of these lists
pub trait Row: Serialize {
    fn xml_write<W: Write>(self, xml: &mut xml_writer::XmlWriter<W>) -> std::io::Result<()>;
}

impl Row for StationHistoryCurrent {
    fn xml_write<W: Write>(self, xml: &mut xml_writer::XmlWriter<W>) -> std::io::Result<()> {
        StationHistoryCurrent::xml_write_change(xml, self)
    }
}

impl Row for StationCheck {
    fn xml_write<W: Write>(self, xml: &mut xml_writer::XmlWriter<W>) -> std::io::Result<()> {
        StationCheck::xml_write_check(xml, self)
    }
}

impl Row for StationClick {
    fn xml_write<W: Write>(self, xml: &mut xml_writer::XmlWriter<W>) -> std::io::Result<()> {
        StationClick::xml_write_click(xml, self)
    }
}

impl Row for StationLocal {
    fn xml_write<W: Write>(self, xml: &mut xml_writer::XmlWriter<W>) -> std::io::Result<()> {
        StationLocal::xml_write_local(xml, self)
    }
}

/// The formats of these lists
pub fn is_row_format(format: &str) -> bool {
    matches!(format, "json" | "xml" | "csv")
}

/// Writes a list row by row in one of the formats json, xml and csv
pub enum RowWriter<W: ListSink> {
    Json { writer: W, first: bool },
    Xml(xml_writer::XmlWriter<'static, W>),
    Csv(csv::Writer<W>),
}

impl<W: ListSink> RowWriter<W> {
    /// None if the format is not known
    pub fn new(format: &str, mut writer: W) -> Result<Option<Self>> {
        Ok(Some(match format {
            "json" => {
                writer.write_all(b"[")?;
                RowWriter::Json { writer, first: true }
            }
            "xml" => {
                let mut xml = xml_writer::XmlWriter::new(writer);
                xml.begin_elem("result")?;
                RowWriter::Xml(xml)
            }
            "csv" => RowWriter::Csv(csv::Writer::from_writer(writer)),
            _ => return Ok(None),
        }))
    }

    pub fn item<T: Row>(&mut self, row: T) -> Result<()> {
        match self {
            RowWriter::Json { writer, first } => {
                if !*first {
                    writer.write_all(b",")?;
                }
                *first = false;
                serde_json::to_writer(writer, &row)?;
            }
            RowWriter::Xml(xml) => row.xml_write(xml)?,
            RowWriter::Csv(csv) => csv.serialize(row)?,
        }
        Ok(())
    }

    /// Write the end of the list and finish the target, which is handed back
    pub fn finish(self) -> Result<W> {
        let mut writer = match self {
            RowWriter::Json { mut writer, .. } => {
                writer.write_all(b"]")?;
                writer
            }
            RowWriter::Xml(mut xml) => {
                xml.end_elem()?;
                xml.close()?;
                xml.flush()?;
                xml.into_inner()
            }
            RowWriter::Csv(csv) => csv
                .into_inner()
                .map_err(|err| anyhow::anyhow!("csv: {}", err))?,
        };
        writer.finish_sink()?;
        Ok(writer)
    }
}

/// Which list a path asks for
enum RowList {
    /// `/{format}/stations/changed[/{stationuuid}]`
    Changes(Option<String>),
    /// `/{format}/checks[/{stationuuid}]`
    Checks(Option<String>),
    /// `/{format}/clicks[/{stationuuid}]`
    Clicks(Option<String>),
    /// `/{format}/stations/local`
    Local,
}

fn decode(part: &str) -> String {
    percent_encoding::percent_decode_str(part)
        .decode_utf8_lossy()
        .into_owned()
}

/// Format and list of a path, None if it is none of these lists
fn parse_path(path: &str) -> Option<(String, RowList)> {
    let parts: Vec<&str> = path.split('/').collect();
    let format = decode(parts.get(1)?);
    let list = match &parts[2..] {
        ["stations", "changed"] => RowList::Changes(None),
        ["stations", "changed", uuid] => RowList::Changes(Some(decode(uuid))),
        ["stations", "local"] => RowList::Local,
        ["checks"] => RowList::Checks(None),
        ["checks", uuid] => RowList::Checks(Some(decode(uuid))),
        ["clicks"] => RowList::Clicks(None),
        ["clicks", uuid] => RowList::Clicks(Some(decode(uuid))),
        _ => return None,
    };
    Some((format, list))
}

/// Changes, checks and clicks, with or without the uuid of a station, and
/// the numbers this server counted itself
pub async fn endpoint_rows(State(appstate): State<AppState>, req: Request<Body>) -> Response<Body> {
    let method = req.method().clone();
    if method != Method::GET && method != Method::POST {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (format, list) = match parse_path(req.uri().path()) {
        Some(parsed) => parsed,
        None => return StatusCode::NOT_FOUND.into_response(),
    };
    let params = match read_parameters(req, &appstate.config).await {
        Ok((params, _)) => params,
        Err(response) => return response,
    };
    if !is_row_format(&format) {
        return StatusCode::NOT_ACCEPTABLE.into_response();
    }
    let seconds = params.param_seconds;
    let limit = params.param_limit;
    let inner_format = format.clone();
    stream_response(appstate, format, move |connection, tx| {
        let mut writer = match RowWriter::new(&inner_format, ChunkWriter::new(tx))? {
            Some(writer) => writer,
            None => return Ok(()),
        };
        match list {
            RowList::Changes(station) => {
                connection.stream_changes(station, params.param_last_changeuuid, limit, &mut |item| {
                    writer.item(StationHistoryCurrent::from(item))?;
                    Ok(true)
                })?
            }
            // The list of all stations has the last check of every source,
            // the list of one station has all its checks.
            RowList::Checks(station) => {
                let include_history = station.is_some();
                connection.stream_checks(
                    station,
                    params.param_last_checkuuid,
                    seconds,
                    include_history,
                    limit,
                    &mut |item| {
                        writer.item(StationCheck::from(item))?;
                        Ok(true)
                    },
                )?
            }
            RowList::Clicks(station) => {
                connection.stream_clicks(station, params.param_last_clickuuid, seconds, limit, &mut |item| {
                    writer.item(StationClick::from(item))?;
                    Ok(true)
                })?
            }
            // always the complete list, `limit` and `offset` do not apply
            RowList::Local => connection.stream_local_numbers(&mut |item| {
                writer.item(item)?;
                Ok(true)
            })?,
        }
        writer.finish()?;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// collects what is written
    struct Buffer(Vec<u8>);
    impl Write for Buffer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl ListSink for Buffer {
        fn finish_sink(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn clicks(count: usize) -> Vec<StationClick> {
        (0..count)
            .map(|i| {
                StationClick::new(
                    format!("station \"{}\" <&>", i),
                    format!("click,{}", i),
                    None,
                    String::from("2026-01-02 03:04:05"),
                )
            })
            .collect()
    }

    fn streamed(format: &str, count: usize) -> String {
        let mut writer = RowWriter::new(format, Buffer(vec![])).unwrap().unwrap();
        for click in clicks(count) {
            writer.item(click).unwrap();
        }
        String::from_utf8(writer.finish().unwrap().0).unwrap()
    }

    #[test]
    fn rows_are_written_like_the_list_in_memory() {
        for count in [0, 1, 2, 7] {
            assert_eq!(
                streamed("json", count),
                serde_json::to_string(&clicks(count)).unwrap(),
                "json {}",
                count
            );
            assert_eq!(
                streamed("xml", count),
                StationClick::serialize_station_clicks(clicks(count)).unwrap(),
                "xml {}",
                count
            );
            assert_eq!(
                streamed("csv", count),
                StationClick::serialize_station_clicks_csv(clicks(count)).unwrap(),
                "csv {}",
                count
            );
        }
        // an empty list as csv has no bytes at all
        assert_eq!(streamed("csv", 0), "");
        assert!(RowWriter::new("m3u", Buffer(vec![])).unwrap().is_none());
    }

    #[test]
    fn local_numbers_in_all_formats() {
        let write = |format: &str| {
            let mut writer = RowWriter::new(format, Buffer(vec![])).unwrap().unwrap();
            writer.item(StationLocal::new("a".to_string(), 3)).unwrap();
            writer.item(StationLocal::new("b".to_string(), 1)).unwrap();
            String::from_utf8(writer.finish().unwrap().0).unwrap()
        };
        let json = write("json");
        assert_eq!(
            json,
            r#"[{"stationuuid":"a","local_votes":3},{"stationuuid":"b","local_votes":1}]"#
        );
        // what is written can be read by the server that fetches it
        let list: Vec<StationLocal> = serde_json::from_str(&json).unwrap();
        assert_eq!(list[1], StationLocal::new("b".to_string(), 1));
        assert_eq!(write("csv"), "stationuuid,local_votes\na,3\nb,1\n");
        let xml = write("xml");
        assert!(xml.contains(r#"<station stationuuid="a" local_votes="3""#), "{}", xml);
        // a list of stations of an older server is not this list
        assert!(serde_json::from_str::<Vec<StationLocal>>(r#"[{"stationuuid":"a","votes":3}]"#).is_err());
    }

    #[test]
    fn path_is_parsed() {
        let kind = |path: &str| {
            parse_path(path).map(|(format, list)| match list {
                RowList::Changes(station) => (format, "changes", station),
                RowList::Checks(station) => (format, "checks", station),
                RowList::Clicks(station) => (format, "clicks", station),
                RowList::Local => (format, "local", None),
            })
        };
        let some = |f: &str, k: &'static str, s: Option<&str>| {
            Some((f.to_string(), k, s.map(|s| s.to_string())))
        };
        assert_eq!(kind("/json/checks"), some("json", "checks", None));
        assert_eq!(kind("/xml/checks/abc"), some("xml", "checks", Some("abc")));
        assert_eq!(kind("/csv/clicks/a%20b"), some("csv", "clicks", Some("a b")));
        assert_eq!(kind("/json/stations/changed"), some("json", "changes", None));
        assert_eq!(kind("/json/stations/changed/x"), some("json", "changes", Some("x")));
        assert_eq!(kind("/json/stations/local"), some("json", "local", None));
        assert_eq!(kind("/json/stations/local/x"), None);
        assert_eq!(kind("/json/stations/topvote"), None);
        assert_eq!(kind("/json/checks/a/b"), None);
        assert_eq!(kind("/"), None);
    }
}
