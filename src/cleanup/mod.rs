use crate::{
    DbConnection,
    config::{get_cache_iso_3166_2, get_station_list_to_delete, get_station_list_to_update},
    db::{
        DbConnectionWrite,
        models::{DbStationItem, DbStationItemEditor},
    },
    rules::{
        ReplaceTables, apply_value_sources, normalize_station, sources_to_string,
        static_entry_differs, warn_once,
    },
};
use anyhow::Result;
use std::collections::HashMap;
use uuid::Uuid;

pub fn do_cleanup<C>(
    delete: bool,
    mut conn_readwrite: C,
    click_valid_timeout: u64,
    broken_stations_never_working_timeout: u64,
    broken_stations_timeout: u64,
    checks_timeout: u64,
    clicks_timeout: u64,
    unused_streaming_server_timeout: u64,
    max_station_history: u64,
    recheck_stations: bool,
    chunksize_duplicates: u64,
) -> Result<()>
where
    C: DbConnection + DbConnectionWrite,
{
    let delete_chunksize = 10000;

    let checks_hour = conn_readwrite.get_station_count_todo(1)?;
    let checks_day = conn_readwrite.get_station_count_todo(24)?;
    let stations_broken = conn_readwrite.get_station_count_broken()?;
    let stations_working = conn_readwrite.get_station_count_working()?;
    let stations_todo = conn_readwrite.get_station_count_todo(24)?;
    let stations_deletable_never_worked =
        conn_readwrite.get_deletable_never_working(broken_stations_never_working_timeout)?;
    let stations_deletable_were_working =
        conn_readwrite.get_deletable_were_working(broken_stations_timeout)?;

    // find duplicates, keep a single one out of the list
    let duplicates: Vec<String> = find_duplicates(&mut conn_readwrite, chunksize_duplicates)?
        .into_iter()
        .inspect(|i| info!("Delete duplicate: {} {} {}", i.stationuuid, i.name, i.url))
        .map(|x| x.stationuuid)
        .collect();
    update_stations_by_uuid(&mut conn_readwrite)?;

    if delete {
        conn_readwrite.delete_stations(&duplicates)?;
        delete_stations_by_uuid(&conn_readwrite)?;
        conn_readwrite.delete_removed_from_history()?;
        if broken_stations_never_working_timeout > 0 {
            conn_readwrite.delete_never_working(broken_stations_never_working_timeout)?;
        }
        if broken_stations_timeout > 0 {
            if recheck_stations {
                conn_readwrite.delete_were_working(broken_stations_timeout)?;
            } else {
                warn!(
                    "Do not delete broken stations because recheck is disabled. (Never working stations delete not affected.)"
                )
            }
        }
        if max_station_history > 0 {
            conn_readwrite.delete_from_history_more_than_entries(max_station_history)?;
        }
        if checks_timeout > 0 {
            conn_readwrite.delete_old_checks(checks_timeout, delete_chunksize)?;
        }
        if clicks_timeout > 0 {
            conn_readwrite.delete_old_clicks(clicks_timeout, delete_chunksize)?;
        }
        if unused_streaming_server_timeout > 0 {
            conn_readwrite.delete_unused_streaming_servers(unused_streaming_server_timeout)?;
        }
    }

    conn_readwrite.update_stations_clickcount()?;
    conn_readwrite.remove_unused_ip_infos_from_stationclicks(click_valid_timeout)?;
    conn_readwrite.calc_country_field()?;
    calc_country_subdivision_field(&mut conn_readwrite)?;

    info!(
        "STATS: {} Checks/Hour, {} Checks/Day, {} Working stations, {} Broken stations, {} to do, deletable {} + {}, duplicates_deleted {}",
        checks_hour,
        checks_day,
        stations_working,
        stations_broken,
        stations_todo,
        stations_deletable_never_worked,
        stations_deletable_were_working,
        duplicates.len(),
    );
    Ok(())
}

fn find_duplicates<C>(conn_readwrite: &mut C, limit: u64) -> Result<Vec<DbStationItem>>
where
    C: DbConnection + DbConnectionWrite,
{
    debug!("find_duplicates(limit={limit})", limit = limit);
    // get list of stations that should not be deleted because they are in the main list
    let station_list_to_update: Vec<DbStationItemEditor> = match get_station_list_to_update() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get station update list from shared memory: {}",
                    err
                );
                vec![]
            }
        },
        None => vec![],
    };
    let uuid_list_to_keep: Vec<String> = station_list_to_update
        .into_iter()
        .map(|i| i.stationuuid)
        .collect();
    debug!(
        "find_duplicates() stations_to_keep {}",
        uuid_list_to_keep.len()
    );

    let mut list_to_delete = vec![];
    let list = conn_readwrite.find_duplicates_url(limit)?;
    for item in list {
        debug!("Searching duplicates for url='{url}'", url = item.url);
        // find variants of the url
        let mut result: Vec<_> = conn_readwrite.get_stations_by_column_multiple(
            "Url",
            Some(item.url),
            true,
            "clickcount",
            false,
            false,
            0,
            1000,
        )?;

        // search the variant to keep
        let mut found_uuid_to_keep = None;
        for station in result.iter() {
            if uuid_list_to_keep.contains(&station.stationuuid) {
                // keep this one, delete all others
                found_uuid_to_keep = Some(station.stationuuid.clone());
                debug!(
                    "Found duplicate to keep in override list: uuid={uuid}",
                    uuid = station.stationuuid
                );
            }
        }
        if let Some(found_uuid_to_keep) = found_uuid_to_keep {
            // delete all but the found uuid
            let result_len_before = result.len();
            let result: Vec<_> = result
                .into_iter()
                .filter(|i| !i.stationuuid.eq(&found_uuid_to_keep)).collect();
            debug!("Delete {} from {}", result.len(), result_len_before);
            list_to_delete.extend(result);
        } else {
            // delete all but the first entry
            let result_len_before = result.len();
            result.swap_remove(0);
            debug!("Delete {} from {}", result.len(), result_len_before);
            list_to_delete.extend(result);
        }
    }
    Ok(list_to_delete)
}

/// Apply the static list of station corrections (db.radio-browser.info).
///
/// A station is only written if the entry really changes something,
/// which creates a regular change with source "static-db".
/// Stations that are maintained by their owner with stream headers are skipped.
pub fn update_stations_by_uuid<C>(conn: &mut C) -> Result<()>
where
    C: DbConnection + DbConnectionWrite,
{
    debug!("update_stations_by_uuid()");
    let uuid_list_to_update: Vec<DbStationItemEditor> = match get_station_list_to_update() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get station update list from shared memory: {}",
                    err
                );
                vec![]
            }
        },
        None => vec![],
    };

    let len: usize = uuid_list_to_update.len();
    debug!("update_stations_by_uuid() Found stations: {}", len);
    let tables = ReplaceTables::from_config();
    let mut changed: usize = 0;
    let mut skipped: usize = 0;
    let mut failed: usize = 0;
    for chunk in uuid_list_to_update.chunks(500) {
        let uuids: Vec<String> = chunk.iter().map(|i| i.stationuuid.clone()).collect();
        let stations: HashMap<String, DbStationItem> = conn
            .get_stations_by_uuid(uuids)?
            .into_iter()
            .map(|station| (station.stationuuid.clone(), station))
            .collect();
        for entry in chunk {
            let current = match stations.get(&entry.stationuuid) {
                Some(current) => current,
                None => continue,
            };
            let header_owned = current.has_extended_info == Some(true);
            let mut new = current.clone();
            let outcome = apply_value_sources(&mut new, None, header_owned, Some(entry));
            if outcome.static_skipped {
                skipped += 1;
                if warn_once(&format!("static-skipped:{}", current.stationuuid)) {
                    warn!(
                        "Station {} '{}' is in the static update list, but its owner sets the values with stream headers. The static entry is ignored. (values differ: {})",
                        current.stationuuid,
                        current.name,
                        static_entry_differs(current, entry, &tables)
                    );
                }
                continue;
            }
            let mut sources = outcome.sources;
            sources.extend(normalize_station(&mut new, &tables));
            if new != *current {
                match conn.update_station_auto(&new, &sources_to_string(&sources)) {
                    Ok(_) => changed += 1,
                    Err(err) => {
                        failed += 1;
                        error!(
                            "update_stations_by_uuid: failed to update station {}: {:#}",
                            current.stationuuid, err
                        );
                    }
                }
            }
        }
    }
    debug!(
        "update_stations_by_uuid() done: {} in list, {} changed, {} skipped (stream headers), {} failed",
        len, changed, skipped, failed
    );
    Ok(())
}

pub fn delete_stations_by_uuid<C>(conn: &C) -> Result<()>
where
    C: DbConnection + DbConnectionWrite,
{
    let uuid_list_to_delete: Vec<Uuid> = match get_station_list_to_delete() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get station deletion list from shared memory: {}",
                    err
                );
                vec![]
            }
        },
        None => vec![],
    };
    let uuid_str_list_to_delete: Vec<String> = uuid_list_to_delete
        .into_iter()
        .map(|item| item.to_string())
        .collect();
    conn.delete_stations(&uuid_str_list_to_delete)?;
    Ok(())
}

pub fn calc_country_subdivision_field<C>(conn: &mut C) -> Result<()>
where
    C: DbConnection + DbConnectionWrite,
{
    let map: HashMap<String, String> = match get_cache_iso_3166_2() {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!(
                    "Unable to get iso-3166-2 mapping list from shared memory: {}",
                    err
                );
                HashMap::new()
            }
        },
        None => HashMap::new(),
    };
    conn.calc_country_subdivision_field(&map)?;
    Ok(())
}
