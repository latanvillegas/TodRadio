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
    for result in results {
        let stationuuid = result.station.new.stationuuid.clone();
        match write_station_result(&mut conn, result) {
            Ok(mut inserted) => inserted_all.append(&mut inserted),
            Err(err) => {
                failed += 1;
                error!(
                    "dbcheck: failed to write check result for station {}: {:#}",
                    stationuuid, err
                );
            }
        }
    }
    if failed > 0 {
        warn!(
            "dbcheck: {} of {} stations failed to be written",
            failed, checked_count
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

/// Write the result of a single station check to the database.
/// Returns the checks that were actually inserted.
fn write_station_result<C>(conn: &mut C, result: StationOldNew) -> Result<Vec<StationCheckItemNew>>
where
    C: DbConnection + DbConnectionWrite,
{
    if result.station.changed() {
        debug!("changed {}", result.station.new.stationuuid);
        conn.update_station_auto(&result.station.new, &sources_to_string(&result.sources))?;
    }
    let (_x, _y, inserted) = conn.insert_checks(vec![result.check])?;
    conn.insert_station_check_steps(&result.steps)?;
    conn.update_station_with_check_data(&inserted, true)?;
    Ok(inserted)
}
