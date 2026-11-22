//! The old web server (rouille). Everything that needs the crate `rouille`
//! is in this file. It answers with the endpoints of `calls.rs`, like the
//! axum server does (`src/api_axum/`), and is removed when axum has taken
//! over (TODO.md, NOROUILLE).

extern crate rouille;

use self::rouille::Request;
use self::rouille::Response;
use crate::api::all_params::AllParameters;
use crate::api::api_response::ApiResponse;
use crate::api::cache;
use crate::api::cache::GenericCache;
use crate::api::calls::do_api_calls;
use crate::api::parameters::RequestParameters;
use crate::config::Config;
use crate::db::DbConnection;
use crate::db::DbConnectionWrite;
use crate::prometheus_exporter::{RegistryLinks, SERVER_ROUILLE, url_label};

use anyhow::Result;
use std::collections::HashMap;
use std::io::Read;
use std::thread;
use std::time::Duration;
use url::form_urlencoded;

/// Parameters of a request: values of the body count before values of
/// the query string
fn request_parameters(req: &Request) -> RequestParameters {
    let mut values = HashMap::new();
    decode(req, &mut values);
    RequestParameters::from_values(values)
}

fn decode(req: &Request, map: &mut HashMap<String,String>) {
    let content_type_raw: &str = req.header("Content-Type").unwrap_or("nothing");
    let content_type_arr: Vec<&str> = content_type_raw.split(";").collect();
    if content_type_arr.len() == 0{
        return;
    }
    let content_type = content_type_arr[0].trim();

    if req.method() == "POST" {
        match content_type {
            "multipart/form-data" =>{
                decode_form_data(req, map);
            },
            "application/x-www-form-urlencoded" => {
                decode_url_encoded(req, map);
            },
            "application/json" => {
                decode_json(req, map);
            },
            "nothing" => {
                // ignore body
            },
            _ =>{
                error!("unknown content type: {}", content_type);
            }
        }
    }

    decode_url_query(req, map);
}

fn decode_url_query(req: &Request, map: &mut HashMap<String, String>) {
    let iter = form_urlencoded::parse(req.raw_query_string().as_bytes());
    for (key,val) in iter {
        trace!("application/x-www-form-urlencoded '{}' => '{}'", key, val);
        let key = String::from(key);
        if !map.contains_key(&key){
            map.insert(key, String::from(val));
        }
    }
}

fn decode_url_encoded(req: &Request, map: &mut HashMap<String, String>) {
    let mut data = req.data().unwrap();
    let mut buf = Vec::new();
    match data.read_to_end(&mut buf) {
        Ok(_) => {
            let iter = form_urlencoded::parse(&buf);
            for (key,val) in iter {
                trace!("application/x-www-form-urlencoded '{}' => '{}'", key, val);
                let key = String::from(key);
                if !map.contains_key(&key){
                    map.insert(key, String::from(val));
                }
            }
        }
        Err(_)=>{
            error!("err");
        }
    }
}

fn decode_form_data(req: &Request, map: &mut HashMap<String, String>) {
    let multipart = rouille::input::multipart::get_multipart_input(&req);
    match multipart {
        Ok(mut content)=>{
            loop{
                let field = content.next();
                if let Some(mut field) = field {
                    if field.is_text(){
                        let mut buf = String::new();
                        let res = field.data.read_to_string(&mut buf);
                        if let Ok(_) = res {
                            trace!("multipart/form-data '{}' => '{}'", field.headers.name, buf);
                            let key = String::from(&(*field.headers.name));
                            let val = buf;
                            if !map.contains_key(&key){
                                map.insert(key, String::from(val));
                            }
                        }
                    }
                } else {
                    break;
                }
            }
        }
        Err(_) => {
            error!("err");
        }
    };
}

fn decode_json(req: &Request, map: &mut HashMap<String, String>) {
    let data = req.data();
    if let Some(mut data) = data {
        let mut buf = Vec::new();
        match data.read_to_end(&mut buf) {
            Ok(_) => {
                let v: Result<HashMap<String, serde_json::Value>, serde_json::error::Error> = serde_json::from_slice(&buf);
                match v {
                    Err(_) =>{
                        error!("unable to decode json");
                    },
                    Ok(v) => {
                        for (key, value) in v {
                            trace!("application/json {} => {}", key, value);
                            if !map.contains_key(&key){
                                if let Some(value) = value.as_u64() {
                                    map.insert(key, String::from(value.to_string()));
                                }
                                else if let Some(value) = value.as_i64() {
                                    map.insert(key, String::from(value.to_string()));
                                }
                                else if let Some(value) = value.as_f64() {
                                    map.insert(key, String::from(value.to_string()));
                                }
                                else if let Some(value) = value.as_str() {
                                    map.insert(key, String::from(value));
                                }
                                else if let Some(value) = value.as_bool() {
                                    map.insert(key, String::from(value.to_string()));
                                }
                                else if let Some(value) = value.as_array() {
                                    let list: Vec<String> = value.into_iter().map(|item| {
                                        if item.is_string(){
                                            item.as_str().unwrap().trim().to_string()
                                        }else{
                                            String::from("")
                                        }
                                    }).filter(|item| {
                                        item != ""
                                    }).collect();
                                    let value = list.join(",");
                                    map.insert(key, value);
                                }
                                else{
                                    error!("unsupported value type in json");
                                }
                            }
                        }
                    }
                }
            }
            Err(_) => {
                error!("error");
            }
        }
    }
}

fn add_cors(result : rouille::Response) -> rouille::Response {
    result.with_unique_header("Access-Control-Allow-Origin", "*")
        .with_unique_header("Access-Control-Allow-Headers", "origin, x-requested-with, content-type, User-Agent")
        .with_unique_header("Access-Control-Allow-Methods", "GET,POST")
}

/*
pub fn start_unavailable<F, T>(config: Config, func: F) -> JoinHandle<T> where
    F: FnOnce(std::sync::mpsc::Sender<()>) -> T,
    F: Send + 'static,
    T: Send + 'static,
{
    let server = Server::new(format!("{}:{}", &config.listen_host, &config.listen_port), |_| {
        debug!("received request while loading");
        // send "http service unavailable 503"
        Response::text("loading").with_status_code(503)
    }).unwrap();
    info!("Listen on {:?} (warming up)", server.server_addr());
    let (handle, sender) = server.stoppable();

    let thread_handle = thread::spawn(|| func(sender));
    handle.join().unwrap();

    thread_handle
}
*/

pub fn start<DBWrite: 'static, DBRead: 'static>(
    connection_readwrite: DBWrite,
    connection_readonly: DBRead,
    config: Config,
    registry: RegistryLinks,
    cache: GenericCache,
) where
    DBWrite: std::marker::Send + std::marker::Sync + Clone + DbConnection + DbConnectionWrite,
    DBRead: std::marker::Send + std::marker::Sync + Clone + DbConnection,
{
    let listen_str = format!("{}:{}", config.listen_host, config.listen_port);
    info!("Listen on {} with {} threads", listen_str, config.threads);

    if cache.needs_cleanup() {
        let mut cache_cleanup = cache.clone();
        thread::spawn(move || {
            loop{
                trace!("Cache cleanup run..");
                cache_cleanup.cleanup();
                thread::sleep(Duration::from_secs(60));
            }
        });
    }

    rouille::start_server_with_pool(listen_str, Some(config.threads), move |request| {
        handle_connection(&connection_readwrite, &connection_readonly, request, config.clone(), registry.clone(), cache.clone())
    });
}

use std::fs::OpenOptions;
use std::io::prelude::*;

fn log_to_file(file_name: &str, line: &str) {
    let file = OpenOptions::new()
        .write(true)
        .append(true)
        .create(true)
        .open(file_name);

    match file {
        Ok(mut file) =>{
            if let Err(e) = writeln!(file, "{}", line) {
                error!("Couldn't write to file: {}", e);
            }
        },
        Err(err) => {
            error!("Could not open log file {}", err);
        }
    }
}

fn handle_connection<DBRead,DBWrite>(
    connection_readwrite: &DBWrite,
    connection_readonly: &DBRead,
    request: &rouille::Request,
    config: Config,
    registry: RegistryLinks,
    cache: cache::GenericCache,
) -> rouille::Response where
    DBWrite: DbConnection + DbConnectionWrite,
    DBRead: DbConnection,
{
    let remote_ip: String = request.header("X-Forwarded-For").unwrap_or(&request.remote_addr().ip().to_string()).to_string();
    let referer: String = request.header("Referer").unwrap_or(&"-".to_string()).to_string();
    let user_agent: String = request.header("User-agent").unwrap_or(&"-".to_string()).to_string();
    let content_type: String = request.header("Content-Type")
        .map(|v| v.split(';').next().unwrap_or(v).trim().to_string())
        .unwrap_or_else(|| "none".to_string());

    let log_dir = config.log_dir.clone();
    let now = chrono::Utc::now().format("%d/%m/%Y:%H:%M:%S%.6f");
    let registry2 = registry.clone();
    let content_type2 = content_type.clone();
    let log_ok = |req: &Request, resp: &Response, elap: std::time::Duration| {
        registry2.api_calls.with_label_values(&[SERVER_ROUILLE, req.method(), &url_label(req.raw_url()), &resp.status_code.to_string()]).inc();
        registry2.content_type_requests.with_label_values(&[req.method(), &content_type2]).inc();

        let line = format!(r#"{} {},{:09} - [{}] "{} {}" {} {} "{}" "{}""#, remote_ip, elap.as_secs(), elap.subsec_nanos(), now, req.method(), req.raw_url(), resp.status_code, 0, referer, user_agent);
        if log_dir.trim().is_empty() {
            eprintln!("{}", line);
        } else {
            debug!("{}", line);
            let log_file = format!("{}/access.log",log_dir);
            log_to_file(&log_file, &line);
        }
    };
    let log_err = |req: &Request, elap: std::time::Duration| {
        registry2.api_calls.with_label_values(&[SERVER_ROUILLE, req.method(), &url_label(req.raw_url()), "500"]).inc();
        registry2.content_type_requests.with_label_values(&[req.method(), &content_type]).inc();

        let line = format!(r#"{} {},{:09} - [{}] "{} {}" {}"#, remote_ip, elap.as_secs(), elap.subsec_nanos(), now, req.method(), req.raw_url(), 500);
        if log_dir.trim().is_empty() {
            println!("{}", line);
        } else {
            error!("{}", line);
            let log_file = format!("{}/access.log", log_dir);
            log_to_file(&log_file, &line);
        }
    };
    rouille::log_custom(request, log_ok, log_err, || {
        let timer = registry.timer.with_label_values(&[SERVER_ROUILLE, request.method()]).start_timer();
        let result = handle_cached_connection(connection_readwrite, connection_readonly, request, config, registry, cache);
        let r = match result {
            Ok(response) => add_cors(response),
            Err(err) => {
                let err_str = err.to_string();
                error!("{}", err_str);
                add_cors(rouille::Response::text(err_str).with_status_code(500))
            } 
        };
        timer.observe_duration();
        r
    })
}

fn handle_cached_connection<DBRead,DBWrite>(
    connection_readwrite: &DBWrite,
    connection_readonly: &DBRead,
    request: &rouille::Request,
    config: Config,
    registry: RegistryLinks,
    cache: cache::GenericCache,
) -> Result<rouille::Response> where
    DBRead: DbConnection,
    DBWrite: DbConnection + DbConnectionWrite
{
    if request.method() == "OPTIONS" {
        return Ok(rouille::Response::empty_204());
    }
    if request.method() != "POST" && request.method() != "GET" {
        return Ok(rouille::Response::empty_404());
    }

    let header_host = request.header("X-Forwarded-Host").or(request.header("Host"));
    let base_url = match header_host {
        Some(header_host) => format!("http://{host}", host = header_host),
        None => config.server_url.clone(),
    };
    trace!("header_host: {:?}", header_host);
    trace!("base_url: {:?}", base_url);
    let content_type_raw: &str = request.header("Content-Type").unwrap_or("nothing");
    let content_type_arr: Vec<&str> = content_type_raw.split(";").collect();
    if content_type_arr.len() == 0{
        return Ok(rouille::Response::empty_400());
    }
    let content_type = content_type_arr[0].trim();

    let remote_ip: String = request.header("X-Forwarded-For").unwrap_or(&request.remote_addr().ip().to_string()).to_string();
    if config.api_ip_blacklist.contains(&remote_ip) {
        trace!("Rejected blacklisted IP request from: {}", remote_ip);
        return Ok(rouille::Response::text(&config.api_ip_blacklist_message).with_status_code(403));
    }
    
    let ppp = request_parameters(request);

    let allparams = AllParameters::from_request_parameters(request.raw_url().to_string(), &ppp, &config)?;

    let key = allparams.to_string()?;
    let cached_item = cache.get(&key);
    let mut is_text = false;
    let result: rouille::Response = match cached_item {
        Some(cached_item) => {
            registry.cache_hits.inc();
            is_text = true;
            rouille::Response::text(cached_item)
        },
        None => {
            registry.cache_misses.inc();
            let (do_cache, response) = do_api_calls(allparams, connection_readwrite, connection_readonly, config, registry, base_url, content_type, remote_ip)?;

            match response {
                ApiResponse::Text(text) => {
                    is_text = true;
                    if do_cache {
                        cache.set(&key, &text);
                        rouille::Response::text(text)
                    }else{
                        rouille::Response::text(text).with_no_cache()
                    }
                },
                ApiResponse::File(content_type, file) => {
                    rouille::Response::from_file(content_type, file)
                },
                ApiResponse::NotFound => {
                    rouille::Response::empty_404()
                },
                ApiResponse::UnknownContentType => {
                    rouille::Response::empty_406()
                },
                ApiResponse::ServerError(msg) => {
                    rouille::Response::text(msg).with_status_code(500)
                },
                ApiResponse::Locked(msg) => {
                    rouille::Response::text(msg).with_status_code(423)
                },
                /*
                ApiResponse::ParameterError(msg) => {
                    rouille::Response::text(msg).with_status_code(400)
                },
                */
            }
        }
    };

    if is_text {
        let url_path = request.url();
        let url_parts: Vec<&str> = url_path.split('/').collect();
        let response = if url_parts.len() > 1 {
            let output_content_type_short = url_parts[1];
            trace!("Parsed output content type: '{}'",output_content_type_short);
            match output_content_type_short {
                "html" => result.with_unique_header("Content-Type", "text/html"),
                "" => result.with_unique_header("Content-Type", "text/html"),
                "soundtouch" => result.with_unique_header("Content-Type", "application/json"),
                "json" => result.with_unique_header("Content-Type", "application/json"),
                "xml" => result.with_unique_header("Content-Type", "text/xml"),
                "m3u" => result.with_unique_header("Content-Type", "audio/mpegurl").with_unique_header("Content-Disposition", r#"inline; filename="playlist.m3u""#),
                "pls" => result.with_unique_header("Content-Type", "audio/x-scpls").with_unique_header("Content-Disposition", r#"inline; filename="playlist.pls""#),
                "xspf" => result.with_unique_header("Content-Type", "application/xspf+xml").with_unique_header("Content-Disposition", r#"inline; filename="playlist.xspf""#),
                "ttl" => result.with_unique_header("Content-Type", "text/turtle"),
                _ => result,
            }
        }else{
            result
        };

        Ok(response)
    }else{
        Ok(result)
    }
}
