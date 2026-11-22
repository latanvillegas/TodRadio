//! The complete station list as files.
//!
//! The complete list is the most expensive answer of the API. If a
//! directory is configured, a thread of the API process writes it there
//! regularly, in two variants (all stations, only working stations) and in
//! the configured formats, each also compressed with gzip. A request that
//! asks for exactly this list is answered from the file, without the
//! database, with `ETag` and `304 Not Modified`.

use super::cache::DoNotCache;
use super::stations::{CHANNEL_SIZE, CHUNK_SIZE, Chunk, ListSink, ListWriter, headers_for_format};
use crate::DbConnection;
use crate::db::{MysqlConnection, StationQuery};
use anyhow::Result;
use axum::{
    body::{Body, Bytes},
    http::{HeaderMap, HeaderValue, Response, StatusCode, header},
    response::IntoResponse,
};
use flate2::{Compression, write::GzEncoder};
use futures::StreamExt;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

/// All files of this module start with this
const FILE_PREFIX: &str = "stations-";
/// A file that could not be written again is used for this many intervals
const MAX_AGE_INTERVALS: u32 = 3;

/// One written list
#[derive(Debug)]
pub struct ListFileInfo {
    pub path: PathBuf,
    pub path_gz: PathBuf,
    /// Number of stations in the list
    pub count: u64,
    pub size: u64,
    pub size_gz: u64,
    pub etag: String,
    pub modified: SystemTime,
    pub generated: Instant,
}

/// The current files, by output format and variant (true: only working stations)
#[derive(Clone)]
pub struct ListFiles {
    files: Arc<RwLock<HashMap<(String, bool), Arc<ListFileInfo>>>>,
    interval: Duration,
}

impl ListFiles {
    pub fn new(interval: Duration) -> Self {
        ListFiles {
            files: Arc::new(RwLock::new(HashMap::new())),
            interval,
        }
    }

    pub fn interval(&self) -> Duration {
        self.interval
    }

    pub fn get(&self, format: &str, hidebroken: bool) -> Option<Arc<ListFileInfo>> {
        let files = self.files.read().ok()?;
        files.get(&(format.to_string(), hidebroken)).cloned()
    }

    /// Returns the entry that was replaced
    fn set(&self, format: &str, hidebroken: bool, info: ListFileInfo) -> Option<Arc<ListFileInfo>> {
        match self.files.write() {
            Ok(mut files) => files.insert((format.to_string(), hidebroken), Arc::new(info)),
            Err(_) => None,
        }
    }

    fn remove(&self, format: &str, hidebroken: bool) -> Option<Arc<ListFileInfo>> {
        match self.files.write() {
            Ok(mut files) => files.remove(&(format.to_string(), hidebroken)),
            Err(_) => None,
        }
    }
}

/// Is a request answered by the file with the complete list?
///
/// * `limit` - the limit that is in effect for the request
/// * `count` - number of stations in the file
///
/// The file is written with the default order and without offset. If the
/// limit does not cut it, the file is exactly what the database would answer.
pub fn is_complete_list(order: &str, reverse: bool, offset: u64, limit: u64, count: u64) -> bool {
    order == "name" && !reverse && offset == 0 && limit >= count
}

/// Date in the format of http headers
fn http_date(time: SystemTime) -> String {
    let time: chrono::DateTime<chrono::Utc> = time.into();
    time.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

/// Does the client accept an answer that is compressed with gzip?
fn accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|item| {
            let mut parts = item.split(';');
            let name = parts.next().unwrap_or("").trim();
            let refused = parts.any(|p| {
                let p = p.trim().replace(' ', "");
                p == "q=0" || p == "q=0.0" || p == "q=0.00" || p == "q=0.000"
            });
            (name.eq_ignore_ascii_case("gzip") || name == "*") && !refused
        })
}

/// Did the client send the ETag of the current file?
fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|item| item.trim().trim_start_matches("W/"))
        .any(|item| item == etag || item == "*")
}

fn set_header(response: &mut Response<Body>, name: header::HeaderName, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        response.headers_mut().insert(name, value);
    }
}

/// Answer a request with a file
pub async fn serve(
    info: Arc<ListFileInfo>,
    format: &str,
    headers: &HeaderMap,
    interval: Duration,
) -> Response<Body> {
    let (content_type, disposition) = match headers_for_format(format) {
        Some(headers) => headers,
        None => return (StatusCode::NOT_ACCEPTABLE,).into_response(),
    };
    // the next file is expected when the interval is over
    let max_age = interval.saturating_sub(info.generated.elapsed()).as_secs();

    let mut response = if etag_matches(headers, &info.etag) {
        let mut response = Response::new(Body::empty());
        *response.status_mut() = StatusCode::NOT_MODIFIED;
        response
    } else {
        let gzip = accepts_gzip(headers);
        let (path, size) = if gzip {
            (info.path_gz.clone(), info.size_gz)
        } else {
            (info.path.clone(), info.size)
        };

        let (tx, mut rx) = mpsc::channel::<Chunk>(CHANNEL_SIZE);
        tokio::task::spawn_blocking(move || {
            let mut file = match File::open(&path) {
                Ok(file) => file,
                Err(err) => {
                    error!("List file {}: {}", path.display(), err);
                    let _ = tx.blocking_send(Err(err));
                    return;
                }
            };
            loop {
                let mut buffer = vec![0u8; 2 * CHUNK_SIZE];
                match file.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(len) => {
                        buffer.truncate(len);
                        // waits while the channel is full, fails if the client is gone
                        if tx.blocking_send(Ok(Bytes::from(buffer))).is_err() {
                            break;
                        }
                    }
                    Err(err) => {
                        error!("List file {}: {}", path.display(), err);
                        let _ = tx.blocking_send(Err(err));
                        break;
                    }
                }
            }
        });
        // Wait for the first piece, so a missing file can still be answered with a status code
        let body = match rx.recv().await {
            Some(Ok(first)) => {
                let rest = futures::stream::poll_fn(move |cx| rx.poll_recv(cx));
                Body::from_stream(futures::stream::once(async move { Chunk::Ok(first) }).chain(rest))
            }
            Some(Err(_)) => return (StatusCode::INTERNAL_SERVER_ERROR,).into_response(),
            None => Body::empty(),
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
        set_header(&mut response, header::CONTENT_LENGTH, &size.to_string());
        if gzip {
            response
                .headers_mut()
                .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        }
        response
    };

    set_header(&mut response, header::ETAG, &info.etag);
    set_header(&mut response, header::LAST_MODIFIED, &http_date(info.modified));
    set_header(
        &mut response,
        header::CACHE_CONTROL,
        &format!("public, max-age={}", max_age),
    );
    response
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    // the cache would keep the body, but not these headers
    response.extensions_mut().insert(DoNotCache);
    response
}

/// Writes everything to the file, to the compressed file and to the hash
struct FileSink {
    plain: BufWriter<File>,
    gz: GzEncoder<BufWriter<File>>,
    hasher: Sha256,
    size: u64,
}

impl Write for FileSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.plain.write_all(buf)?;
        self.gz.write_all(buf)?;
        self.hasher.update(buf);
        self.size += buf.len() as u64;
        Ok(buf.len())
    }

    /// Does nothing: serializers flush often, the files are flushed at the end
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl ListSink for FileSink {
    fn finish_sink(&mut self) -> std::io::Result<()> {
        self.plain.flush()?;
        self.gz.try_finish()?;
        self.gz.get_mut().flush()
    }
}

fn file_name(hidebroken: bool, stamp: u64, format: &str) -> String {
    let variant = if hidebroken { "working" } else { "all" };
    format!("{}{}-{}.{}", FILE_PREFIX, variant, stamp, format)
}

/// Write one list. The files appear under their final names when they are complete.
fn generate_one(
    connection: &MysqlConnection,
    dir: &Path,
    format: &str,
    hidebroken: bool,
    stamp: u64,
) -> Result<ListFileInfo> {
    let path = dir.join(file_name(hidebroken, stamp, format));
    let path_gz = dir.join(format!("{}.gz", file_name(hidebroken, stamp, format)));
    let tmp = dir.join(format!("{}.tmp", file_name(hidebroken, stamp, format)));
    let tmp_gz = dir.join(format!("{}.gz.tmp", file_name(hidebroken, stamp, format)));

    let sink = FileSink {
        plain: BufWriter::new(File::create(&tmp)?),
        gz: GzEncoder::new(BufWriter::new(File::create(&tmp_gz)?), Compression::default()),
        hasher: Sha256::new(),
        size: 0,
    };
    let mut writer = ListWriter::new(format, sink)?
        .ok_or_else(|| anyhow::anyhow!("unknown output format '{}'", format))?;
    let mut count: u64 = 0;
    let query = StationQuery::All {
        order: String::from("name"),
        reverse: false,
        hidebroken,
        offset: 0,
        limit: u64::MAX,
    };
    connection.stream_stations(query, &mut |item| {
        writer.item(item.into())?;
        count += 1;
        Ok(true)
    })?;
    let sink = writer.finish()?;
    let size = sink.size;
    let digest = sink.hasher.finalize();
    drop(sink.plain);
    drop(sink.gz);

    let size_gz = std::fs::metadata(&tmp_gz)?.len();
    std::fs::rename(&tmp, &path)?;
    std::fs::rename(&tmp_gz, &path_gz)?;
    Ok(ListFileInfo {
        path,
        path_gz,
        count,
        size,
        size_gz,
        etag: format!("\"{}\"", hex::encode(&digest[..16])),
        modified: SystemTime::now(),
        generated: Instant::now(),
    })
}

/// Remove files that this module wrote in an earlier run of the process
fn remove_old_files(dir: &Path) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let is_ours = name.to_string_lossy().starts_with(FILE_PREFIX);
        let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
        if is_ours && is_file {
            if let Err(err) = std::fs::remove_file(entry.path()) {
                warn!("Unable to remove old list file {}: {}", entry.path().display(), err);
            }
        }
    }
}

fn remove_files(paths: &[PathBuf]) {
    for path in paths {
        if let Err(err) = std::fs::remove_file(path) {
            warn!("Unable to remove list file {}: {}", path.display(), err);
        }
    }
}

/// Write all lists once. Returns the files that were replaced. They may still
/// be read by a running answer, so they are removed with the next run.
fn generate_all(
    list_files: &ListFiles,
    connection: &MysqlConnection,
    dir: &Path,
    formats: &[String],
) -> Vec<PathBuf> {
    let mut replaced = vec![];
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    for format in formats {
        for hidebroken in [false, true] {
            let start = Instant::now();
            match generate_one(connection, dir, format, hidebroken, stamp) {
                Ok(info) => {
                    debug!(
                        "List file {}: {} stations, {} bytes ({} compressed) in {} ms",
                        info.path.display(),
                        info.count,
                        info.size,
                        info.size_gz,
                        start.elapsed().as_millis()
                    );
                    if let Some(old) = list_files.set(format, hidebroken, info) {
                        replaced.push(old.path.clone());
                        replaced.push(old.path_gz.clone());
                    }
                }
                Err(err) => {
                    error!(
                        "Unable to write list file (format {}, hidebroken {}): {:#}",
                        format, hidebroken, err
                    );
                    // an unfinished file must not stay
                    for suffix in ["tmp", "gz.tmp"] {
                        let _ = std::fs::remove_file(dir.join(format!(
                            "{}.{}",
                            file_name(hidebroken, stamp, format),
                            suffix
                        )));
                    }
                    // an old file is used for some time, then the database answers again
                    let too_old = list_files
                        .get(format, hidebroken)
                        .map(|info| info.generated.elapsed() > list_files.interval() * MAX_AGE_INTERVALS)
                        .unwrap_or(false);
                    if too_old {
                        if let Some(old) = list_files.remove(format, hidebroken) {
                            warn!("List file {} is too old, it is not used anymore", old.path.display());
                            replaced.push(old.path.clone());
                            replaced.push(old.path_gz.clone());
                        }
                    }
                }
            }
        }
    }
    replaced
}

/// Start the thread that writes the files. Does nothing if no directory is configured.
pub fn start_generator(list_files: ListFiles, connection: MysqlConnection, dir: &str, formats: &str) {
    if dir.trim().is_empty() {
        return;
    }
    let dir = PathBuf::from(dir.trim());
    let formats: Vec<String> = formats
        .split(',')
        .map(|item| item.trim().to_lowercase())
        .filter(|item| !item.is_empty())
        .filter(|item| {
            let known = headers_for_format(item).is_some();
            if !known {
                error!("list-files-formats: unknown output format '{}'", item);
            }
            known
        })
        .collect();
    if formats.is_empty() || list_files.interval().as_secs() == 0 {
        warn!("No list files are written: no format or no interval is configured");
        return;
    }
    if let Err(err) = std::fs::create_dir_all(&dir) {
        error!("Unable to create directory for list files {}: {}", dir.display(), err);
        return;
    }
    remove_old_files(&dir);
    info!(
        "List files: directory {}, formats {}, interval {} seconds",
        dir.display(),
        formats.join(","),
        list_files.interval().as_secs()
    );
    std::thread::spawn(move || {
        let mut replaced: Vec<PathBuf> = vec![];
        loop {
            let start = Instant::now();
            // files that were replaced one run ago are not read anymore
            remove_files(&replaced);
            replaced = generate_all(&list_files, &connection, &dir, &formats);
            std::thread::sleep(list_files.interval().saturating_sub(start.elapsed()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_complete_list_comes_from_the_file() {
        // limit is high enough for all stations
        assert!(is_complete_list("name", false, 0, 100000, 53000));
        assert!(is_complete_list("name", false, 0, 53000, 53000));
        assert!(is_complete_list("name", false, 0, 1000, 0));
        // the limit would cut the list
        assert!(!is_complete_list("name", false, 0, 52999, 53000));
        assert!(!is_complete_list("name", false, 0, 1000, 53000));
        // other order, direction or start
        assert!(!is_complete_list("votes", false, 0, 100000, 53000));
        assert!(!is_complete_list("random", false, 0, 100000, 53000));
        assert!(!is_complete_list("name", true, 0, 100000, 53000));
        assert!(!is_complete_list("name", false, 1, 100000, 53000));
    }

    #[test]
    fn date_has_the_format_of_http() {
        let time = UNIX_EPOCH + Duration::from_secs(784111777);
        assert_eq!(http_date(time), "Sun, 06 Nov 1994 08:49:37 GMT");
    }

    fn headers(name: header::HeaderName, value: &'static str) -> HeaderMap {
        let mut map = HeaderMap::new();
        map.insert(name, HeaderValue::from_static(value));
        map
    }

    #[test]
    fn gzip_is_only_used_if_accepted() {
        assert!(accepts_gzip(&headers(header::ACCEPT_ENCODING, "gzip")));
        assert!(accepts_gzip(&headers(header::ACCEPT_ENCODING, "br, GZIP;q=0.8, deflate")));
        assert!(accepts_gzip(&headers(header::ACCEPT_ENCODING, "*")));
        assert!(!accepts_gzip(&headers(header::ACCEPT_ENCODING, "br, deflate")));
        assert!(!accepts_gzip(&headers(header::ACCEPT_ENCODING, "gzip;q=0")));
        assert!(!accepts_gzip(&headers(header::ACCEPT_ENCODING, "identity")));
        assert!(!accepts_gzip(&HeaderMap::new()));
    }

    #[test]
    fn etag_of_the_client_is_compared() {
        let etag = "\"abc\"";
        assert!(etag_matches(&headers(header::IF_NONE_MATCH, "\"abc\""), etag));
        assert!(etag_matches(&headers(header::IF_NONE_MATCH, "\"x\", W/\"abc\""), etag));
        assert!(etag_matches(&headers(header::IF_NONE_MATCH, "*"), etag));
        assert!(!etag_matches(&headers(header::IF_NONE_MATCH, "\"abd\""), etag));
        assert!(!etag_matches(&HeaderMap::new(), etag));
    }

    #[test]
    fn file_names_differ_by_variant_time_and_format() {
        assert_eq!(file_name(false, 17, "json"), "stations-all-17.json");
        assert_eq!(file_name(true, 18, "xml"), "stations-working-18.xml");
    }
}
