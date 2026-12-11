mod config;
mod config_error;
pub(crate) mod data_mapping_item;

pub use config::CacheType;
pub use config::Config;
pub use config::ConfigSubCommand;
pub use config_error::ConfigError;
use clap::Parser;
use humantime;
use humantime::DurationError;
use once_cell::sync::OnceCell;
use uuid::Uuid;
use std::fs;
use std::time::Duration;
use std::{collections::HashMap, sync::Mutex};

use crate::db::models::DbStationItemEditor;

static INSTANCE_CONFIG: OnceCell<Mutex<Config>> = OnceCell::new();
static INSTANCE_LANGUAGE_TO_CODE: OnceCell<Mutex<HashMap<String, String>>> = OnceCell::new();
static INSTANCE_ISO_3166_2: OnceCell<Mutex<HashMap<String, String>>> = OnceCell::new();
static INSTANCE_ISO_3166_2_PARENT: OnceCell<Mutex<HashMap<String, String>>> = OnceCell::new();
static INSTANCE_STREAM_DELETE: OnceCell<Mutex<Vec<Uuid>>> = OnceCell::new();
static INSTANCE_STREAM_UPDATE: OnceCell<Mutex<Vec<DbStationItemEditor>>> = OnceCell::new();
static INSTANCE_LANGUAGE_REPLACE: OnceCell<Mutex<HashMap<String, String>>> = OnceCell::new();
static INSTANCE_TAG_REPLACE: OnceCell<Mutex<HashMap<String, String>>> = OnceCell::new();
static INSTANCE_STATE_REPLACE: OnceCell<Mutex<HashMap<String, String>>> = OnceCell::new();

pub fn load_main_config() -> anyhow::Result<()> {
    debug!("load_main_config()");
    
    // Parse command line arguments using clap's derive feature
    let cli_args = config::CliArgs::parse();
    
    // First build config from CLI arguments and environment variables
    let mut config = build_config_from_options(&cli_args.config_options)?;
    
    // Map CLI subcommands to ConfigSubCommand
    if let Some(command) = &cli_args.command {
        match command {
            config::Commands::Cli { subcommand } => {
                match subcommand {
                    config::CliSubcommands::ResetHistory => {
                        config.sub_command = ConfigSubCommand::ResetHistory;
                    },
                    config::CliSubcommands::CleanHistory => {
                        config.sub_command = ConfigSubCommand::CleanHistory;
                    },
                    config::CliSubcommands::Migrate => {
                        config.sub_command = ConfigSubCommand::Migrate;
                    },
                    config::CliSubcommands::API => {
                        config.sub_command = ConfigSubCommand::API;
                    },
                    config::CliSubcommands::CleanUpWorker => {
                        config.sub_command = ConfigSubCommand::CleanUpWorker;
                    },
                    config::CliSubcommands::Backup { dir } => {
                        let backup_dir = dir.clone().unwrap_or_else(|| {
                            match std::env::current_dir() {
                                Ok(path) => path.to_string_lossy().to_string(),
                                Err(_) => ".".to_string() // Fallback to current directory if current_dir fails
                            }
                        });
                        config.sub_command = ConfigSubCommand::ManualBackup(backup_dir);
                    },
                }
            }
        }
    }
    
    // Then load from config file if specified, AFTER clap has been processed
    if !cli_args.config_file.is_empty() {
        debug!("Loading config from file: {}", cli_args.config_file);
        match load_config_from_file(&cli_args.config_file, &mut config) {
            Ok(_) => {
                trace!("Config loaded from file");
            },
            Err(err) =>  {
                eprintln!("Unable to load config file '{}': {}", cli_args.config_file, err);
                std::process::exit(1);
            }
        }
    }
    
    trace!("Final config: {:#?}", config);
    let m = INSTANCE_CONFIG.get_or_init(|| Mutex::new(config.clone()));
    *(m.lock().expect("Unable to lock mutex (INSTANCE_CONFIG)")) = config;
    
    Ok(())
}

pub fn load_all_extra_configs(config: &Config) -> anyhow::Result<()> {
    match data_mapping_item::read_map_csv_file(&config.language_replace_filepath) {
        Ok(data) => {
            let m = INSTANCE_LANGUAGE_REPLACE.get_or_init(|| Mutex::new(data.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_LANGUAGE_REPLACE)")) = data;
        }
        Err(err) => warn!(
            "Unable to load file '{}': {}",
            &config.language_replace_filepath, err
        ),
    }
    match data_mapping_item::read_map_csv_file(&config.tag_replace_filepath) {
        Ok(data) => {
            let m = INSTANCE_TAG_REPLACE.get_or_init(|| Mutex::new(data.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_TAG_REPLACE)")) = data;
        }
        Err(err) => warn!("Unable to load file '{}': {}", &config.tag_replace_filepath, err),
    }
    match data_mapping_item::read_map_csv_file(&config.state_replace_filepath) {
        Ok(data) => {
            // states are free text, they are compared without case and surrounding spaces
            let data: HashMap<String, String> = data
                .into_iter()
                .map(|(key, value)| (key.trim().to_lowercase(), value.trim().to_string()))
                .collect();
            let m = INSTANCE_STATE_REPLACE.get_or_init(|| Mutex::new(data.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_STATE_REPLACE)")) = data;
        }
        Err(err) => warn!("Unable to load file '{}': {}", &config.state_replace_filepath, err),
    }
    match data_mapping_item::read_map_csv_file(&config.language_to_code_filepath) {
        Ok(data) => {
            let data_lower: HashMap<String, String> = data
                .into_iter()
                .map(|(key,value)| (key.to_lowercase(), value.to_lowercase()))
                .collect();
            let m = INSTANCE_LANGUAGE_TO_CODE.get_or_init(|| Mutex::new(data_lower.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_LANGUAGE_TO_CODE)")) = data_lower;
        }
        Err(err) => warn!(
            "Unable to load file '{}': {}",
            &config.language_to_code_filepath, err
        ),
    }
    match data_mapping_item::read_map_csv_file_with_parent(&config.iso_3166_2_filepath) {
        Ok((data, parents)) => {
            let m = INSTANCE_ISO_3166_2.get_or_init(|| Mutex::new(data.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_ISO_3166_2)")) = data;
            let m = INSTANCE_ISO_3166_2_PARENT.get_or_init(|| Mutex::new(parents.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_ISO_3166_2_PARENT)")) = parents;
        }
        Err(err) => warn!(
            "Unable to load file '{}': {}",
            &config.iso_3166_2_filepath, err
        ),
    }
    match data_mapping_item::read_list_csv_file(&config.streams_to_delete_filepath) {
        Ok(data) => {
            let m = INSTANCE_STREAM_DELETE.get_or_init(|| Mutex::new(data.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_STREAM_DELETE)")) = data;
        }
        Err(err) => warn!(
            "Unable to load file '{}': {}",
            &config.streams_to_delete_filepath, err
        ),
    }
    match data_mapping_item::read_list_station_json_file(&config.streams_to_update_filepath) {
        Ok(data) => {
            let m = INSTANCE_STREAM_UPDATE.get_or_init(|| Mutex::new(data.clone()));
            *(m.lock().expect("Unable to lock mutex (INSTANCE_STREAM_UPDATE)")) = data;
        }
        Err(err) => warn!(
            "Unable to load file '{}': {}",
            &config.streams_to_update_filepath, err
        ),
    }
    // lists may have changed, report problems with them again
    crate::rules::reset_warnings();
    Ok(())
}

pub fn get_config() -> Option<&'static Mutex<Config>> {
    INSTANCE_CONFIG.get()
}

pub fn get_cache_language_to_code() -> Option<&'static Mutex<HashMap<String, String>>> {
    INSTANCE_LANGUAGE_TO_CODE.get()
}

pub fn get_cache_language_replace() -> Option<&'static Mutex<HashMap<String, String>>> {
    INSTANCE_LANGUAGE_REPLACE.get()
}

pub fn get_cache_tags_replace() -> Option<&'static Mutex<HashMap<String, String>>> {
    INSTANCE_TAG_REPLACE.get()
}

pub fn get_cache_iso_3166_2_parent() -> Option<&'static Mutex<HashMap<String, String>>> {
    INSTANCE_ISO_3166_2_PARENT.get()
}

pub fn get_cache_state_replace() -> Option<&'static Mutex<HashMap<String, String>>> {
    INSTANCE_STATE_REPLACE.get()
}

pub fn get_cache_iso_3166_2() -> Option<&'static Mutex<HashMap<String, String>>> {
    INSTANCE_ISO_3166_2.get()
}

pub fn get_station_list_to_update() -> Option<&'static Mutex<Vec<DbStationItemEditor>>> {
    INSTANCE_STREAM_UPDATE.get()
}

pub fn get_station_list_to_delete() -> Option<&'static Mutex<Vec<Uuid>>> {
    INSTANCE_STREAM_DELETE.get()
}

pub fn convert_language_to_code<P: AsRef<str>>(language: P) -> Option<String> {
    // get global var
    match INSTANCE_LANGUAGE_TO_CODE.get() {
        Some(map) => {
            // get lock for mutex
            let map = map.lock();
            match map {
                Ok(map) => {
                    // search in hashmap
                    map.get(language.as_ref()).map(|item| item.to_string())
                }
                Err(_) => None,
            }
        }
        None => None,
    }
}

fn build_config_from_options(options: &config::ConfigOptions) -> Result<Config, DurationError> {
    let hostname_str: String = hostname::get()
        .map(|os_string| os_string.to_string_lossy().into_owned())
        .unwrap_or("".to_string());
    
    // Create config directly from options without unwrapping
    let config = Config {
        allow_database_downgrade: options.allow_database_downgrade,
        broken_stations_never_working_timeout: parse_duration(&options.broken_stations_never_working_timeout)?,
        broken_stations_timeout: parse_duration(&options.broken_stations_timeout)?,
        check_stations: options.stations,
        checks_timeout: parse_duration(&options.checks_timeout)?,
        click_valid_timeout: parse_duration(&options.click_valid_timeout)?,
        clicks_timeout: parse_duration(&options.clicks_timeout)?,
        max_station_history: options.max_station_history,
        unused_streaming_server_timeout: parse_duration(&options.unused_streaming_server_timeout)?,
        backup_dir: options.backup_dir.clone(),
        backup_max_age: parse_duration(&options.backup_max_age)?,
        backup_keep_count: options.backup_keep_count,
        concurrency: options.concurrency,
        connection_string: options.database.clone(),
        connection_readonly_string: options.database_readonly.clone(),
        delete: options.delete,
        enable_check: options.enable_check,
        no_migrations: options.no_migrations,
        ignore_migration_errors: options.ignore_migration_errors,
        listen_host: options.listen_host.clone(),
        listen_port: options.listen_port,
        log_dir: options.log_dir.clone(),
        log_level: options.log_level as usize,
        log_json: options.log_json,
        max_depth: options.max_depth,
        check_step_log_max_size: options.check_step_log_max_size,
        mirror_pull_interval: parse_duration(&options.mirror_pull_interval)?,
        pause: parse_duration(&options.pause)?,
        prometheus_exporter_prefix: options.prometheus_exporter_prefix.clone(),
        prometheus_exporter: options.prometheus_exporter,
        retries: options.retries,
        server_url: options.server_url.clone(),
        servers_pull: options.mirror.clone().unwrap_or_default(),
        source: options.source.clone().unwrap_or(hostname_str),
        server_location: options.server_location.clone(),
        server_country_code: options.server_country_code.clone(),
        static_files_dir: options.static_files_dir.clone(),
        tcp_timeout: parse_duration(&options.tcp_timeout)?,
        threads: options.threads,
        update_caches_interval: parse_duration(&options.update_caches_interval)?,
        useragent: options.useragent.clone(),
        cache_type: options.cache_type,
        cache_url: options.cache_url.clone(),
        cache_ttl: parse_duration(&options.cache_ttl)?,
        chunk_size_changes: options.chunk_size_changes,
        chunk_size_checks: options.chunk_size_checks,
        chunk_size_clicks: options.chunk_size_clicks,
        chunk_size_duplicates: options.chunk_size_duplicates,
        max_duplicates: options.max_duplicates,
        check_servers: options.server_info_check,
        check_servers_chunksize: options.server_info_check_chunksize,
        language_replace_filepath: options.replace_language_file.clone(),
        language_to_code_filepath: options.language_to_code_file.clone(),
        iso_3166_2_filepath: options.iso_3166_2_list.clone(),
        streams_to_update_filepath: options.stream_update_list.clone(),
        streams_to_delete_filepath: options.stream_deletion_list.clone(),
        tag_replace_filepath: options.replace_tag_file.clone(),
        state_replace_filepath: options.replace_state_file.clone(),
        enable_extract_favicon: options.enable_extract_favicon,
        recheck_existing_favicon: options.recheck_existing_favicon,
        favicon_size_min: options.favicon_size_min,
        favicon_size_max: options.favicon_size_max,
        favicon_size_optimum: options.favicon_size_optimum,
        refresh_config_interval: parse_duration(&options.refresh_config_interval)?,
        cleanup_interval: parse_duration(&options.cleanup_interval)?,
        api_default_limit: options.api_default_limit,
        api_max_limit: options.api_max_limit,
        enable_click_sync: options.enable_click_sync,
        enable_check_sync: options.enable_check_sync,
        recheck_stations: options.recheck_stations,
        recheck_interval: parse_duration(&options.recheck_interval)?,
        sub_command: ConfigSubCommand::None,
        api_ip_blacklist: options.api_ip_blacklist
            .clone()
            .unwrap_or_default()
            .iter()
            .flat_map(|s|{
                    s
                    .trim()
                    .split(",")
                    .map(|a| a.to_string())
                    .collect::<Vec<String>>()
                }
            ).collect(),
        api_ip_blacklist_message: options.api_ip_blacklist_message.clone(),
        max_cache_item_len: options.max_cache_item_len,
        max_url_len: options.max_url_len,
        cache_max_size: options.cache_max_size,
        api_max_parallel_streams: options.api_max_parallel_streams,
        trusted_proxies: options.trusted_proxies,
        vote_window: parse_duration(&options.vote_window)?,
        vote_fetch_interval: parse_duration(&options.vote_fetch_interval)?,
        vote_peer_timeout: parse_duration(&options.vote_peer_timeout)?,
        list_files_dir: options.list_files_dir.clone(),
        list_files_interval: parse_duration(&options.list_files_interval)?,
        list_files_formats: options.list_files_formats.clone(),
        metrics_client_min_requests: options.metrics_client_min_requests,
        metrics_clients_max: options.metrics_clients_max,
        metrics_client_versions: options.metrics_client_versions,
        metrics_client_candidates_max: options.metrics_client_candidates_max,
        metrics_client_candidates_interval: parse_duration(&options.metrics_client_candidates_interval)?,
    };
    
    Ok(config)
}

fn parse_duration(duration_str: &str) -> Result<Duration, DurationError> {
    Ok(duration_str.parse::<humantime::Duration>()?.into())
}

fn load_config_from_file(config_file_path: &str, config: &mut Config) -> anyhow::Result<()> {
    let contents = fs::read_to_string(config_file_path)?;
    let toml_config = toml::from_str::<toml::Value>(&contents)?;
    
    // Only update values that weren't specified in CLI or environment
    
    // Strings
    update_config_string(&toml_config, "static-files-dir", &mut config.static_files_dir)?;
    update_config_string(&toml_config, "log-dir", &mut config.log_dir)?;
    update_config_string(&toml_config, "listen-host", &mut config.listen_host)?;
    update_config_string(&toml_config, "server-url", &mut config.server_url)?;
    update_config_string(&toml_config, "source", &mut config.source)?;
    update_config_string(&toml_config, "server-location", &mut config.server_location)?;
    update_config_string(&toml_config, "server-country-code", &mut config.server_country_code)?;
    update_config_string(&toml_config, "useragent", &mut config.useragent)?;
    update_config_string(&toml_config, "cache-url", &mut config.cache_url)?;
    update_config_string(&toml_config, "database", &mut config.connection_string)?;
    update_config_option_string(&toml_config, "database-readonly", &mut config.connection_readonly_string)?;
    update_config_string(&toml_config, "prometheus-exporter-prefix", &mut config.prometheus_exporter_prefix)?;
    update_config_string(&toml_config, "replace-language-file", &mut config.language_replace_filepath)?;
    update_config_string(&toml_config, "replace-tag-file", &mut config.tag_replace_filepath)?;
    update_config_string(&toml_config, "replace-state-file", &mut config.state_replace_filepath)?;
    update_config_string(&toml_config, "language-to-code-file", &mut config.language_to_code_filepath)?;
    update_config_string(&toml_config, "iso-3166-2-list", &mut config.iso_3166_2_filepath)?;
    update_config_string(&toml_config, "stream-update-list", &mut config.streams_to_update_filepath)?;
    update_config_string(&toml_config, "stream-deletion-list", &mut config.streams_to_delete_filepath)?;
    update_config_string(&toml_config, "backup-dir", &mut config.backup_dir)?;
    update_config_string(&toml_config, "ip-blacklist-message", &mut config.api_ip_blacklist_message)?;
    
    // Numbers with specialized update functions for each field type
    update_config_number_i32(&toml_config, "listen-port", &mut config.listen_port)?;
    update_config_number_usize(&toml_config, "threads", &mut config.threads)?;
    update_config_number_usize(&toml_config, "log-level", &mut config.log_level)?;
    update_config_number_usize(&toml_config, "concurrency", &mut config.concurrency)?;
    update_config_number_u32(&toml_config, "stations", &mut config.check_stations)?;
    update_config_number_u8(&toml_config, "max-depth", &mut config.max_depth)?;
    update_config_number_usize(&toml_config, "check-step-log-max-size", &mut config.check_step_log_max_size)?;
    update_config_number_u8(&toml_config, "retries", &mut config.retries)?;
    update_config_number_u64(&toml_config, "chunk-size-changes", &mut config.chunk_size_changes)?;
    update_config_number_u64(&toml_config, "chunk-size-checks", &mut config.chunk_size_checks)?;
    update_config_number_u64(&toml_config, "chunk-size-clicks", &mut config.chunk_size_clicks)?;
    update_config_number_u64(&toml_config, "chunk-size-duplicates", &mut config.chunk_size_duplicates)?;
    update_config_number_u64(&toml_config, "max-station-history", &mut config.max_station_history)?;
    update_config_number_u64(&toml_config, "api-default-limit", &mut config.api_default_limit)?;
    update_config_number_u64(&toml_config, "api-max-limit", &mut config.api_max_limit)?;
    update_config_number_usize(&toml_config, "max-duplicates", &mut config.max_duplicates)?;
    update_config_number_usize(&toml_config, "favicon-size-min", &mut config.favicon_size_min)?;
    update_config_number_usize(&toml_config, "favicon-size-max", &mut config.favicon_size_max)?;
    update_config_number_usize(&toml_config, "favicon-size-optimum", &mut config.favicon_size_optimum)?;
    update_config_number_u32(&toml_config, "server-info-check-chunksize", &mut config.check_servers_chunksize)?;
    update_config_number_usize(&toml_config, "backup-keep-count", &mut config.backup_keep_count)?;
    update_config_number_usize(&toml_config, "max-cache-item-len", &mut config.max_cache_item_len)?;
    update_config_number_usize(&toml_config, "max-url-len", &mut config.max_url_len)?;
    update_config_number_usize(&toml_config, "cache-max-size", &mut config.cache_max_size)?;
    update_config_number_usize(&toml_config, "api-max-parallel-streams", &mut config.api_max_parallel_streams)?;
    update_config_number_usize(&toml_config, "trusted-proxies", &mut config.trusted_proxies)?;
    update_config_string(&toml_config, "list-files-dir", &mut config.list_files_dir)?;
    update_config_duration(&toml_config, "list-files-interval", &mut config.list_files_interval)?;
    update_config_string(&toml_config, "list-files-formats", &mut config.list_files_formats)?;
    update_config_number_u64(&toml_config, "metrics-client-min-requests", &mut config.metrics_client_min_requests)?;
    update_config_number_usize(&toml_config, "metrics-clients-max", &mut config.metrics_clients_max)?;
    update_config_number_usize(&toml_config, "metrics-client-versions", &mut config.metrics_client_versions)?;
    update_config_number_usize(&toml_config, "metrics-client-candidates-max", &mut config.metrics_client_candidates_max)?;
    update_config_duration(&toml_config, "metrics-client-candidates-interval", &mut config.metrics_client_candidates_interval)?;
    

    // Booleans
    update_config_bool(&toml_config, "prometheus-exporter", &mut config.prometheus_exporter)?;
    update_config_bool(&toml_config, "no-migrations", &mut config.no_migrations)?;
    update_config_bool(&toml_config, "ignore-migration-errors", &mut config.ignore_migration_errors)?;
    update_config_bool(&toml_config, "allow-database-downgrade", &mut config.allow_database_downgrade)?;
    update_config_bool(&toml_config, "log-json", &mut config.log_json)?;
    update_config_bool(&toml_config, "enable-check", &mut config.enable_check)?;
    update_config_bool(&toml_config, "recheck-stations", &mut config.recheck_stations)?;
    update_config_bool(&toml_config, "delete", &mut config.delete)?;
    update_config_bool(&toml_config, "server-info-check", &mut config.check_servers)?;
    update_config_bool(&toml_config, "enable-extract-favicon", &mut config.enable_extract_favicon)?;
    update_config_bool(&toml_config, "recheck-existing-favicon", &mut config.recheck_existing_favicon)?;
    update_config_bool(&toml_config, "enable-click-sync", &mut config.enable_click_sync)?;
    update_config_bool(&toml_config, "enable-check-sync", &mut config.enable_check_sync)?;
    
    // Durations
    update_config_duration(&toml_config, "update-caches-interval", &mut config.update_caches_interval)?;
    update_config_duration(&toml_config, "mirror-pull-interval", &mut config.mirror_pull_interval)?;
    update_config_duration(&toml_config, "refresh-config-interval", &mut config.refresh_config_interval)?;
    update_config_duration(&toml_config, "recheck-interval", &mut config.recheck_interval)?;
    update_config_duration(&toml_config, "cleanup-interval", &mut config.cleanup_interval)?;
    update_config_duration(&toml_config, "pause", &mut config.pause)?;
    update_config_duration(&toml_config, "tcp-timeout", &mut config.tcp_timeout)?;
    update_config_duration(&toml_config, "click-valid-timeout", &mut config.click_valid_timeout)?;
    update_config_duration(&toml_config, "vote-window", &mut config.vote_window)?;
    update_config_duration(&toml_config, "vote-fetch-interval", &mut config.vote_fetch_interval)?;
    update_config_duration(&toml_config, "vote-peer-timeout", &mut config.vote_peer_timeout)?;
    update_config_duration(&toml_config, "broken-stations-never-working-timeout", &mut config.broken_stations_never_working_timeout)?;
    update_config_duration(&toml_config, "broken-stations-timeout", &mut config.broken_stations_timeout)?;
    update_config_duration(&toml_config, "checks-timeout", &mut config.checks_timeout)?;
    update_config_duration(&toml_config, "clicks-timeout", &mut config.clicks_timeout)?;
    update_config_duration(&toml_config, "unused-streaming-server-timeout", &mut config.unused_streaming_server_timeout)?;
    update_config_duration(&toml_config, "cache-ttl", &mut config.cache_ttl)?;
    update_config_duration(&toml_config, "backup-max-age", &mut config.backup_max_age)?;
    
    // Cache type
    if let Some(setting) = toml_config.get("cache-type") {
        if setting.is_str() {
            if let Some(setting_str) = setting.as_str() {
                config.cache_type = match setting_str {
                    "none" => CacheType::None,
                    "builtin" => CacheType::BuiltIn,
                    "redis" => CacheType::Redis,
                    "memcached" => CacheType::Memcached,
                    _ => return Err(ConfigError::TypeError(
                        "cache-type".into(),
                        "possible values are none,builtin,redis,memcached".into(),
                    ))?,
                };
            }
        }
    }
    
    // Add pull servers from both formats - always checking for duplicates
    
    // New array format
    if let Some(mirror_array) = toml_config.get("mirror") {
        if let Some(array) = mirror_array.as_array() {
            for item in array {
                if let Some(server) = item.as_str() {
                    if !config.servers_pull.contains(&server.to_string()) {
                        config.servers_pull.push(server.to_string());
                    }
                }
            }
        }
    }
    if let Some(blacklist_array) = toml_config.get("ip-blacklist") {
        if let Some(array) = blacklist_array.as_array() {
            for item in array {
                if let Some(ip) = item.as_str() {
                    if !config.api_ip_blacklist.contains(&ip.to_string()) {
                        config.api_ip_blacklist.push(ip.to_string());
                    }
                }
            }
        }
    }
    
    // Also check old pullservers table format
    if let Ok(servers) = get_hosts_from_config(&toml_config) {
        for server in servers {
            if !config.servers_pull.contains(&server) {
                config.servers_pull.push(server);
            }
        }
    }
    
    Ok(())
}

fn update_config_string(config: &toml::Value, key: &str, value: &mut String) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_str() {
            if let Some(setting_str) = setting.as_str() {
                *value = setting_str.to_string();
                return Ok(true);
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_option_string(config: &toml::Value, key: &str, value: &mut Option<String>) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_str() {
            if let Some(setting_str) = setting.as_str() {
                *value = Some(setting_str.to_string());
                return Ok(true);
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_number_i32(
    config: &toml::Value, 
    key: &str, 
    value: &mut i32
) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_integer() {
            if let Some(setting_int) = setting.as_integer() {
                match i32::try_from(setting_int) {
                    Ok(converted) => {
                        *value = converted;
                        return Ok(true);
                    },
                    Err(_) => {
                        return Err(ConfigError::TypeError(
                            key.into(),
                            format!("Value {} cannot be converted to i32", setting_int),
                        ))?;
                    }
                }
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_number_u8(
    config: &toml::Value, 
    key: &str, 
    value: &mut u8
) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_integer() {
            if let Some(setting_int) = setting.as_integer() {
                match u8::try_from(setting_int) {
                    Ok(converted) => {
                        *value = converted;
                        return Ok(true);
                    },
                    Err(_) => {
                        return Err(ConfigError::TypeError(
                            key.into(),
                            format!("Value {} cannot be converted to u8", setting_int),
                        ))?;
                    }
                }
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_number_u32(
    config: &toml::Value, 
    key: &str, 
    value: &mut u32
) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_integer() {
            if let Some(setting_int) = setting.as_integer() {
                match u32::try_from(setting_int) {
                    Ok(converted) => {
                        *value = converted;
                        return Ok(true);
                    },
                    Err(_) => {
                        return Err(ConfigError::TypeError(
                            key.into(),
                            format!("Value {} cannot be converted to u32", setting_int),
                        ))?;
                    }
                }
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_number_u64(
    config: &toml::Value, 
    key: &str, 
    value: &mut u64
) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_integer() {
            if let Some(setting_int) = setting.as_integer() {
                match u64::try_from(setting_int) {
                    Ok(converted) => {
                        *value = converted;
                        return Ok(true);
                    },
                    Err(_) => {
                        return Err(ConfigError::TypeError(
                            key.into(),
                            format!("Value {} cannot be converted to u64", setting_int),
                        ))?;
                    }
                }
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_number_usize(
    config: &toml::Value, 
    key: &str, 
    value: &mut usize
) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_integer() {
            if let Some(setting_int) = setting.as_integer() {
                match usize::try_from(setting_int) {
                    Ok(converted) => {
                        *value = converted;
                        return Ok(true);
                    },
                    Err(_) => {
                        return Err(ConfigError::TypeError(
                            key.into(),
                            format!("Value {} cannot be converted to usize", setting_int),
                        ))?;
                    }
                }
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_bool(config: &toml::Value, key: &str, value: &mut bool) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_bool() {
            if let Some(setting_bool) = setting.as_bool() {
                *value = setting_bool;
                return Ok(true);
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn update_config_duration(
    config: &toml::Value, 
    key: &str, 
    value: &mut Duration
) -> anyhow::Result<bool> {
    if let Some(setting) = config.get(key) {
        if setting.is_str() {
            if let Some(setting_str) = setting.as_str() {
                *value = setting_str.parse::<humantime::Duration>()?.into();
                return Ok(true);
            }
        } else {
            return Err(ConfigError::TypeError(
                key.into(),
                setting.to_string(),
            ))?;
        }
    }
    Ok(false)
}

fn get_hosts_from_config(config: &toml::Value) -> anyhow::Result<Vec<String>> {
    let mut list = vec![];
    let setting = config.get("pullservers");
    if let Some(setting) = setting {
        let setting_decoded = setting.as_table().ok_or(Box::new(ConfigError::TypeError(
            "pullservers".into(),
            setting.to_string(),
        )))?;
        for i in setting_decoded {
            let host = i.1.get("host");
            if let Some(host) = host {
                let host_str = host.as_str().ok_or(Box::new(ConfigError::TypeError(
                    "host".into(),
                    host.to_string(),
                )))?;
                list.push(host_str.to_string());
            }
        }
    }
    Ok(list)
}
