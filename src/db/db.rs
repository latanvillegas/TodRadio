use crate::db::db_mysql::UrlDuplicates;
use crate::db::models::DBCountry;
use crate::db::models::StationCounts;
use crate::db::models::DbStreamingServerNew;
use crate::db::models::DbStreamingServer;
use crate::db::models::StationCheckStepItem;
use crate::db::models::StationCheckStepItemNew;
use crate::api::data::StationLocal;
use crate::db::models::StationClickItemNew;
use crate::db::models::State;
use crate::db::models::ExtraInfo;
use crate::db::models::DbStationItem;
use crate::db::models::StationCheckItem;
use crate::db::models::StationCheckItemNew;
use crate::db::models::StationChangeItemNew;
use crate::db::models::StationHistoryItem;
use crate::db::models::StationClickItem;
use std::collections::HashMap;
use anyhow::Result;

use super::models::DbStationItemEditor;

pub trait DbConnectionWrite {
    fn set_pull_server_lastid(&self, server: &str, lastid: &str) -> Result<()>;
    fn set_pull_server_lastcheckid(&self, server: &str, lastcheckid: &str) -> Result<()>;
    fn set_pull_server_lastclickid(&self, server: &str, lastclickuuid: &str) -> Result<()>;

    /// The salt of the voter hash. Made once and stored in the database.
    fn get_vote_salt(&self) -> Result<Vec<u8>>;
    /// `voter` is the hash from `crate::api::voter::voter_hash`. A vote counts for `window_seconds`, 0 = forever.
    fn vote_for_station(&self, voter: &[u8; 32], station: Option<DbStationItem>, window_seconds: u64) -> Result<String>;
    fn increase_clicks(&self, ip: &str, station: &DbStationItem, seconds: u64) -> Result<bool>;

    fn add_station_opt(&self, name: Option<String>, url: Option<String>, homepage: Option<String>, favicon: Option<String>,
        countrycode: Option<String>, state: Option<String>, iso_3166_2: Option<String>, language: Option<String>, languagecodes: Option<String>, tags: Option<String>, geo_lat: Option<f64>, geo_long: Option<f64>, max_url_len: usize, tables: &crate::rules::ReplaceTables) -> Result<String>;
    fn insert_streaming_servers(&mut self, items: Vec<DbStreamingServerNew>) -> Result<()>;
    fn update_streaming_servers(&mut self, items: Vec<DbStreamingServer>) -> Result<()>;

    fn update_cache_item(&self, tag: &String, count: u32, count_working: u32, table_name: &str, column_name: &str) -> Result<()>;
    fn insert_to_cache(&self, tags: HashMap<&String, (u32,u32)>, table_name: &str, column_name: &str) -> Result<()>;
    fn remove_from_cache(&self, tags: Vec<&String>, table_name: &str, column_name: &str) -> Result<()>;
    fn resethistory(&mut self) -> Result<()>;

    fn insert_station_by_change(&self, list_station_changes: &[StationChangeItemNew], source: &str) -> Result<Vec<String>>;
    fn insert_checks(&self, list: Vec<StationCheckItemNew>) -> Result<(Vec<StationCheckItemNew>,Vec<StationCheckItemNew>,Vec<StationCheckItemNew>)>;
    fn update_station_with_check_data(&self, list: &Vec<StationCheckItemNew>, local: bool) -> Result<()>;
    fn insert_clicks(&self, list: &Vec<StationClickItemNew>) -> Result<()>;
    fn delete_never_working(&mut self, seconds: u64) -> Result<()>;
    fn delete_were_working(&mut self, seconds: u64) -> Result<()>;
    fn delete_stations(&self, stationuuids: &[String]) -> Result<()>;
    fn delete_old_checks(&mut self, seconds: u64, chunksize: u64) -> Result<()>;
    fn delete_old_clicks(&mut self, seconds: u64, chunksize: u64) -> Result<()>;
    fn delete_from_history_more_than_entries(&mut self, entries: u64) -> Result<()>;
    fn delete_removed_from_history(&mut self) -> Result<()>;
    fn delete_unused_streaming_servers(&mut self, seconds: u64) -> Result<()>;
    fn delete_change_by_uuid(&mut self, changeuuids: &[String]) -> Result<()>;
    fn remove_unused_ip_infos_from_stationclicks(&mut self, seconds: u64) -> Result<()>;
    fn calc_country_field(&mut self) -> Result<()>;
    fn update_station_auto(&mut self, station: &DbStationItem, reason: &str) -> Result<()>;
    fn update_stations_clickcount(&self) -> Result<()>;
    /// Removes the votes that are older than the window and counts the rest into `LocalVotes` of the stations.
    /// `Votes` is that number plus the local votes of the other servers in `servers`, as they were fetched last.
    /// Numbers of other servers that are older than `peer_timeout_seconds` are removed first. 0 = never, for both times
    fn update_stations_votes(&self, window_seconds: u64, peer_timeout_seconds: u64, servers: &[String]) -> Result<()>;
    /// Replaces the numbers that are stored for this server by the list
    fn set_peer_numbers(&self, server: &str, list: &[StationLocal]) -> Result<()>;
    fn insert_station_check_steps(&mut self, station_check_steps: &[StationCheckStepItemNew]) -> Result<()>;
}

pub trait DbConnection {
    // Simple ping method for health checks - executes lightweight query
    fn ping(&self) -> Result<()>;

    fn select_station_check_steps_by_stations(&self, stationuuids: &[String]) -> Result<Vec<StationCheckStepItem>>;

    fn get_station_count_broken(&self) -> Result<u64>;
    fn get_station_count_working(&self) -> Result<u64>;
    /// Working, broken and stations with headers of their owner, in one query
    fn get_station_counts(&self) -> Result<StationCounts>;
    fn get_station_count_todo(&self, hours: u32) -> Result<u64>;
    fn get_deletable_never_working(&self, seconds: u64) -> Result<u64>;
    fn get_deletable_were_working(&self, seconds: u64) -> Result<u64>;
    fn get_tag_count(&self) -> Result<u64>;
    fn get_country_count(&self) -> Result<u64>;
    fn get_language_count(&self) -> Result<u64>;
    fn get_click_count_last_hour(&self) -> Result<u64>;
    fn get_click_count_last_day(&self) -> Result<u64>;
    fn get_stations_to_check(&mut self, hours: u64, itemcount: u32) -> Result<Vec<DbStationItem>>;
    fn get_unchecked_stations(&mut self, itemcount: u32) -> Result<Vec<DbStationItem>>;
    fn get_station_by_uuid(&self, id_str: &str) -> Result<Vec<DbStationItem>>;
    fn get_stations_by_uuid(&self, uuids: Vec<String>) -> Result<Vec<DbStationItem>>;
    fn get_stations_by_column_multiple(&self,column_name: &str,search: Option<String>,exact: bool,order: &str,reverse: bool,hidebroken: bool,offset: u64,limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_by_all(&self,order: &str,reverse: bool,hidebroken: bool,offset: u64,limit: u64) -> Result<Vec<DbStationItem>>;
    /// Run one of the queries for lists of stations and hand the stations to the
    /// callback one by one, instead of collecting them in memory.
    /// The callback returns false to stop early.
    fn stream_stations(&self, query: StationQuery, callback: &mut dyn FnMut(DbStationItem) -> Result<bool>) -> Result<()>;
    fn get_stations_basic_by_all(&self) -> Result<Vec<DbStationItemEditor>>;
    fn get_stations_uuid_order_by_changes(&mut self, min_change_count: u32) -> Result<Vec<String>>;
    fn get_stations_advanced(
        &self,name: Option<String>,name_exact: bool,country: Option<String>,country_exact: bool,countrycode: Option<String>,
        state: Option<String>,state_exact: bool,language: Option<String>,
        language_exact: bool,tag: Option<String>,tag_exact: bool,tag_list: Vec<String>,
        codec: Option<String>,
        bitrate_min: u64,bitrate_max: u64,has_geo_info: Option<bool>,has_extended_info: Option<bool>, is_https: Option<bool>,
        geo_lat: Option<f64>, geo_long: Option<f64>, geo_distance: Option<f64>,
        order: &str,reverse: bool,hidebroken: bool,offset: u64,limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_changes(&self, stationuuid: Option<String>, changeuuid: Option<String>, limit: u64) -> Result<Vec<StationHistoryItem>>;
    /// Like `get_changes`, but the rows are handed to the callback one by one
    fn stream_changes(&self, stationuuid: Option<String>, changeuuid: Option<String>, limit: u64, callback: &mut dyn FnMut(StationHistoryItem) -> Result<bool>) -> Result<()>;

    fn get_stations_broken(&self, offset: u64, limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_topvote(&self, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_topclick(&self, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_lastclick(&self, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_lastchange(&self, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_by_column(&self,column_name: &str,search: String,exact: bool,order: &str,reverse: bool,hidebroken: bool,offset: u64,limit: u64) -> Result<Vec<DbStationItem>>;
    fn get_stations_by_server_uuids(&self,uuids: Vec<String>, order: &str,reverse: bool,hidebroken: bool,offset: u64,limit: u64) -> Result<Vec<DbStationItem>>;
    
    fn get_pull_server_lastid(&self, server: &str) -> Result<Option<String>>;
    fn get_pull_server_lastcheckid(&self, server: &str) -> Result<Option<String>>;
    fn get_pull_server_lastclickid(&self, server: &str) -> Result<Option<String>>;
    
    fn get_extra(&self, table_name: &str, column_name: &str, search: Option<String>, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<ExtraInfo>>;
    fn get_1_n(&self, column: &str, search: Option<String>, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<ExtraInfo>>;
    fn get_countries(&self, search: Option<String>, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<DBCountry>>;
    fn get_states(&self, country: Option<String>, search: Option<String>, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64) -> Result<Vec<State>>;
    fn get_checks(&self, stationuuid: Option<String>, checkuuid: Option<String>, seconds: u64, include_history: bool, limit: u64) -> Result<Vec<StationCheckItem>>;
    fn get_clicks(&self, stationuuid: Option<String>, clickuuid: Option<String>, seconds: u64, limit: u64) -> Result<Vec<StationClickItem>>;
    /// Like `get_checks`, but the rows are handed to the callback one by one
    fn stream_checks(&self, stationuuid: Option<String>, checkuuid: Option<String>, seconds: u64, include_history: bool, limit: u64, callback: &mut dyn FnMut(StationCheckItem) -> Result<bool>) -> Result<()>;
    /// The stations with a local number that is not 0, handed to the callback one by one. Always all of them
    fn stream_local_numbers(&self, callback: &mut dyn FnMut(StationLocal) -> Result<bool>) -> Result<()>;
    /// Like `get_clicks`, but the rows are handed to the callback one by one
    fn stream_clicks(&self, stationuuid: Option<String>, clickuuid: Option<String>, seconds: u64, limit: u64, callback: &mut dyn FnMut(StationClickItem) -> Result<bool>) -> Result<()>;
    
    fn get_duplicated_stations(&self, column_key: &str, max_duplicates: usize) -> Result<Vec<String>>;
    fn find_duplicates_url(&mut self, limit: u64) -> Result<Vec<UrlDuplicates>>;
    fn get_stations_multi_items(&self, column_name: &str) -> Result<HashMap<String, (u32,u32)>>;
    fn get_cached_items(&self, table_name: &str, column_name: &str) -> Result<HashMap<String, (u32, u32)>>;
    
    fn get_servers_to_check(&mut self, hours: u32, chunksize: u32) -> Result<Vec<DbStreamingServer>>;
    fn get_streaming_servers_by_url(&mut self, items: Vec<String>) -> Result<Vec<DbStreamingServer>>;
    fn get_streaming_servers(&self, order: &str,reverse: bool,offset: u64,limit: u64, hidebroken: bool) -> Result<Vec<DbStreamingServer>>;
    fn get_streaming_servers_by_uuids(&self, uuids: Vec<String>, order: &str,reverse: bool,offset: u64,limit: u64) -> Result<Vec<DbStreamingServer>>;
    fn get_streaming_servers_by_station_uuids(&self, uuids: Vec<String>, order: &str,reverse: bool,offset: u64,limit: u64) -> Result<Vec<DbStreamingServer>>;
}

/// A query for a list of stations, see `DbConnection::stream_stations`
#[derive(Debug, Clone)]
pub enum StationQuery {
    All { order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64 },
    TopVote { hidebroken: bool, offset: u64, limit: u64 },
    TopClick { hidebroken: bool, offset: u64, limit: u64 },
    LastClick { hidebroken: bool, offset: u64, limit: u64 },
    LastChange { hidebroken: bool, offset: u64, limit: u64 },
    Broken { offset: u64, limit: u64 },
    /// Search in a column with one value per station
    ByColumn { column: &'static str, search: String, exact: bool, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64 },
    /// Search in a column with a list of values per station (tags, languages), or by url
    ByColumnMultiple { column: &'static str, search: Option<String>, exact: bool, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64 },
    ByUuids(Vec<String>),
    ByServerUuids { uuids: Vec<String>, order: String, reverse: bool, hidebroken: bool, offset: u64, limit: u64 },
    Advanced(Box<StationSearch>),
}

/// Parameters of the advanced station search
#[derive(Debug, Clone)]
pub struct StationSearch {
    pub name: Option<String>,
    pub name_exact: bool,
    pub country: Option<String>,
    pub country_exact: bool,
    pub countrycode: Option<String>,
    pub state: Option<String>,
    pub state_exact: bool,
    pub language: Option<String>,
    pub language_exact: bool,
    pub tag: Option<String>,
    pub tag_exact: bool,
    pub tag_list: Vec<String>,
    pub codec: Option<String>,
    pub bitrate_min: u64,
    pub bitrate_max: u64,
    pub has_geo_info: Option<bool>,
    pub has_extended_info: Option<bool>,
    pub is_https: Option<bool>,
    pub geo_lat: Option<f64>,
    pub geo_long: Option<f64>,
    pub geo_distance: Option<f64>,
    pub order: String,
    pub reverse: bool,
    pub hidebroken: bool,
    pub offset: u64,
    pub limit: u64,
}
