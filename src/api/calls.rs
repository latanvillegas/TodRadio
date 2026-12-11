//! The endpoints of the API that are not tied to a web server: the request
//! is described by `AllParameters`, the answer is an `ApiResponse`.
//! Used by the rouille server and by axum (`src/api_axum/other.rs`).

use crate::api::all_params::AllParameters;
use crate::api::api_response::ApiResponse;
use crate::api::data::ApiConfig;
use crate::api::data::ApiCountry;
use crate::api::data::ApiLanguage;
use crate::api::data::ApiStreamingServer;
use crate::api::data::ResultMessage;
use crate::api::data::Station;
use crate::api::data::StationAddResult;
use crate::api::data::StationCachedInfo;
use crate::api::data::StationCheck;
use crate::api::data::StationCheckStep;
use crate::api::data::StationClick;
use crate::api::data::StationHistoryCurrent;
use crate::api::data::Status;
use crate::config::Config;
use crate::db::models::DbStationItem;
use crate::db::models::ExtraInfo;
use crate::db::models::State;
use crate::db::DbConnection;
use crate::db::DbConnectionWrite;
use crate::prometheus_exporter::RegistryLinks;

use anyhow::Result;
use dns_lookup::lookup_addr;
use dns_lookup::lookup_host;
use handlebars::{to_json, Handlebars};
use serde::{Deserialize, Serialize};
use serde_json::value::Map;
use std::fs::File;

#[derive(Serialize, Deserialize)]
pub struct ServerEntry {
    ip: String,
    name: String
}

fn get_only_first_item(mut stations: Vec<DbStationItem>) -> Option<DbStationItem>{
    if stations.len() == 1 {
        Some(stations.pop().unwrap())
    } else {
        None
    }
}

fn dns_resolve(format : &str) -> Result<ApiResponse> {
    let hostname = "all.api.radio-browser.info";
    let ips: Vec<std::net::IpAddr> = lookup_host(hostname)?.collect();
    let mut list: Vec<ServerEntry> = Vec::new();
    for ip in ips {
        let ip_str : String = format!("{}",ip);
        let name : String = lookup_addr(&ip)?;
        let item = ServerEntry{ip: ip_str, name};
        list.push(item);
    }

    match format {
        "json" => Ok(ApiResponse::Text(serde_json::to_string(&list)?)),
        _ => Ok(ApiResponse::NotFound)
    }
}

fn encode_changes(list : Vec<StationHistoryCurrent>, format : &str) -> Result<ApiResponse> {
    Ok(match format {
        "csv" => {
            ApiResponse::Text(StationHistoryCurrent::serialize_changes_list_csv(list)?)
        },
        "json" => {
            ApiResponse::Text(serde_json::to_string(&list)?)
        },
        "xml" => {
            ApiResponse::Text(StationHistoryCurrent::serialize_changes_list(list)?)
        },
        _ => ApiResponse::UnknownContentType
    })
}

fn encode_message(status: Result<String>, format : &str) -> Result<ApiResponse> {
    Ok(match format {
        "json" => {
            match status {
                Ok(message) => ApiResponse::Text(serde_json::to_string(&ResultMessage::new(true,message))?),
                Err(err) => ApiResponse::Text(serde_json::to_string(&ResultMessage::new(false,err.to_string()))?),
            }
        },
        "xml" => {
            match status {
                Ok(message) => ApiResponse::Text(ResultMessage::new(true,message).serialize_xml()?),
                Err(err) => ApiResponse::Text(ResultMessage::new(false,err.to_string()).serialize_xml()?),
            }
        },
        _ => ApiResponse::UnknownContentType
    })
}

fn encode_station_url<A>(connection_readwrite: &A, station: Option<DbStationItem>, ip: &str, format : &str, seconds: u64, registry: RegistryLinks) -> Result<ApiResponse> where A: DbConnection + DbConnectionWrite {
    Ok(match station {
        Some(station) => {
            registry.clicks.inc();
            let click_result = connection_readwrite.increase_clicks(&ip, &station, seconds);
            if let Err(err) = click_result {
                error!("{}", err);
            };
            let station = station.into();
            match format {
                "json" => {
                    let s = Station::extract_cached_info(station, "retrieved station url");
                    ApiResponse::Text(serde_json::to_string(&s)?)
                },
                "xml" => {
                    let s = Station::extract_cached_info(station, "retrieved station url");
                    ApiResponse::Text(StationCachedInfo::serialize_cached_info(s)?)
                },
                "m3u" => {
                    let list = vec![station];
                    ApiResponse::Text(Station::serialize_to_m3u(list, true))
                },
                "pls" => {
                    let list = vec![station];
                    ApiResponse::Text(Station::serialize_to_pls(list, true))
                },
                "soundtouch" => {
                    let list = vec![station];
                    ApiResponse::Text(Station::serialize_to_soundtouch(list)?)
                }
                _ => ApiResponse::UnknownContentType
            }
        },
        _ => ApiResponse::NotFound
    })
}

fn encode_states(list : Vec<State>, format : &str) -> Result<ApiResponse> {
    Ok(match format {
        "csv" => {
            ApiResponse::Text(State::serialize_state_list_csv(list)?)
        },
        "json" => {
            ApiResponse::Text(serde_json::to_string(&list)?)
        },
        "xml" => {
            ApiResponse::Text(State::serialize_state_list(list)?)
        },
        _ => ApiResponse::UnknownContentType
    })
}

fn encode_extra(list : Vec<ExtraInfo>, format : &str, tag_name: &str) -> Result<ApiResponse> {
    Ok(match format {
        "csv" => {
            ApiResponse::Text(ExtraInfo::serialize_extra_list_csv(list)?)
        },
        "json" => {
            ApiResponse::Text(serde_json::to_string(&list)?)
        },
        "xml" => {
            ApiResponse::Text(ExtraInfo::serialize_extra_list(list, tag_name)?)
        },
        _ => ApiResponse::UnknownContentType
    })
}

fn get_status<A>(connection_readonly: &A) -> Result<Status> where A: DbConnection {
    let version = env!("CARGO_PKG_VERSION");
    Ok(
        Status::new(
            1,
            Some(version.to_string()),
            "OK".to_string(),
            connection_readonly.get_station_count_working()?,
            connection_readonly.get_station_count_broken()?,
            connection_readonly.get_tag_count()?,
            connection_readonly.get_click_count_last_hour()?,
            connection_readonly.get_click_count_last_day()?,
            connection_readonly.get_language_count()?,
            connection_readonly.get_country_count()?,
        )
    )
}

fn send_file(path: &str, content_type: &'static str) -> ApiResponse {
    let file = File::open(path);
    match file {
        Ok(file) => ApiResponse::File(content_type.to_string(), file),
        _ => ApiResponse::NotFound,
    }
}

pub fn do_api_calls<DBRead,DBWrite>(
    all_params: AllParameters,
    connection_readwrite: &DBWrite,
    connection_readonly: &DBRead,
    config: Config,
    registry: RegistryLinks,
    base_url: String,
    content_type: &str,
    remote_ip: std::net::IpAddr,
) -> Result<(bool, ApiResponse)> where
    DBWrite: DbConnection + DbConnectionWrite,
    DBRead: DbConnection,
{
    use percent_encoding::percent_decode_str;
    trace!("content_type: {}", content_type);
    let parts : Vec<&str> = all_params.url.split('?').collect();
    let items : Vec<String> = parts[0].split('/').map(|item| {
        let x = percent_decode_str(item);
        let y = x.decode_utf8_lossy();
        y.into_owned()
    }).collect();

    if items.len() == 2 {
        let file_name: &str = &items[1];
        match file_name {
            "metrics" => {
                if config.prometheus_exporter {
                    Ok((false, crate::prometheus_exporter::render(connection_readonly, config.broken_stations_never_working_timeout.as_secs(), config.broken_stations_timeout.as_secs(), registry)?))
                }else{
                    Ok((true, ApiResponse::Locked("Exporter not enabled!".to_string())))
                }
            },
            // Health check endpoint for Kubernetes HTTP probes  
            // Uses lightweight SELECT 1 query to verify database connectivity
            "health" => {
                match connection_readonly.ping() {
                    Ok(_) => Ok((false, ApiResponse::Text("OK".to_string()))),
                    Err(err) => {
                        error!("Health check failed - database ping error: {}", err);
                        Ok((false, ApiResponse::ServerError("Database unavailable".to_string())))
                    }
                }
            },
            "ping" => {
                Ok((false, ApiResponse::Text("OK".to_string())))
            },
            "favicon.ico" => Ok((true,send_file(&format!("{}/{}",config.static_files_dir,"favicon.ico"), "image/png"))),
            "robots.txt" => Ok((true,send_file(&format!("{}/{}",config.static_files_dir,"robots.txt"), "text/plain"))),
            "main.css" => Ok((true,send_file(&format!("{}/{}",config.static_files_dir,"main.css"),"text/css"))),
            "" => {
                let mut handlebars = Handlebars::new();
                let y = handlebars.register_template_file("docs.hbs", &format!("{}/{}",config.static_files_dir,"docs.hbs"));
                if y.is_ok() {
                    let pkg_version = env!("CARGO_PKG_VERSION");
                    let mut data = Map::new();
                    data.insert(String::from("API_SERVER"), to_json(base_url));
                    data.insert(String::from("SERVER_VERSION"), to_json(format!("{version}",version = pkg_version)));
                    let rendered = handlebars.render("docs.hbs", &data)?;
                    Ok((true, ApiResponse::Text(rendered)))
                }else{
                    error!("unable register template file: docs.hbs");
                    Ok((false, ApiResponse::ServerError("unable to render docs".to_string())))
                }
            }
            _ => Ok((false, ApiResponse::NotFound)),
        }
    } else if items.len() == 3 {
        let format:&str = &items[1];
        let command:&str = &items[2];
        let filter : Option<String> = None;

        match command {
            "languages" => Ok((true,ApiLanguage::get_response(connection_readonly.get_extra("LanguageCache", "LanguageName", filter, all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
            "countries" => Ok((true,ApiCountry::get_response(connection_readonly.get_countries(filter, all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
            "countrycodes" => Ok((true,encode_extra(connection_readonly.get_1_n("CountryCode", filter, all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format, "countrycode")?)),
            "states" => Ok((true,encode_states(connection_readonly.get_states(None, filter, all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
            "codecs" => Ok((true,encode_extra(connection_readonly.get_1_n("Codec", filter, all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format, "codec")?)),
            "tags" => Ok((true,encode_extra(connection_readonly.get_extra("TagCache", "TagName", filter, all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format, "tag")?)),
            "stations" => Ok((true,Station::get_response(connection_readonly.get_stations_by_all(&all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?.drain(..).map(|x|x.into()).collect(), format)?)),
            "servers" => Ok((true,dns_resolve(format)?)),
            "stats" => Ok((true,Status::encode_status(get_status(connection_readonly)?, format, &config.static_files_dir))),
            "checks" => Ok((true,StationCheck::get_response(connection_readonly.get_checks(None, all_params.param_last_checkuuid, all_params.param_seconds, false, all_params.param_limit)?.drain(..).map(|x|x.into()).collect(),format)?)),
            "clicks" => Ok((true,StationClick::get_response(connection_readonly.get_clicks(None, all_params.param_last_clickuuid, all_params.param_seconds, all_params.param_limit)?.drain(..).map(|x|x.into()).collect(),format)?)),
            "checksteps" => Ok((true,StationCheckStep::get_response(connection_readonly.select_station_check_steps_by_stations(&all_params.param_uuids)?.drain(..).map(|x|x.into()).collect(), format)?)),
            "add" => Ok((false,StationAddResult::from(connection_readwrite.add_station_opt(all_params.param_name, all_params.param_url, all_params.param_homepage, all_params.param_favicon, all_params.param_countrycode, all_params.param_state, all_params.param_iso_3166_2, all_params.param_language, all_params.param_language_codes, all_params.param_tags, all_params.param_geo_lat, all_params.param_geo_long, config.max_url_len, &crate::rules::ReplaceTables::from_config())).get_response(format)?)),
            "config" => Ok((true,ApiConfig::get_response(config.into(),format)?)),
            "streamingservers" => Ok((true,ApiStreamingServer::get_response(connection_readonly.get_streaming_servers(&all_params.param_order, all_params.param_reverse, all_params.param_offset, all_params.param_limit, all_params.param_hidebroken)?,format)?)),
            _ => Ok((true,ApiResponse::NotFound)),
        }
    } else if items.len() == 4 {
        let format:&str = &items[1];
        let command:&str = &items[2];
        let parameter:&str = &items[3];

        // None => connection_new.get_1_n("Country", filter, param_order, param_reverse, param_hidebroken)?, format, "country")?,
        match command {
            "languages" => Ok((true,ApiLanguage::get_response(connection_readonly.get_extra("LanguageCache", "LanguageName", Some(String::from(parameter)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
            "countries" => Ok((true,ApiCountry::get_response(connection_readonly.get_countries(Some(String::from(parameter)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
            "countrycodes" => Ok((true,encode_extra(connection_readonly.get_1_n("CountryCode", Some(String::from(parameter)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format, "countrycode")?)),
            "codecs" => Ok((true,encode_extra(connection_readonly.get_1_n("Codec", Some(String::from(parameter)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format, "codec")?)),
            "tags" => Ok((true,encode_extra(connection_readonly.get_extra("TagCache", "TagName", Some(String::from(parameter)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format, "tag")?)),
            "states" => Ok((true,encode_states(connection_readonly.get_states(None, Some(String::from(parameter)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
            "vote" => Ok((false,encode_message(connection_readwrite.vote_for_station(&crate::api::voter::voter_network(remote_ip).to_string(), get_only_first_item(connection_readonly.get_station_by_uuid(parameter)?)), format)?)),
            "url" => Ok((false,encode_station_url(connection_readwrite, get_only_first_item(connection_readonly.get_station_by_uuid(parameter)?), &remote_ip.to_string(), format, config.click_valid_timeout.as_secs(),registry)?)),
            "stations" => {
                match parameter {
                    "topvote" => Ok((true,Station::get_response(connection_readonly.get_stations_topvote(all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "topclick" => Ok((true,Station::get_response(connection_readonly.get_stations_topclick(all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "lastclick" => Ok((true,Station::get_response(connection_readonly.get_stations_lastclick(all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "lastchange" => Ok((true,Station::get_response(connection_readonly.get_stations_lastchange(all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "broken" => Ok((true,Station::get_response(connection_readonly.get_stations_broken(all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "changed" => Ok((true,encode_changes(connection_readonly.get_changes(None, all_params.param_last_changeuuid, all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "byurl" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column_multiple("Url", all_params.param_url,true,&all_params.param_order,all_params.param_reverse,
                        all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "byserveruuid" => Ok((true,Station::get_response(connection_readonly.get_stations_by_server_uuids(all_params.param_uuids, &all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    //"byserverurl" => Ok((true,Station::get_response(connection_new.get_stations_by_uuid(all_params.param_uuids)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "byuuid" => Ok((true,Station::get_response(connection_readonly.get_stations_by_uuid(all_params.param_uuids)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    "search" => Ok((true,Station::get_response(connection_readonly.get_stations_advanced(all_params.param_name, all_params.param_name_exact, all_params.param_country,
                        all_params.param_country_exact, all_params.param_countrycode, all_params.param_state, all_params.param_state_exact, all_params.param_language, all_params.param_language_exact, all_params.param_tag,
                        all_params.param_tag_exact, all_params.param_tag_list, all_params.param_codec, all_params.param_bitrate_min, all_params.param_bitrate_max, all_params.param_has_geo_info, all_params.param_has_extended_info, all_params.param_is_https,
                        all_params.param_geo_lat, all_params.param_geo_long, all_params.param_geo_distance,
                        &all_params.param_order,all_params.param_reverse,
                        all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                    _ => Ok((true,ApiResponse::NotFound)),
                }
            },
            "streamingservers" => {
                match parameter {
                    "byserveruuid" => Ok((true,ApiStreamingServer::get_response(connection_readonly.get_streaming_servers_by_uuids(all_params.param_uuids, &all_params.param_order, all_params.param_reverse, all_params.param_offset, all_params.param_limit)?,format)?)),
                    "bystationuuid" => Ok((true,ApiStreamingServer::get_response(connection_readonly.get_streaming_servers_by_station_uuids(all_params.param_uuids, &all_params.param_order, all_params.param_reverse, all_params.param_offset, all_params.param_limit)?,format)?)),
                    _ => Ok((true,ApiResponse::NotFound)),
                }
            },
            "checks" => Ok((true,StationCheck::get_response(connection_readonly.get_checks(Some(parameter.to_string()), all_params.param_last_checkuuid, all_params.param_seconds, true, all_params.param_limit)?.drain(..).map(|x|x.into()).collect(), format)?)),
            "clicks" => Ok((true,StationClick::get_response(connection_readonly.get_clicks(Some(parameter.to_string()), all_params.param_last_clickuuid, all_params.param_seconds, all_params.param_limit)?.drain(..).map(|x|x.into()).collect(), format)?)),
            _ => Ok((true,ApiResponse::NotFound)),
        }
    } else if items.len() == 5 {
        let format:&str = &items[1];
        let command:&str = &items[2];
        let parameter:&str = &items[3];
        let search:&str = &items[4];
        if format == "v2" {
            // deprecated
            let format = command;
            let command = parameter;
            match command {
                "url" => Ok((false,encode_station_url(connection_readwrite, get_only_first_item(connection_readonly.get_station_by_uuid(search)?), &remote_ip.to_string(), format, config.click_valid_timeout.as_secs(), registry)?)),
                _ => Ok((false,ApiResponse::NotFound)),
            }
        }else{
            match command {
                "states" => Ok((true,encode_states(connection_readonly.get_states(Some(String::from(parameter)), Some(String::from(search)), all_params.param_order, all_params.param_reverse, all_params.param_hidebroken, all_params.param_offset, all_params.param_limit)?, format)?)),
                
                "stations" => {
                    match parameter {
                        "topvote" => Ok((true,Station::get_response(connection_readonly.get_stations_topvote(all_params.param_hidebroken, all_params.param_offset, search.parse().unwrap_or(0))?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "topclick" => Ok((true,Station::get_response(connection_readonly.get_stations_topclick(all_params.param_hidebroken, all_params.param_offset, search.parse().unwrap_or(0))?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "lastclick" => Ok((true,Station::get_response(connection_readonly.get_stations_lastclick(all_params.param_hidebroken, all_params.param_offset, search.parse().unwrap_or(0))?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "lastchange" => Ok((true,Station::get_response(connection_readonly.get_stations_lastchange(all_params.param_hidebroken, all_params.param_offset, search.parse().unwrap_or(0))?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "broken" => Ok((true,Station::get_response(connection_readonly.get_stations_broken(all_params.param_offset, search.parse().unwrap_or(0))?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "byname" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Name", search.to_string(),false,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bynameexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Name", search.to_string(),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bycodec" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Codec", search.to_string(),false,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bycodecexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Codec", search.to_string(),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bycountry" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Country", search.to_string(),false,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bycountryexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Country", search.to_string(),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bycountrycodeexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("CountryCode", search.to_string(),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bystate" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Subcountry", search.to_string(),false,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bystateexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("Subcountry", search.to_string(),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bytag" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column_multiple("Tags", Some(search.to_string()),false,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bytagexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column_multiple("Tags", Some(search.to_string()),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bylanguage" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column_multiple("Language", Some(search.to_string()),false,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "bylanguageexact" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column_multiple("Language", Some(search.to_string()),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "byuuid" => Ok((true,Station::get_response(connection_readonly.get_stations_by_column("StationUuid", search.to_string(),true,&all_params.param_order,all_params.param_reverse,all_params.param_hidebroken,all_params.param_offset,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        "changed" => Ok((true,encode_changes(connection_readonly.get_changes(Some(search.to_string()),all_params.param_last_changeuuid,all_params.param_limit)?.drain(..).map(|x| x.into()).collect(), format)?)),
                        _ => Ok((true,ApiResponse::NotFound)),
                    }
                },
                _ => Ok((true,ApiResponse::NotFound)),
            }
        }
    } else {
        Ok((true,ApiResponse::NotFound))
    }
}
