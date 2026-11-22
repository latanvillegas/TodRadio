//use crate::api::api_response::ApiResponse;
use crate::{api::ApiResponse, db::DbConnection};
use anyhow::Result;
use prometheus::{
    Encoder, HistogramVec, IntCounter, IntCounterVec, IntGauge, Registry, TextEncoder,
};
use std::convert::TryInto;

/// Values of the label `server`: which of the two web servers answered
pub const SERVER_ROUILLE: &str = "rouille";
pub const SERVER_AXUM: &str = "axum";

/// Value of the label `url` for everything that is not a known endpoint
pub const URL_OTHER: &str = "other";

const URL_FORMATS: [&str; 8] = ["json", "xml", "csv", "m3u", "pls", "xspf", "ttl", "soundtouch"];
const URL_FILES: [&str; 6] = ["metrics", "health", "ping", "favicon.ico", "robots.txt", "main.css"];
const URL_COMMANDS: [&str; 17] = [
    "languages", "countries", "countrycodes", "states", "codecs", "tags", "stations", "servers",
    "stats", "checks", "clicks", "checksteps", "add", "config", "streamingservers", "vote", "url",
];
const URL_STATION_LISTS: [&str; 23] = [
    "topvote", "topclick", "lastclick", "lastchange", "broken", "changed", "byurl",
    "byserveruuid", "byuuid", "search", "byname", "bynameexact", "bycodec", "bycodecexact",
    "bycountry", "bycountryexact", "bycountrycodeexact", "bystate", "bystateexact", "bytag",
    "bytagexact", "bylanguage", "bylanguageexact",
];
const URL_SERVER_LISTS: [&str; 2] = ["byserveruuid", "bystationuuid"];

/// Value of the label `url` of a request, used by rouille and axum.
///
/// The number of values must have an upper bound, every value is an own
/// time series. So only the fixed part of a known endpoint is kept
/// (`/json/stations/bycountry/austria` is `/json/stations/bycountry`,
/// `/json/tags/rock` is `/json/tags`), everything else is `other`.
pub fn url_label(url: &str) -> String {
    let path = url.split('?').next().unwrap_or("");
    if !path.starts_with('/') {
        return URL_OTHER.to_string();
    }
    let mut parts = path.split('/').skip(1);
    let first = parts.next().unwrap_or("");
    let command = match parts.next() {
        Some(command) => command,
        None => {
            return if first.is_empty() {
                "/".to_string()
            } else if URL_FILES.contains(&first) {
                format!("/{}", first)
            } else {
                URL_OTHER.to_string()
            };
        }
    };
    if !URL_FORMATS.contains(&first) || !URL_COMMANDS.contains(&command) {
        return URL_OTHER.to_string();
    }
    let lists: &[&str] = match command {
        "stations" => &URL_STATION_LISTS,
        "streamingservers" => &URL_SERVER_LISTS,
        // the rest of the path is a search term or an id
        _ => return format!("/{}/{}", first, command),
    };
    match parts.next() {
        None => format!("/{}/{}", first, command),
        Some(list) if lists.contains(&list) => format!("/{}/{}/{}", first, command, list),
        Some(_) => URL_OTHER.to_string(),
    }
}

#[derive(Clone)]
pub struct RegistryLinks {
    pub registry: Registry,
    pub timer: HistogramVec,

    pub api_calls: IntCounterVec,
    pub content_type_requests: IntCounterVec,
    pub clicks: IntCounter,
    pub cache_hits: IntCounter,
    pub cache_misses: IntCounter,
    pub list_file_hits: IntCounter,

    pub stations_broken: IntGauge,
    pub stations_working: IntGauge,
    pub stations_todo: IntGauge,
    pub stations_deletable_never_worked: IntGauge,
    pub stations_deletable_were_working: IntGauge,
    pub country_count: IntGauge,
    pub tags_count: IntGauge,
    pub language_count: IntGauge,
}

pub fn create_registry(prefix: &str) -> Result<RegistryLinks> {
    // Create a Counter.
    let timer = register_histogram_vec!("timer", "Timer for the api", &["server", "method"])?;
    let api_calls = IntCounterVec::new(
        opts!("api_calls", "Calls to the api"),
        &["server", "method", "url", "status_code"],
    )?;
    let content_type_requests = IntCounterVec::new(
        opts!("content_type_requests", "Requests counted by content-type and method"),
        &["method", "content_type"],
    )?;
    let clicks = IntCounter::new("station_clicks", "Clicks on stations")?;
    let cache_hits = IntCounter::new("cache_hits", "Cache hits")?;
    let cache_misses = IntCounter::new("cache_misses", "Cache misses")?;
    let list_file_hits = IntCounter::new(
        "list_file_hits",
        "Requests for the complete station list that were answered from a file",
    )?;

    let stations_broken = IntGauge::new("stations_broken", "Count of stations that are broken")?;
    let stations_working = IntGauge::new(
        "stations_working",
        "Count of stations that are working/usable",
    )?;
    let stations_todo = IntGauge::new(
        "stations_todo",
        "Count of stations that are in the queue for checking",
    )?;
    let stations_deletable_never_worked = IntGauge::new(
        "stations_deletable_never_worked",
        "Count of stations that are in the list for deletion and which never worked",
    )?;
    let stations_deletable_were_working = IntGauge::new(
        "stations_deletable_were_working",
        "Count of stations that are in the list for deletion and which worked at some point",
    )?;
    let country_count = IntGauge::new("country_count", "Count of countries")?;
    let tags_count = IntGauge::new("tags_count", "Count of tags")?;
    let language_count = IntGauge::new("language_count", "Count of languages")?;

    let registry = Registry::new_custom(Some(prefix.to_string()), None)?;
    registry.register(Box::new(timer.clone()))?;
    registry.register(Box::new(api_calls.clone()))?;
    registry.register(Box::new(content_type_requests.clone()))?;
    registry.register(Box::new(clicks.clone()))?;
    registry.register(Box::new(cache_hits.clone()))?;
    registry.register(Box::new(cache_misses.clone()))?;
    registry.register(Box::new(list_file_hits.clone()))?;
    registry.register(Box::new(stations_broken.clone()))?;
    registry.register(Box::new(stations_working.clone()))?;
    registry.register(Box::new(stations_todo.clone()))?;
    registry.register(Box::new(stations_deletable_never_worked.clone()))?;
    registry.register(Box::new(stations_deletable_were_working.clone()))?;
    registry.register(Box::new(country_count.clone()))?;
    registry.register(Box::new(tags_count.clone()))?;
    registry.register(Box::new(language_count.clone()))?;

    Ok(RegistryLinks {
        registry,
        timer,
        api_calls,
        content_type_requests,
        clicks,
        cache_hits,
        cache_misses,
        list_file_hits,
        stations_broken,
        stations_working,
        stations_todo,
        stations_deletable_never_worked,
        stations_deletable_were_working,
        country_count,
        tags_count,
        language_count,
    })
}

pub fn render<A>(
    connection_new: &A,
    broken_stations_never_working_timeout: u64,
    broken_stations_timeout: u64,
    registry: RegistryLinks,
) -> Result<ApiResponse>
where
    A: DbConnection,
{
    Ok(ApiResponse::Text(render_internal(
        connection_new,
        broken_stations_never_working_timeout,
        broken_stations_timeout,
        registry,
    )?))
}

pub fn render_internal<A>(
    connection_new: &A,
    broken_stations_never_working_timeout: u64,
    broken_stations_timeout: u64,
    registry: RegistryLinks,
) -> Result<String>
where
    A: DbConnection,
{
    let stations_broken = connection_new.get_station_count_broken()?;
    let stations_working = connection_new.get_station_count_working()?;
    let stations_todo = connection_new.get_station_count_todo(24)?;
    let stations_deletable_never_worked =
        connection_new.get_deletable_never_working(broken_stations_never_working_timeout)?;
    let stations_deletable_were_working =
        connection_new.get_deletable_were_working(broken_stations_timeout)?;

    let country_count = connection_new.get_country_count()?;
    let tags_count = connection_new.get_tag_count()?;
    let language_count = connection_new.get_language_count()?;

    registry.stations_broken.set(stations_broken.try_into()?);
    registry.stations_working.set(stations_working.try_into()?);
    registry.stations_todo.set(stations_todo.try_into()?);
    registry
        .stations_deletable_never_worked
        .set(stations_deletable_never_worked.try_into()?);
    registry
        .stations_deletable_were_working
        .set(stations_deletable_were_working.try_into()?);
    registry.country_count.set(country_count.try_into()?);
    registry.tags_count.set(tags_count.try_into()?);
    registry.language_count.set(language_count.try_into()?);

    // Gather the metrics.
    let mut buffer = vec![];
    let encoder = TextEncoder::new();
    let metric_families = registry.registry.gather();
    encoder.encode(&metric_families, &mut buffer)?;

    // Output to the standard output.
    Ok(String::from_utf8(buffer)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_label_keeps_the_fixed_part_of_known_endpoints() {
        assert_eq!(url_label("/"), "/");
        assert_eq!(url_label("/metrics"), "/metrics");
        assert_eq!(url_label("/favicon.ico"), "/favicon.ico");
        assert_eq!(url_label("/json/stations"), "/json/stations");
        assert_eq!(url_label("/json/stations?limit=10&order=name"), "/json/stations");
        assert_eq!(url_label("/xml/stations/topvote"), "/xml/stations/topvote");
        assert_eq!(url_label("/xml/stations/topvote/100"), "/xml/stations/topvote");
        assert_eq!(url_label("/json/stations/topvote/"), "/json/stations/topvote");
        assert_eq!(url_label("/json/stations/bycountry/austria"), "/json/stations/bycountry");
        assert_eq!(url_label("/json/stations/byname/a/b/c"), "/json/stations/byname");
        assert_eq!(url_label("/csv/stations/changed/some-uuid"), "/csv/stations/changed");
        assert_eq!(url_label("/json/tags"), "/json/tags");
        assert_eq!(url_label("/json/tags/rock"), "/json/tags");
        assert_eq!(url_label("/json/states/Austria/w"), "/json/states");
        assert_eq!(url_label("/json/url/some-uuid"), "/json/url");
        assert_eq!(url_label("/json/vote/some-uuid"), "/json/vote");
        assert_eq!(url_label("/m3u/url/some-uuid"), "/m3u/url");
        assert_eq!(
            url_label("/json/streamingservers/bystationuuid"),
            "/json/streamingservers/bystationuuid"
        );
    }

    #[test]
    fn url_label_has_one_value_for_everything_else() {
        for url in [
            "",
            "no-slash",
            "/api/views",
            "/wp-login.php",
            "/json",
            "/json/",
            "/json/unknown",
            "/foo/stations",
            "/json/stations/",
            "/json/stations/unknown",
            "/json/stations/unknown/x",
            "/json/streamingservers/unknown",
            "/v2/json/url/some-uuid",
            "/static/../etc/passwd",
        ] {
            assert_eq!(url_label(url), URL_OTHER, "{}", url);
        }
    }
}
