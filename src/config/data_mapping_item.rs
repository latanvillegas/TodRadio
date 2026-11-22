use anyhow::Result;
use reqwest::Url;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use uuid::Uuid;

use crate::db::models::DbStationItemEditor;

#[derive(Debug, Clone, Deserialize)]
struct DataMappingItem {
    from: String,
    to: String,
    /// only in the ISO 3166-2 list: code of the subdivision this one belongs to
    #[serde(default)]
    parent: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct DataListItem {
    uuid: Uuid,
}

pub fn read_list_station_json_file(file_path: &str) -> Result<Vec<DbStationItemEditor>> {
    debug!("read_list_station_json_file()");
    match Url::parse(file_path) {
        Ok(url) => {
            debug!("Remote url: {}", url);
            read_list_station_json_file_reader(reqwest::blocking::get(url)?)
        }
        Err(_) => {
            debug!("Local path: {}", file_path);
            read_list_station_json_file_reader(File::open(file_path)?)
        }
    }
}

pub fn read_list_csv_file(file_path: &str) -> Result<Vec<Uuid>> {
    debug!("read_list_csv_file()");
    match Url::parse(file_path) {
        Ok(url) => {
            debug!("Remote url: {}", url);
            read_list_csv_file_reader(reqwest::blocking::get(url)?)
        }
        Err(_) => {
            debug!("Local path: {}", file_path);
            read_list_csv_file_reader(File::open(file_path)?)
        }
    }
}

/// Read a list with the columns `from`, `to` and `parent`.
/// Returns the mapping from -> to and the mapping from -> parent.
pub fn read_map_csv_file_with_parent(
    file_path: &str,
) -> Result<(HashMap<String, String>, HashMap<String, String>)> {
    let items = match Url::parse(file_path) {
        Ok(url) => read_map_csv_items(reqwest::blocking::get(url)?)?,
        Err(_) => read_map_csv_items(File::open(file_path)?)?,
    };
    let mut map = HashMap::new();
    let mut parents = HashMap::new();
    for item in items {
        if let Some(parent) = item.parent.filter(|parent| !parent.trim().is_empty()) {
            parents.insert(item.from.clone(), parent);
        }
        map.entry(item.from).or_insert(item.to);
    }
    Ok((map, parents))
}

fn read_map_csv_items<R>(reader: R) -> Result<Vec<DataMappingItem>>
where
    R: Read,
{
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .delimiter(b';')
        .comment(Some(b'#'))
        .from_reader(reader);
    let mut list = vec![];
    for result in rdr.deserialize() {
        list.push(result?);
    }
    Ok(list)
}

pub fn read_map_csv_file(file_path: &str) -> Result<HashMap<String, String>> {
    debug!("read_map_csv_file()");
    match Url::parse(file_path) {
        Ok(url) => {
            debug!("Remote url: {}", url);
            read_map_csv_file_reader(reqwest::blocking::get(url)?)
        }
        Err(_) => {
            debug!("Local path: {}", file_path);
            read_map_csv_file_reader(File::open(file_path)?)
        }
    }
}

fn read_list_station_json_file_reader<R>(reader: R) -> Result<Vec<DbStationItemEditor>>
where
    R: Read,
{
    debug!("read_list_station_json_file_reader() loading..");
    let items: Vec<DbStationItemEditor> = serde_json::from_reader(reader)?;
    debug!(
        "read_list_station_json_file_reader() loaded {} items",
        items.len()
    );
    Ok(items)
}

fn read_list_csv_file_reader<R>(reader: R) -> Result<Vec<Uuid>>
where
    R: Read,
{
    debug!("read_list_csv_file_reader() loading.. ");
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .delimiter(b';')
        .comment(Some(b'#'))
        .from_reader(reader);
    let mut r: Vec<Uuid> = vec![];
    for result in rdr.deserialize() {
        let record: DataListItem = result?;
        trace!("loaded map record: {:?}", record);
        if !r.contains(&record.uuid) {
            r.push(record.uuid);
        } else {
            error!("Duplicate key in file: {}", record.uuid);
        }
    }
    debug!("read_list_csv_file_reader() loaded {} items", r.len());
    Ok(r)
}

fn read_map_csv_file_reader<R>(reader: R) -> Result<HashMap<String, String>>
where
    R: Read,
{
    debug!("read_map_csv_file_reader() loading..");
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .delimiter(b';')
        .comment(Some(b'#'))
        .from_reader(reader);
    let mut r: HashMap<String, String> = HashMap::new();
    for result in rdr.deserialize() {
        let record: DataMappingItem = result?;
        trace!("loaded map record: {:?}", record);
        if !r.contains_key(&record.from) {
            r.insert(record.from, record.to);
        } else {
            error!("Duplicate key in file: {}", record.from);
        }
    }
    debug!("read_map_csv_file_reader() loaded {} items", r.len());
    Ok(r)
}
