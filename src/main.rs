#[macro_use]
extern crate clap;
#[macro_use]
extern crate mysql;
#[macro_use]
extern crate log;
#[macro_use]
extern crate prometheus;

use crate::api::cache::GenericCache;
use crate::api_axum::start_axum_in_thread;
use crate::cli::delete_duplicate_changes;
use crate::cli::resethistory;
use crate::config::Config;
use crate::db::DbConnection;
use crate::db::DbConnectionWrite;
use crate::db::MysqlConnection;
use crate::pull::UuidWithTime;
use core::fmt::Display;
use core::fmt::Formatter;
use reqwest::blocking::Client;
use signal_hook;
use signal_hook::consts::SIGHUP;
use signal_hook::iterator::Signals;
use anyhow::Result;
use std::error::Error;
use std::time::Duration;
use std::time::Instant;
use std::{thread, time};

mod prometheus_exporter;
mod api;
mod api_axum;
mod backup;
mod check;
mod checkserver;
mod cleanup;
mod cli;
mod config;
mod db;
mod logger;
mod pull;
mod refresh;
mod rules;

#[derive(Debug, Clone)]
enum MainError {
    LoggerInitError(String),
}

impl Display for MainError {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        match *self {
            MainError::LoggerInitError(ref msg) => {
                write!(f, "Unable to initialize logger: {}", msg)
            }
        }
    }
}

impl Error for MainError {}

fn start_cleanup_jobs<C: 'static>(conn_readwrite: C)
where
    C: DbConnection + DbConnectionWrite + Clone + Send,
{
    thread::spawn(move || {
        cleanup_jobs_loop(conn_readwrite);
    });
}

fn cleanup_jobs_loop<C: 'static>(conn_readwrite: C)
where
    C: DbConnection + DbConnectionWrite + Clone + Send,
{
    let mut once_refresh_config = false;
    let mut once_pull = true;
    let mut once_vote_fetch = true;
    let mut once_cleanup = true;
    let mut once_check = true;
    let mut once_refresh_caches = true;
    let mut once_backup = true;

    let mut last_time_refresh_config = Instant::now();
    let mut last_time_pull = Instant::now();
    let mut last_time_vote_fetch = Instant::now();
    let mut last_time_cleanup = Instant::now();
    let mut last_time_check = Instant::now();
    let mut last_time_refresh_caches = Instant::now();
    let mut last_time_backup = Instant::now();

    let mut list_deleted: Vec<UuidWithTime> = vec![];
    let client = Client::new();
    loop {
        let config = config::get_config()
            .expect("No config loaded")
            .lock()
            .expect("Config could not be pulled from shared memory.")
            .clone();
        if config.refresh_config_interval.as_secs() > 0
            && (once_refresh_config
                || last_time_refresh_config.elapsed().as_secs()
                    >= config.refresh_config_interval.as_secs())
        {
            once_refresh_config = false;
            last_time_refresh_config = Instant::now();
            match config::load_all_extra_configs(&config) {
                Ok(_) => {}
                Err(err) => {
                    error!("Reload config: {}", err);
                }
            }
        }

        if config.servers_pull.len() > 0
            && (once_pull
                || last_time_pull.elapsed().as_secs() >= config.mirror_pull_interval.as_secs())
        {
            once_pull = false;
            once_refresh_caches = true;
            last_time_pull = Instant::now();
            let result = pull::pull_worker(
                &client,
                conn_readwrite.clone(),
                &config.servers_pull,
                config.chunk_size_changes,
                config.chunk_size_checks,
                config.chunk_size_clicks,
                config.max_duplicates,
                &mut list_deleted,
                config.enable_check_sync,
                config.enable_click_sync,
            );
            match result {
                Ok(_) => {}
                Err(err) => {
                    error!("Error in pull worker: {}", err);
                }
            }
            // remove items from deleted list after 1 day
            list_deleted.retain(|item| item.instant.elapsed().as_secs() < 3600 * 24);
            debug!(
                "List of deleted station uuids (duplicates): len={}",
                list_deleted.len()
            );
        }

        // The numbers the other servers counted themselves. Votes are not
        // part of the pull above: every server offers its own number and
        // adds up what it fetched from the others.
        if config.servers_pull.len() > 0
            && config.vote_fetch_interval.as_secs() > 0
            && (once_vote_fetch
                || last_time_vote_fetch.elapsed().as_secs()
                    >= config.vote_fetch_interval.as_secs())
        {
            once_vote_fetch = false;
            last_time_vote_fetch = Instant::now();
            let answered = pull::fetch_local_numbers(&client, &conn_readwrite, &config.servers_pull);
            if answered > 0 {
                let result = conn_readwrite.update_stations_votes(
                    config.vote_window.as_secs(),
                    config.vote_peer_timeout.as_secs(),
                    &config.servers_pull,
                );
                if let Err(err) = result {
                    error!("Error updating votes: {}", err);
                }
            }
        }

        if config.cleanup_interval.as_secs() > 0
            && (once_cleanup
                || last_time_cleanup.elapsed().as_secs() >= config.cleanup_interval.as_secs())
        {
            once_cleanup = false;
            once_refresh_caches = true;
            last_time_cleanup = Instant::now();
            let result = cleanup::do_cleanup(
                config.delete,
                conn_readwrite.clone(),
                config.click_valid_timeout.as_secs(),
                config.broken_stations_never_working_timeout.as_secs(),
                config.broken_stations_timeout.as_secs(),
                config.checks_timeout.as_secs(),
                config.clicks_timeout.as_secs(),
                config.unused_streaming_server_timeout.as_secs(),
                config.max_station_history,
                config.recheck_stations,
                config.chunk_size_duplicates,
                config.vote_window.as_secs(),
                config.vote_peer_timeout.as_secs(),
                &config.servers_pull,
            );
            if let Err(error) = result {
                error!("Error: {}", error);
            }
        }

        if config.enable_check
            && (once_check || last_time_check.elapsed().as_secs() >= config.pause.as_secs())
        {
            info!(
                "Check started.. (concurrency: {}, chunksize: {})",
                config.concurrency, config.check_stations
            );
            once_check = false;
            once_refresh_caches = true;
            last_time_check = Instant::now();
            let result = check::dbcheck(
                conn_readwrite.clone(),
                &config.source,
                &config.useragent,
                config.concurrency,
                config.check_stations,
                config.tcp_timeout.as_secs(),
                config.max_depth,
                config.retries,
                config.check_servers,
                config.recheck_existing_favicon,
                config.enable_extract_favicon,
                config.favicon_size_min,
                config.favicon_size_max,
                config.favicon_size_optimum,
                config.recheck_stations,
                config.recheck_interval.as_secs() / 3600,
                config.check_step_log_max_size,
            );

            match result {
                Ok(_) => {}
                Err(err) => {
                    error!("Check worker error: {}", err);
                }
            }
            if config.check_servers {
                let result = checkserver::do_check(
                    conn_readwrite.clone(),
                    config.check_servers_chunksize,
                    config.concurrency,
                );
                match result {
                    Ok(_) => {}
                    Err(err) => {
                        error!("Check worker error: {}", err);
                    }
                }
            }
        }

        if config.update_caches_interval.as_secs() > 0
            && (once_refresh_caches
                || last_time_refresh_caches.elapsed().as_secs()
                    >= config.update_caches_interval.as_secs())
        {
            once_refresh_caches = false;
            last_time_refresh_caches = Instant::now();
            let result = refresh::refresh_all_caches(conn_readwrite.clone(), config.max_cache_item_len);
            match result {
                Ok(_) => {}
                Err(err) => {
                    error!("Refresh worker error: {}", err);
                }
            }
        }

        // Manage backups if backup directory is configured
        if !config.backup_dir.is_empty()
            && (once_backup
                || last_time_backup.elapsed().as_secs() >= config.backup_max_age.as_secs() / 2)
        {
            once_backup = false;
            last_time_backup = Instant::now();

            match backup::manage_backups(
                &conn_readwrite.clone(),
                &config.backup_dir,
                config.backup_max_age.as_secs(),
                config.backup_keep_count,
            ) {
                Ok(_new_backup) => {}
                Err(err) => {
                    error!("Backup error: {}", err);
                }
            }
        }

        thread::sleep(Duration::from_secs(10));
    }
}

fn mainloopitem(
    mut connection_readwrite: MysqlConnection,
    connection_readonly: MysqlConnection,
    config: Config,
) -> Result<()> {
    trace!("mainloopitem()");
    if config.no_migrations {
        if connection_readwrite.migrations_needed()? {
            error!("Migrations are needed but not allowed by parameter!");
            std::process::exit(1);
        } else {
            debug!("Migrations are not allowed but not needed.");
        }
    } else {
        connection_readwrite.do_migrations(
            config.ignore_migration_errors,
            config.allow_database_downgrade,
        )?;
    }
    use config::ConfigSubCommand;
    match config.sub_command {
        ConfigSubCommand::Migrate => {}
        ConfigSubCommand::CleanHistory => {
            delete_duplicate_changes(&mut connection_readwrite, 3)?;
        }
        ConfigSubCommand::ResetHistory => {
            resethistory(&mut connection_readwrite)?;
        }
        ConfigSubCommand::ManualBackup(ref backup_dir) => {
            info!("Creating manual backup in directory: {}", backup_dir);
            let backup_path = backup::create_manual_backup(&connection_readwrite, backup_dir)?;
            println!(
                "Manual backup successfully created at: {}",
                backup_path.display()
            );
        }
        ConfigSubCommand::API => {
            let registry = prometheus_exporter::create_registry(&config.prometheus_exporter_prefix, config.metrics_client_limits()).expect("Unable to create prometheus registry.");
            let cache = GenericCache::new(config.cache_type.clone().into(), config.cache_url.clone(), config.cache_ttl.as_secs().try_into().expect("cache-ttl is too high"));

            let handle = start_axum_in_thread(connection_readwrite, connection_readonly, config, registry, cache);
            // the web server runs until the process ends
            let _ = handle.join();
        }
        ConfigSubCommand::CleanUpWorker => {
            cleanup_jobs_loop(connection_readwrite.clone());
        }
        _ => {
            let registry = prometheus_exporter::create_registry(&config.prometheus_exporter_prefix, config.metrics_client_limits()).expect("Unable to create prometheus registry.");
            let cache = GenericCache::new(config.cache_type.clone().into(), config.cache_url.clone(), config.cache_ttl.as_secs().try_into().expect("cache-ttl is too high"));

            start_cleanup_jobs(connection_readwrite.clone());
            let handle = start_axum_in_thread(connection_readwrite, connection_readonly, config, registry, cache);
            // the web server runs until the process ends
            let _ = handle.join();
        }
    }
    Ok(())
}

fn mainloop() -> Result<()> {
    // load config
    config::load_main_config()?;
    let config = {
        config::get_config()
            .expect("config could not be loaded")
            .lock()
            .expect("could not load config from shared mem")
            .clone()
    };
    logger::setup_logger(config.log_level, &config.log_dir, config.log_json)
        .map_err(|e| MainError::LoggerInitError(e.to_string()))?;
    info!("Config: {:#?}", config);
    // clicktrend compares the clicks of the last 24 hours with the 24 hours before
    if config.delete
        && config.clicks_timeout.as_secs() > 0
        && config.clicks_timeout.as_secs() < 2 * 24 * 3600
    {
        warn!(
            "clicks-timeout is shorter than 2 days ({} seconds). clicktrend needs the clicks of 2 days, with less it only counts the clicks of the last 24 hours and is never negative",
            config.clicks_timeout.as_secs()
        );
    }
    config::load_all_extra_configs(&config)?;

    let config2 = config.clone();

    match config2.sub_command {
        config::ConfigSubCommand::None | config::ConfigSubCommand::API | config::ConfigSubCommand::CleanUpWorker => {
            thread::spawn(|| {
                loop {
                    let connection = db::MysqlConnection::new(&config2.connection_string);
                    match connection {
                        Ok(connection) => {
                            let connection_readonly =
                                db::MysqlConnection::new(&config2.clone().connection_readonly_string.unwrap_or(config2.connection_string.clone()));
                            match connection_readonly {
                                Ok(connection_readonly) => {
                                    match mainloopitem(connection, connection_readonly, config2) {
                                        Err(err) => {
                                            error!("Error: {}", err);
                                        }
                                        Ok(_) => {}
                                    }
                                    break;
                                }
                                Err(e) => {
                                    error!("DB connection error: {}", e);
                                    thread::sleep(time::Duration::from_millis(1000));
                                }
                            }
                            break;
                        }
                        Err(e) => {
                            error!("DB connection error: {}", e);
                            thread::sleep(time::Duration::from_millis(1000));
                        }
                    }
                }
            });
            let mut signals = Signals::new(&[SIGHUP])?;
            for signal in &mut signals {
                match signal {
                    SIGHUP => {
                        info!("received HUP, reload config");
                        config::load_main_config()?;
                        config::load_all_extra_configs(&config)?;
                    }
                    _ => unreachable!(),
                }
            }
        }
        _ => {
            let connection = db::MysqlConnection::new(&config2.connection_string);
            match connection {
                Ok(connection) => {
                    let connection_readonly =
                        db::MysqlConnection::new(&config2.clone().connection_readonly_string.unwrap_or(config2.connection_string.clone()));
                    match connection_readonly {
                        Ok(connection_readonly) => {
                            mainloopitem(connection, connection_readonly, config2)?;
                        }
                        Err(e) => {
                            error!("DB connection error: {}", e);
                            thread::sleep(time::Duration::from_millis(1000));
                        }
                    }
                }
                Err(e) => {
                    error!("DB connection error: {}", e);
                    thread::sleep(time::Duration::from_millis(1000));
                    std::process::exit(1);
                }
            }
        }
    }

    Ok(())
}

fn main() -> Result<()> {
    mainloop()?;
    Ok(())
}
