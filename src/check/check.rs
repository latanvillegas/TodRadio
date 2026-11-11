use crate::check::diff_calc::DiffCalc;
use crate::check::favicon::get_best_icon;
use crate::config::get_cache_language_replace;
use crate::config::get_cache_language_to_code;
use crate::config::get_cache_tags_replace;
use crate::db::DbConnection;
use crate::db::DbConnectionWrite;
use crate::db::models::DbStationItem;
use crate::db::models::DbStreamingServerNew;
use crate::db::models::StationCheckItemNew;
use crate::db::models::StationCheckStepItemNew;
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

    let languages_cache: HashMap<String, String> = match get_cache_language_replace() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get language mapping cache from shared memory: {}",
                    err
                );
                HashMap::new()
            }
        },
        None => HashMap::new(),
    };

    let tags_cache: HashMap<String, String> = match get_cache_tags_replace() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get tag mapping cache from shared memory: {}",
                    err
                );
                HashMap::new()
            }
        },
        None => HashMap::new(),
    };

    let language_to_code_cache: HashMap<String, String> = match get_cache_language_to_code() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get language mapping cache from shared memory: {}",
                    err
                );
                HashMap::new()
            }
        },
        None => HashMap::new(),
    };

    let mut code_to_language_cache: HashMap<String, String> = HashMap::new();
    for (key, value) in language_to_code_cache.iter() {
        code_to_language_cache
            .entry(value.clone())
            .or_insert(key.clone());
    }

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
                if diff.check.metainfo_overrides_database {
                    debug!("override station: uuid='{}'", diff.station.new.stationuuid);
                    if let Some(name) = diff.check.name.clone() {
                        diff.station.new.set_name(name);
                    }
                    if let Some(homepage) = diff.check.homepage.clone() {
                        diff.station.new.set_homepage(homepage);
                    }
                    if let Some(loadbalancer) = diff.check.loadbalancer.clone() {
                        diff.station.new.set_url(loadbalancer);
                    }
                    if let Some(countrycode) = diff.check.countrycode.clone() {
                        diff.station.new.set_countrycode(countrycode);
                    }
                    if diff.check.countrysubdivisioncode.is_some() {
                        diff.station.new.set_iso_3166_2(
                            diff.check
                                .countrysubdivisioncode
                                .clone()
                                .map(|s| s.to_uppercase().to_string()),
                        );
                    }
                    if let Some(tags) = diff.check.tags.clone() {
                        diff.station.new.set_tags(tags);
                    }
                    if let Some(favicon) = diff.check.favicon.clone() {
                        diff.station.new.set_favicon(favicon);
                    }
                    if diff.check.geo_lat.is_some() {
                        diff.station.new.geo_lat = diff.check.geo_lat.clone();
                    }
                    if diff.check.geo_long.is_some() {
                        diff.station.new.geo_long = diff.check.geo_long.clone();
                    }
                    if let Some(languagecodes) = diff.check.languagecodes.clone() {
                        diff.station.new.set_languagecodes(languagecodes);
                    }
                }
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
                    if remove {
                        trace!(
                            "removed favicon {} '{}'",
                            diff.station.new.stationuuid, diff.station.new.favicon
                        );
                        // reset favicon, it could not be loaded
                        diff.station.new.set_favicon(String::new());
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
                let lang_copy = diff.station.new.language.clone();
                let mut lang_trimmed: Vec<&str> = lang_copy
                    .split(",")
                    .by_ref()
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .map(|item| match languages_cache.get(&item.to_string()) {
                        Some(item_replaced) => {
                            trace!("replace '{}' -> '{}'", item, item_replaced);
                            item_replaced
                        }
                        None => item,
                    })
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .collect();

                for code in diff.station.old.languagecodes.split(",") {
                    trace!("try to map language code {}", code);
                    let code = code.to_lowercase();
                    let language = code_to_language_cache.get(&code);
                    match language {
                        Some(language) => {
                            trace!("mapping code to language {} -> {}", code, language);
                            lang_trimmed.push(&language);
                        }
                        None => {}
                    };
                }

                lang_trimmed.sort();
                lang_trimmed.dedup();

                diff.station.new.set_language(lang_trimmed.join(","));
                diff
            })
            .map(|mut diff| {
                let tags_copy = diff.station.new.tags.to_lowercase().clone();
                let mut tags_trimmed: Vec<&str> = tags_copy
                    .split(",")
                    .by_ref()
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .map(|item| match tags_cache.get(&item.to_string()) {
                        Some(item_replaced) => {
                            trace!("replace '{}' -> '{}'", item, item_replaced);
                            item_replaced
                        }
                        None => item,
                    })
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .collect();
                tags_trimmed.sort();
                tags_trimmed.dedup();
                diff.station.new.set_tags(tags_trimmed.join(","));
                diff
            })
            .map(|mut diff| {
                let language = diff.station.new.language.clone();
                // convert each language to code
                let lang_trimmed: Vec<&str> = language
                    .split(",")
                    .by_ref()
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .filter_map(|item| {
                        let detected = language_to_code_cache.get(item);
                        detected
                    })
                    .map(|item| item.as_ref())
                    .collect();
                let mut lang_trimmed: Vec<String> =
                    lang_trimmed.into_iter().map(|x| x.to_lowercase()).collect();
                lang_trimmed.sort();
                lang_trimmed.dedup();
                let codes = diff.station.new.languagecodes.to_lowercase().clone();
                // cleanup current codes
                let codes_trimmed: Vec<&str> = codes
                    .split(",")
                    .by_ref()
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .collect();
                let mut codes_trimmed: Vec<String> = codes_trimmed
                    .into_iter()
                    .map(|item| item.to_lowercase())
                    .collect();
                codes_trimmed.extend(lang_trimmed);
                codes_trimmed.sort();
                codes_trimmed.dedup();
                diff.station.new.set_languagecodes(codes_trimmed.join(","));
                diff
            })
            .map(|mut diff| {
                diff.station.new.set_homepage(
                    Url::parse(&diff.station.new.homepage)
                        .map(|u| u.to_string())
                        .unwrap_or_default(),
                );
                diff.station.new.set_url(
                    Url::parse(&diff.station.new.url)
                        .map(|u| u.to_string())
                        .unwrap_or_default(),
                );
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
        conn.update_station_auto(&result.station.new, "AUTO")?;
    }
    let (_x, _y, inserted) = conn.insert_checks(vec![result.check])?;
    conn.insert_station_check_steps(&result.steps)?;
    conn.update_station_with_check_data(&inserted, true)?;
    Ok(inserted)
}
