mod appstate;
mod cache;
mod codecs;
mod config;
mod countries;
mod countrycodes;
mod languages;
mod list_files;
mod logs;
mod metrics;
mod other;
mod paramtype;
mod rows;
mod states;
mod stations;
mod stats;
mod tags;
mod vote;

use crate::api_axum::codecs::{
    endpoint_get_codecs, endpoint_get_codecs_filtered, endpoint_post_codecs,
    endpoint_post_codecs_filtered,
};
use crate::api_axum::countries::{endpoint_post_countries, endpoint_post_countries_filtered};
use crate::api_axum::countrycodes::{
    endpoint_get_countrycodes, endpoint_get_countrycodes_filtered, endpoint_post_countrycodes,
    endpoint_post_countrycodes_filtered,
};
use crate::api_axum::languages::{
    endpoint_get_languages, endpoint_get_languages_filtered, endpoint_post_languages,
    endpoint_post_languages_filtered,
};
use crate::api_axum::states::{
    endpoint_get_states, endpoint_get_states_filtered, endpoint_post_states,
    endpoint_post_states_filtered,
};
use crate::api_axum::tags::{
    endpoint_get_tags, endpoint_get_tags_filtered, endpoint_post_tags, endpoint_post_tags_filtered,
};
use crate::api_axum::vote::endpoint_vote;
use crate::{api::cache::GenericCache, api_axum::countries::endpoint_get_countries_filtered};
use crate::{config::Config, db::MysqlConnection, prometheus_exporter::RegistryLinks};
pub use appstate::AppState;
use axum::{
    Router,
    middleware::{self},
    routing::{any, get, post},
};
use cache::cache_layer;
use config::endpoint_get_config;
use countries::endpoint_get_countries;
use logs::access_log;
use metrics::endpoint_get_metrics;
use stations::{
    endpoint_get_stations, endpoint_get_stations_command, endpoint_get_stations_search,
    endpoint_post_stations, endpoint_post_stations_command, endpoint_post_stations_search,
};
use stats::endpoint_get_stats;
use std::{net::SocketAddr, time::Duration};
use std::{sync::Arc, thread};
use tower_http::cors::CorsLayer;

pub fn start_axum_in_thread(
    connection_readwrite: MysqlConnection,
    connection_readonly: MysqlConnection,
    config: Config,
    registry: RegistryLinks,
    cache: GenericCache,
) -> thread::JoinHandle<()> {
    if cache.needs_cleanup() {
        let mut cache_cleanup = cache.clone();
        thread::spawn(move || {
            loop {
                trace!("Cache cleanup run..");
                cache_cleanup.cleanup();
                thread::sleep(Duration::from_secs(60));
            }
        });
    }

    let list_files = list_files::ListFiles::new(config.list_files_interval);
    list_files::start_generator(
        list_files.clone(),
        connection_readonly.clone(),
        &config.list_files_dir,
        &config.list_files_formats,
    );

    thread::spawn(move || {
        let bind_addr = format!("{}:{}", config.listen_host, config.listen_port);
        // The endpoints talk to the database with a synchronous driver, so
        // a request keeps its thread while the database works. The number
        // of worker threads is the number of requests that are answered at
        // the same time (option `threads`).
        let threads = config.threads.max(1);
        info!("Listen on {} with {} threads", bind_addr, threads);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(threads)
            .enable_all()
            .build()
            .expect("tokio runtime");

        let state = AppState {
            list_files,
            stream_limit: Arc::new(tokio::sync::Semaphore::new(
                config.api_max_parallel_streams.max(1),
            )),
            config: Arc::new(config),
            db_readonly: connection_readonly,
            db_readwrite: connection_readwrite,
            cache,
            registry,
        };

        rt.block_on(async {
            let app = get_router(state);

            let listener = tokio::net::TcpListener::bind(bind_addr)
                .await
                .expect("bind axum");

            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .expect("serve axum");
        });
    })
}

fn get_router(appstate: AppState) -> Router {
    let uncached = Router::new()
        .route("/metrics", get(endpoint_get_metrics))
        .route("/{format}/vote/{uuid}", get(endpoint_vote))
        .route("/{format}/vote/{uuid}", post(endpoint_vote))
        .with_state(appstate.clone())
        .layer(middleware::from_fn_with_state(appstate.clone(), other::front))
        .layer(CorsLayer::permissive())
        .layer(middleware::from_fn(other::options))
        .layer(middleware::from_fn_with_state(appstate.clone(), access_log));

    let cached = Router::new()
        .route("/{format}/config", get(endpoint_get_config))
        .route("/{format}/stats", get(endpoint_get_stats))
        .route("/{format}/stations", get(endpoint_get_stations))
        .route("/{format}/stations", post(endpoint_post_stations))
        .route("/{format}/stations/{command}", get(endpoint_get_stations_command))
        .route("/{format}/stations/{command}", post(endpoint_post_stations_command))
        .route(
            "/{format}/stations/{command}/{search}",
            get(endpoint_get_stations_search),
        )
        .route(
            "/{format}/stations/{command}/{search}",
            post(endpoint_post_stations_search),
        )
        .route("/{format}/countries", get(endpoint_get_countries))
        .route(
            "/{format}/countries/{filter}",
            get(endpoint_get_countries_filtered),
        )
        .route("/{format}/countries", post(endpoint_post_countries))
        .route(
            "/{format}/countries/{filter}",
            post(endpoint_post_countries_filtered),
        )
        .route("/{format}/countrycodes", get(endpoint_get_countrycodes))
        .route(
            "/{format}/countrycodes/{filter}",
            get(endpoint_get_countrycodes_filtered),
        )
        .route("/{format}/countrycodes", post(endpoint_post_countrycodes))
        .route(
            "/{format}/countrycodes/{filter}",
            post(endpoint_post_countrycodes_filtered),
        )
        .route("/{format}/languages", get(endpoint_get_languages))
        .route(
            "/{format}/languages/{filter}",
            get(endpoint_get_languages_filtered),
        )
        .route("/{format}/languages", post(endpoint_post_languages))
        .route(
            "/{format}/languages/{filter}",
            post(endpoint_post_languages_filtered),
        )
        .route("/{format}/codecs", get(endpoint_get_codecs))
        .route(
            "/{format}/codecs/{filter}",
            get(endpoint_get_codecs_filtered),
        )
        .route("/{format}/codecs", post(endpoint_post_codecs))
        .route(
            "/{format}/codecs/{filter}",
            post(endpoint_post_codecs_filtered),
        )
        .route("/{format}/tags", get(endpoint_get_tags))
        .route("/{format}/tags/{filter}", get(endpoint_get_tags_filtered))
        .route("/{format}/tags", post(endpoint_post_tags))
        .route(
            "/{format}/tags/{filter}",
            post(endpoint_post_tags_filtered),
        )
        .route("/{format}/states", get(endpoint_get_states))
        .route(
            "/{format}/states/{filter}",
            get(endpoint_get_states_filtered),
        )
        .route("/{format}/states", post(endpoint_post_states))
        .route(
            "/{format}/states/{filter}",
            post(endpoint_post_states_filtered),
        )
        // everything else is answered like in rouille, see other.rs
        // the lists that other servers pull, as streams
        .route("/{format}/stations/changed", any(rows::endpoint_rows))
        .route("/{format}/stations/changed/{uuid}", any(rows::endpoint_rows))
        .route("/{format}/stations/local", any(rows::endpoint_rows))
        .route("/{format}/checks", any(rows::endpoint_rows))
        .route("/{format}/checks/{uuid}", any(rows::endpoint_rows))
        .route("/{format}/clicks", any(rows::endpoint_rows))
        .route("/{format}/clicks/{uuid}", any(rows::endpoint_rows))
        .route("/", any(other::endpoint_other))
        .route("/{format}", any(other::endpoint_other))
        .route("/{format}/{command}", any(other::endpoint_other))
        .route("/{format}/{command}/{p1}", any(other::endpoint_other))
        .route("/{format}/{command}/{p1}/{p2}", any(other::endpoint_other))
        // A slash at the end is an empty search term or id in rouille
        // (`/json/tags/`, `/json/stations/byname/`). Rare, so these paths
        // are answered by the function of rouille for every endpoint.
        .route("/{format}/{command}/", any(other::endpoint_other))
        .route("/{format}/{command}/{p1}/", any(other::endpoint_other))
        // a known path with another method than GET or POST is not found, like in rouille
        .method_not_allowed_fallback(|| async { axum::http::StatusCode::NOT_FOUND })
        .with_state(appstate.clone())
        .layer(axum::middleware::from_fn_with_state(
            appstate.clone(),
            cache_layer,
        ))
        .layer(middleware::from_fn_with_state(appstate.clone(), other::front))
        .layer(CorsLayer::permissive())
        .layer(middleware::from_fn(other::options))
        .layer(middleware::from_fn_with_state(appstate.clone(), access_log));

    Router::new().merge(uncached).merge(cached)
}
