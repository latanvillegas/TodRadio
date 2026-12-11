use crate::check::diff_calc::DiffCalc;
use crate::check::favicon::get_best_icon;
use crate::config::get_station_list_to_update;
use crate::db::DbConnection;
use crate::db::DbConnectionWrite;
use crate::db::models::DbStationItem;
use crate::db::models::DbStationItemEditor;
use crate::db::models::DbStreamingServerNew;
use crate::db::models::StationCheckItemNew;
use crate::db::models::StationCheckStepItemNew;
use crate::rules::ChangeSource;
use crate::rules::ReplaceTables;
use crate::rules::apply_value_sources;
use crate::rules::normalize_station;
use crate::rules::sources_to_string;
use crate::rules::warn_once;
use anyhow::Result;
use av_stream_info_rust;
use av_stream_info_rust::StreamResult;
use rayon::prelude::*;
use reqwest::blocking::Client;
use std;
use std::collections::HashMap;
use std::time::Duration;
use std::time::Instant;
use url::Url;
use uuid::Uuid;
use website_icon_extract::ImageLink;

#[derive(Clone, Debug)]
pub struct StationOldNew {
    pub station: DiffCalc<DbStationItem>,
    pub check: StationCheckItemNew,
    pub steps: Vec<StationCheckStepItemNew>,
    /// Triggers that did change the station in this check
    pub sources: Vec<ChangeSource>,
    /// Favicon was set by stream headers or static list, do not remove it
    pub favicon_pinned: bool,
}

/// returns list of
/// (stepuuid, parentstepuuid, checkitemnew)
fn flatten_check_result(
    stationuuid: String,
    checkuuid: String,
    result: StreamResult,
    parent: Option<String>,
    source: &str,
    timing_ms: u128,
) -> (Vec<StationCheckStepItemNew>, Option<StationCheckItemNew>) {
    let mut list = vec![];
    let url = result.url().to_string();
    let logs = result.log().join("\n");
    let mut found_working: Option<StationCheckItemNew> = None;
    match result.info() {
        Some(info) => {
            found_working = Some(StationCheckItemNew::working(
                stationuuid.clone(),
                checkuuid.to_string(),
                source.to_string(),
                timing_ms,
                url.to_string(),
                info.clone(),
            ));
            let new_item = StationCheckStepItemNew {
                stepuuid: Uuid::new_v4().as_hyphenated().to_string(),
                parent_stepuuid: parent,
                checkuuid,
                stationuuid,
                url,
                urltype: Some("STREAM".to_string()),
                error: None,
            };
            list.push(new_item);
        }
        None => {
            let new_item = StationCheckStepItemNew {
                stepuuid: Uuid::new_v4().as_hyphenated().to_string(),
                parent_stepuuid: parent,
                checkuuid,
                stationuuid,
                url,
                urltype: None,
                error: Some(logs),
            };
            list.push(new_item);
        }
    }
    (list, found_working)
}

fn dbcheck_internal(
    diff: DiffCalc<DbStationItem>,
    source: &str,
    check_user_agent: &str,
    timeout: u64,
    max_depth: u8,
    retries: u8,
) -> StationOldNew {
    let checkuuid = Uuid::new_v4().as_hyphenated().to_string();
    let now = Instant::now();
    trace!(
        "Check started: {} - {}",
        diff.new.stationuuid, diff.new.name
    );
    //let checks: StreamCheckResult = av_stream_info_rust::check_tree(&diff.new.url, timeout as u32, max_depth, retries);
    let checks = av_stream_info_rust::check(
        &diff.new.url,
        timeout as u32,
        check_user_agent,
        max_depth,
        retries,
    );

    let timing_ms = now.elapsed().as_millis();
    let (steps, check) = flatten_check_result(
        diff.new.stationuuid.clone(),
        checkuuid.clone(),
        checks,
        None,
        source,
        timing_ms,
    );
    trace!(
        "Check finished: {} - {}",
        diff.new.stationuuid, diff.new.name
    );

    match check {
        Some(check) => StationOldNew {
            station: diff,
            check,
            steps,
            sources: vec![],
            favicon_pinned: false,
        },
        None => {
            let check = StationCheckItemNew::broken(
                diff.new.stationuuid.clone(),
                checkuuid,
                source.to_string(),
                timing_ms,
            );
            StationOldNew {
                station: diff,
                check,
                steps,
                sources: vec![],
                favicon_pinned: false,
            }
        }
    }
}

pub fn dbcheck<C>(
    mut conn: C,
    source: &str,
    check_user_agent: &str,
    concurrency: usize,
    stations_count: u32,
    timeout: u64,
    max_depth: u8,
    retries: u8,
    add_streaming_servers: bool,
    recheck_existing_favicon: bool,
    enable_extract_favicon: bool,
    favicon_size_min: usize,
    favicon_size_max: usize,
    favicon_size_optimum: usize,
    recheck_stations: bool,
    recheck_interval_hours: u64,
    step_log_max_size: usize,
) -> Result<usize>
where
    C: DbConnection + DbConnectionWrite,
{
    let stations = if recheck_stations {
        // even if recheck is enabled, do unchecked first
        let unchecked_stations = conn.get_unchecked_stations(stations_count)?;
        if unchecked_stations.len() > 0 {
            unchecked_stations
        } else {
            conn.get_stations_to_check(recheck_interval_hours, stations_count)?
        }
    } else {
        conn.get_unchecked_stations(stations_count)?
    };
    let checked_count = stations.len();
    let agent = format!("{}/{}", crate_name!(), crate_version!());

    let client = Client::builder()
        .user_agent(&agent)
        .timeout(Duration::from_secs(timeout))
        .build()?;

    let tables = ReplaceTables::from_config();
    let static_list: HashMap<String, DbStationItemEditor> = match get_station_list_to_update() {
        Some(mutex) => match mutex.lock() {
            Ok(list) => list
                .iter()
                .map(|item| (item.stationuuid.clone(), item.clone()))
                .collect(),
            Err(err) => {
                warn!(
                    "Unable to get station update list from shared memory: {}",
                    err
                );
                HashMap::new()
            }
        },
        None => HashMap::new(),
    };

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(concurrency)
        .build()?;
    let results: Vec<_> = pool.install(|| {
        stations
            .into_par_iter()
            .map(|station| DiffCalc::new(station))
            .map(|diff| {
                dbcheck_internal(diff, source, check_user_agent, timeout, max_depth, retries)
            })
            .map(|mut diff| {
                // value sources: stream headers of the owner win over the static list
                let header = if diff.check.metainfo_overrides_database {
                    debug!("override station: uuid='{}'", diff.station.new.stationuuid);
                    Some(&diff.check)
                } else {
                    None
                };
                // if the check failed, keep what is known from earlier checks
                let header_owned = if diff.check.check_ok {
                    diff.check.metainfo_overrides_database
                } else {
                    diff.station.old.has_extended_info == Some(true)
                };
                let static_entry = static_list.get(&diff.station.new.stationuuid);
                let outcome =
                    apply_value_sources(&mut diff.station.new, header, header_owned, static_entry);
                diff.sources.extend(outcome.sources);
                diff.favicon_pinned = outcome.favicon_pinned;
                diff
            })
            .map(|mut diff| {
                // check current favicon
                if !diff.station.new.favicon.is_empty() && recheck_existing_favicon {
                    trace!(
                        "checking favicon {} '{}'",
                        diff.station.new.stationuuid, diff.station.new.favicon
                    );
                    let request = client.head(&diff.station.new.favicon).send();
                    //let link = ImageLink::new(&diff.station.new.favicon, agent, timeout);
                    let remove = match request {
                        Ok(request) => {
                            let status = request.status();
                            status.is_client_error() || status.is_server_error()
                        }
                        Err(_) => true,
                    };
                    if remove && diff.favicon_pinned {
                        // the favicon is set by stream headers or the static list,
                        // removing it would only make it come back with the next run
                        if warn_once(&format!("favicon-pinned:{}", diff.station.new.stationuuid)) {
                            warn!(
                                "Favicon of station {} '{}' could not be loaded, but it is set by stream headers or the static list: '{}'",
                                diff.station.new.stationuuid,
                                diff.station.new.name,
                                diff.station.new.favicon
                            );
                        }
                    } else if remove {
                        trace!(
                            "removed favicon {} '{}'",
                            diff.station.new.stationuuid, diff.station.new.favicon
                        );
                        // reset favicon, it could not be loaded
                        diff.station.new.set_favicon(String::new());
                        diff.sources.push(ChangeSource::FaviconCheck);
                    }
                }
                diff
            })
            .map(|mut diff| {
                if diff.station.new.favicon.is_empty() && enable_extract_favicon {
                    trace!("searching favicon {}", diff.station.new.stationuuid);
                    let links =
                        ImageLink::from_website(&diff.station.new.homepage, &agent, timeout);
                    if let Ok(links) = links {
                        let icon = get_best_icon(
                            links,
                            favicon_size_optimum,
                            favicon_size_min,
                            favicon_size_max,
                        );
                        if let Some(icon) = icon {
                            diff.station.new.set_favicon(icon.url.to_string());
                            diff.sources.push(ChangeSource::FaviconExtract);
                            trace!(
                                "added favicon {} '{}'",
                                diff.station.new.stationuuid, diff.station.new.favicon
                            );
                        }
                    }
                }
                diff
            })
            .map(|mut diff| {
                let sources = normalize_station(&mut diff.station.new, &tables);
                diff.sources.extend(sources);
                diff
            })
            .collect()
    });

    // do real insert, station by station, so a single failing station
    // does not prevent the others from being written
    let mut inserted_all: Vec<StationCheckItemNew> = vec![];
    let mut failed: usize = 0;
    let mut not_marked: usize = 0;
    for mut result in results {
        cut_steps(&mut result.steps, step_log_max_size);
        let mut outcome = write_station_result(&mut conn, result);
        inserted_all.append(&mut outcome.inserted);
        if outcome.errors > 0 {
            failed += 1;
        }
        if !outcome.marked {
            not_marked += 1;
        }
    }
    if failed > 0 {
        warn!(
            "dbcheck: {} of {} stations had errors while their check result was written",
            failed, checked_count
        );
    }
    if not_marked > 0 {
        error!(
            "dbcheck: {} of {} stations could not be marked as checked, they are in the next round again",
            not_marked, checked_count
        );
    }

    if add_streaming_servers {
        let mut urls_full: Vec<_> = inserted_all
            .iter()
            .filter_map(|station| Url::parse(&station.url).ok())
            .map(|mut url| {
                url.set_path("/");
                url.set_query(None);
                url.set_fragment(None);
                url.to_string()
            })
            .collect();

        urls_full.sort();
        urls_full.dedup();

        if let Err(err) = conn.insert_streaming_servers(
            urls_full
                .drain(..)
                .map(|base_url| DbStreamingServerNew::new(base_url, None, None, None, None, None))
                .collect(),
        ) {
            error!("dbcheck: failed to insert streaming servers: {:#}", err);
        }
    }

    Ok(checked_count)
}

/// Mark at the end of a text that was cut by `cut_text`
const CUT_MARK: &str = "... (cut)";
/// Size of the columns `Url` and `Error` of `StationCheckStep` (TEXT) in bytes
const STEP_TEXT_COLUMN_MAX: usize = 65535;

/// Cut a text to a maximum of `max_bytes` bytes, at a character border.
/// A text that was cut ends with `CUT_MARK`. Returns true if it was cut.
fn cut_text(text: &mut String, max_bytes: usize) -> bool {
    if text.len() <= max_bytes {
        return false;
    }
    let mut end = max_bytes.saturating_sub(CUT_MARK.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push_str(CUT_MARK);
    // only if the limit is shorter than the mark, the mark is ascii
    text.truncate(max_bytes);
    true
}

/// Cut url and log of check steps, so that they always fit into the database.
/// The log of a check comes from the answers of foreign servers and can have any length.
fn cut_steps(steps: &mut [StationCheckStepItemNew], max_bytes: usize) {
    let max_bytes = max_bytes.min(STEP_TEXT_COLUMN_MAX);
    for step in steps.iter_mut() {
        let cut_url = cut_text(&mut step.url, max_bytes);
        let cut_log = match step.error.as_mut() {
            Some(log) => cut_text(log, max_bytes),
            None => false,
        };
        if cut_url || cut_log {
            debug!(
                "dbcheck: check step of station {} was cut to {} bytes",
                step.stationuuid, max_bytes
            );
        }
    }
}

/// The writes of one check result.
/// An own trait, so that order and error handling of `write_station_result`
/// can be tested without a database.
trait CheckResultWriter {
    fn write_station(&mut self, station: &DbStationItem, reason: &str) -> Result<()>;
    /// Returns the checks that were actually inserted
    fn write_check(&mut self, check: StationCheckItemNew) -> Result<Vec<StationCheckItemNew>>;
    /// Update the station with the data of the checks and mark it as locally checked
    fn write_station_check_data(&mut self, checks: &Vec<StationCheckItemNew>) -> Result<()>;
    fn write_steps(&mut self, steps: &[StationCheckStepItemNew]) -> Result<()>;
}

impl<C> CheckResultWriter for C
where
    C: DbConnection + DbConnectionWrite,
{
    fn write_station(&mut self, station: &DbStationItem, reason: &str) -> Result<()> {
        self.update_station_auto(station, reason)
    }
    fn write_check(&mut self, check: StationCheckItemNew) -> Result<Vec<StationCheckItemNew>> {
        let (_existing, _no_station, inserted) = self.insert_checks(vec![check])?;
        Ok(inserted)
    }
    fn write_station_check_data(&mut self, checks: &Vec<StationCheckItemNew>) -> Result<()> {
        self.update_station_with_check_data(checks, true)
    }
    fn write_steps(&mut self, steps: &[StationCheckStepItemNew]) -> Result<()> {
        self.insert_station_check_steps(steps)
    }
}

struct WriteOutcome {
    /// The checks that were actually inserted
    inserted: Vec<StationCheckItemNew>,
    /// Number of writes that failed
    errors: usize,
    /// The station was marked as locally checked, or it does not exist anymore.
    /// If false it is in the next round again.
    marked: bool,
}

/// Write the result of a single station check to the database.
///
/// Whatever a stream did answer and whichever write fails: the station is
/// marked as checked, so that it leaves the queue of stations to check.
/// A station that stays in the queue is checked again in every round and can
/// block the check of all other stations.
///
/// Order: station, check, check data of the station (the mark), steps.
/// - A check that can not be written is replaced by a check with the result "broken".
/// - Check data that can not be written is replaced by the data of a broken check.
/// - The steps are only a log. An error there is logged, nothing more.
fn write_station_result<W>(conn: &mut W, result: StationOldNew) -> WriteOutcome
where
    W: CheckResultWriter,
{
    let stationuuid = result.station.new.stationuuid.clone();
    let mut errors: usize = 0;

    if result.station.changed() {
        debug!("changed {}", stationuuid);
        if let Err(err) =
            conn.write_station(&result.station.new, &sources_to_string(&result.sources))
        {
            errors += 1;
            error!(
                "dbcheck: failed to write changes of station {}: {:#}",
                stationuuid, err
            );
        }
    }

    let broken = StationCheckItemNew::broken(
        stationuuid.clone(),
        result
            .check
            .checkuuid
            .clone()
            .unwrap_or_else(|| Uuid::new_v4().as_hyphenated().to_string()),
        result.check.source.clone(),
        result.check.timing_ms,
    );

    // None: no check could be written at all
    let inserted: Option<Vec<StationCheckItemNew>> = match conn.write_check(result.check) {
        Ok(inserted) => Some(inserted),
        Err(err) => {
            errors += 1;
            error!(
                "dbcheck: failed to write check of station {}, it is written as broken: {:#}",
                stationuuid, err
            );
            match conn.write_check(broken.clone()) {
                Ok(inserted) => Some(inserted),
                Err(err) => {
                    errors += 1;
                    error!(
                        "dbcheck: failed to write broken check of station {}: {:#}",
                        stationuuid, err
                    );
                    None
                }
            }
        }
    };

    // an empty list means that the station does not exist anymore
    let fallback = vec![broken];
    let check_data = inserted.as_ref().unwrap_or(&fallback);
    let marked = match conn.write_station_check_data(check_data) {
        Ok(_) => true,
        Err(err) => {
            errors += 1;
            error!(
                "dbcheck: failed to write check data of station {}: {:#}",
                stationuuid, err
            );
            if check_data.is_empty() {
                false
            } else {
                match conn.write_station_check_data(&fallback) {
                    Ok(_) => true,
                    Err(err) => {
                        errors += 1;
                        error!(
                            "dbcheck: failed to mark station {} as checked: {:#}",
                            stationuuid, err
                        );
                        false
                    }
                }
            }
        }
    };

    let inserted = inserted.unwrap_or_default();
    // steps belong to a check, without a check they can not be written
    if !inserted.is_empty() {
        if let Err(err) = conn.write_steps(&result.steps) {
            errors += 1;
            error!(
                "dbcheck: failed to write check steps of station {}: {:#}",
                stationuuid, err
            );
        }
    }

    WriteOutcome {
        inserted,
        errors,
        marked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWriter {
        calls: Vec<String>,
        fail_station: bool,
        /// fail the check if it is not a broken one
        fail_working_check: bool,
        fail_every_check: bool,
        /// fail the check data if it is not from a broken check
        fail_working_check_data: bool,
        fail_every_check_data: bool,
        fail_steps: bool,
        station_missing: bool,
    }

    impl CheckResultWriter for MockWriter {
        fn write_station(&mut self, _station: &DbStationItem, _reason: &str) -> Result<()> {
            self.calls.push("station".to_string());
            if self.fail_station {
                anyhow::bail!("station");
            }
            Ok(())
        }
        fn write_check(&mut self, check: StationCheckItemNew) -> Result<Vec<StationCheckItemNew>> {
            self.calls
                .push(format!("check({})", if check.check_ok { "ok" } else { "broken" }));
            if self.fail_every_check || (self.fail_working_check && check.check_ok) {
                anyhow::bail!("check");
            }
            if self.station_missing {
                return Ok(vec![]);
            }
            Ok(vec![check])
        }
        fn write_station_check_data(&mut self, checks: &Vec<StationCheckItemNew>) -> Result<()> {
            let kind: Vec<&str> = checks
                .iter()
                .map(|c| if c.check_ok { "ok" } else { "broken" })
                .collect();
            self.calls.push(format!("data({})", kind.join(",")));
            if self.fail_every_check_data
                || (self.fail_working_check_data && checks.iter().any(|c| c.check_ok))
            {
                anyhow::bail!("data");
            }
            Ok(())
        }
        fn write_steps(&mut self, steps: &[StationCheckStepItemNew]) -> Result<()> {
            self.calls.push(format!("steps({})", steps.len()));
            if self.fail_steps {
                anyhow::bail!("Data too long for column 'Error' at row 1");
            }
            Ok(())
        }
    }

    fn result_working() -> StationOldNew {
        let station = DbStationItem {
            stationuuid: "s1".to_string(),
            ..Default::default()
        };
        let mut check =
            StationCheckItemNew::broken("s1".to_string(), "c1".to_string(), "test".to_string(), 5);
        check.check_ok = true;
        StationOldNew {
            station: DiffCalc::new(station),
            check,
            steps: vec![StationCheckStepItemNew {
                stepuuid: "st1".to_string(),
                parent_stepuuid: None,
                checkuuid: "c1".to_string(),
                stationuuid: "s1".to_string(),
                url: "http://example.com/".to_string(),
                urltype: None,
                error: Some("log".to_string()),
            }],
            sources: vec![],
            favicon_pinned: false,
        }
    }

    #[test]
    fn write_all_ok() {
        let mut w = MockWriter::default();
        let outcome = write_station_result(&mut w, result_working());
        assert_eq!(w.calls, vec!["check(ok)", "data(ok)", "steps(1)"]);
        assert_eq!(outcome.errors, 0);
        assert!(outcome.marked);
        assert_eq!(outcome.inserted.len(), 1);
    }

    /// The case of 2026-12-04: the steps can not be written.
    /// The station must be marked as checked before that.
    #[test]
    fn write_steps_fail_station_is_marked() {
        let mut w = MockWriter {
            fail_steps: true,
            ..Default::default()
        };
        let outcome = write_station_result(&mut w, result_working());
        assert_eq!(w.calls, vec!["check(ok)", "data(ok)", "steps(1)"]);
        assert_eq!(outcome.errors, 1);
        assert!(outcome.marked);
        assert_eq!(outcome.inserted.len(), 1);
    }

    #[test]
    fn write_check_fails_broken_is_written() {
        let mut w = MockWriter {
            fail_working_check: true,
            ..Default::default()
        };
        let outcome = write_station_result(&mut w, result_working());
        assert_eq!(
            w.calls,
            vec!["check(ok)", "check(broken)", "data(broken)", "steps(1)"]
        );
        assert_eq!(outcome.errors, 1);
        assert!(outcome.marked);
        assert!(!outcome.inserted[0].check_ok);
        assert_eq!(outcome.inserted[0].checkuuid.as_deref(), Some("c1"));
    }

    #[test]
    fn write_no_check_possible_station_is_marked() {
        let mut w = MockWriter {
            fail_every_check: true,
            ..Default::default()
        };
        let outcome = write_station_result(&mut w, result_working());
        assert_eq!(w.calls, vec!["check(ok)", "check(broken)", "data(broken)"]);
        assert_eq!(outcome.errors, 2);
        assert!(outcome.marked);
        assert!(outcome.inserted.is_empty());
    }

    #[test]
    fn write_check_data_fails_station_is_marked_with_broken() {
        let mut w = MockWriter {
            fail_working_check_data: true,
            ..Default::default()
        };
        let outcome = write_station_result(&mut w, result_working());
        assert_eq!(
            w.calls,
            vec!["check(ok)", "data(ok)", "data(broken)", "steps(1)"]
        );
        assert_eq!(outcome.errors, 1);
        assert!(outcome.marked);
    }

    #[test]
    fn write_nothing_possible_is_reported() {
        let mut w = MockWriter {
            fail_every_check: true,
            fail_every_check_data: true,
            ..Default::default()
        };
        let outcome = write_station_result(&mut w, result_working());
        assert!(!outcome.marked);
        assert!(outcome.errors >= 3);
    }

    #[test]
    fn write_station_change_fails_check_is_written() {
        let mut w = MockWriter {
            fail_station: true,
            ..Default::default()
        };
        let mut result = result_working();
        result.station.new.name = "changed".to_string();
        let outcome = write_station_result(&mut w, result);
        assert_eq!(w.calls, vec!["station", "check(ok)", "data(ok)", "steps(1)"]);
        assert_eq!(outcome.errors, 1);
        assert!(outcome.marked);
    }

    #[test]
    fn write_station_deleted_meanwhile() {
        let mut w = MockWriter {
            station_missing: true,
            ..Default::default()
        };
        let outcome = write_station_result(&mut w, result_working());
        assert_eq!(w.calls, vec!["check(ok)", "data()"]);
        assert_eq!(outcome.errors, 0);
        assert!(outcome.marked);
    }

    #[test]
    fn cut_text_short_is_unchanged() {
        let mut s = "abc".to_string();
        assert!(!cut_text(&mut s, 3));
        assert_eq!(s, "abc");
    }

    #[test]
    fn cut_text_long_ends_with_mark() {
        let mut s = "x".repeat(100_000);
        assert!(cut_text(&mut s, 16384));
        assert_eq!(s.len(), 16384);
        assert!(s.ends_with(CUT_MARK));
    }

    #[test]
    fn cut_text_at_character_border() {
        // 3 bytes per character
        let mut s = "€".repeat(100);
        assert!(cut_text(&mut s, 50));
        assert!(s.len() <= 50);
        assert!(s.ends_with(CUT_MARK));
        assert_eq!(s.trim_end_matches(CUT_MARK).chars().filter(|c| *c == '€').count(), 13);
    }

    #[test]
    fn cut_text_limit_shorter_than_mark() {
        let mut s = "abcdefghijklmnop".to_string();
        assert!(cut_text(&mut s, 4));
        assert_eq!(s.len(), 4);
    }

    #[test]
    fn cut_steps_never_longer_than_the_column() {
        let mut result = result_working();
        result.steps[0].error = Some("y".repeat(200_000));
        result.steps[0].url = "u".repeat(200_000);
        cut_steps(&mut result.steps, 1_000_000);
        assert_eq!(result.steps[0].error.as_ref().unwrap().len(), STEP_TEXT_COLUMN_MAX);
        assert_eq!(result.steps[0].url.len(), STEP_TEXT_COLUMN_MAX);
    }
}
