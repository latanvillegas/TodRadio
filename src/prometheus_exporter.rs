//use crate::api::api_response::ApiResponse;
use crate::{api::ApiResponse, db::DbConnection};
use anyhow::Result;
use prometheus::{
    Encoder, HistogramVec, IntCounter, IntCounterVec, IntGauge, Registry, TextEncoder,
};
use std::collections::{HashMap, HashSet};
use std::convert::TryInto;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

/// Value of the label `url` of a request.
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

/// Value of the label `client` for requests without a User-Agent
pub const CLIENT_NONE: &str = "none";
/// Value of the label `client` for everything that starts with `Mozilla/`
pub const CLIENT_BROWSER: &str = "browser";
/// Value of the labels `client` and `version` for everything that is not
/// a value of its own (not a valid name, not seen often enough, limit reached)
pub const CLIENT_OTHER: &str = "other";
/// Value of the label `version` for a client that sends no version
pub const VERSION_NONE: &str = "none";

const CLIENT_NAME_MAX_LEN: usize = 40;
const CLIENT_VERSION_MAX_LEN: usize = 20;

fn is_client_label_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-')
}

/// Name and version of a client, from the text of the header `User-Agent`.
///
/// The first product of the header (the text up to the first whitespace) is
/// split at the first `/`: `RadioDroid2/0.86` is `radiodroid2` and `0.86`.
///
/// - Name: lowercase, only ASCII letters, digits, `.`, `_`, `+`, `-`, at most
///   40 characters. Anything else is `other`.
/// - Version: only its first two parts (`3.0.21` is `3.0`), so that a patch
///   release is not a value of its own. Same characters as the name, at most
///   20 characters, anything else is no version.
/// - Everything that starts with `Mozilla/` is `browser`, without version.
/// - A missing or empty header is `none`.
///
/// Anybody can send any text here. This function only limits the form of a
/// value, the number of values is limited by [`ClientTracker`].
pub fn client_label(user_agent: Option<&str>) -> (String, Option<String>) {
    let user_agent = user_agent.unwrap_or("").trim();
    if user_agent.is_empty() {
        return (CLIENT_NONE.to_string(), None);
    }
    if user_agent.starts_with("Mozilla/") {
        return (CLIENT_BROWSER.to_string(), None);
    }
    let product = user_agent.split_whitespace().next().unwrap_or("");
    let (name, version) = match product.split_once('/') {
        Some((name, version)) => (name, Some(version)),
        None => (product, None),
    };
    if name.is_empty() || name.len() > CLIENT_NAME_MAX_LEN || !name.chars().all(is_client_label_char) {
        return (CLIENT_OTHER.to_string(), None);
    }
    let version = version.and_then(|version| {
        let mut parts = version.split('.');
        let short = match (parts.next(), parts.next()) {
            (Some(major), Some(minor)) if !minor.is_empty() => format!("{}.{}", major, minor),
            (Some(major), _) => major.to_string(),
            _ => String::new(),
        };
        let valid = !short.is_empty()
            && !short.starts_with('.')
            && short.len() <= CLIENT_VERSION_MAX_LEN
            && short.chars().all(is_client_label_char);
        valid.then(|| short.to_ascii_lowercase())
    });
    (name.to_ascii_lowercase(), version)
}

/// Value of the label `status` of the metrics per client: the class of the
/// status code (`2xx`, `4xx`, ..)
pub fn status_class(status: u16) -> &'static str {
    match status / 100 {
        1 => "1xx",
        2 => "2xx",
        3 => "3xx",
        4 => "4xx",
        5 => "5xx",
        _ => "other",
    }
}

/// Limits for the values of the labels `client` and `version`
#[derive(Clone, Debug)]
pub struct ClientLimits {
    /// A name (or a version of a client) becomes a value of its own after
    /// it was seen this often
    pub min_requests: u64,
    /// Max number of names that are values of their own
    pub clients_max: usize,
    /// Max number of versions per client that are values of their own.
    /// 0: versions are not counted at all
    pub versions_max: usize,
    /// Max number of names and versions that are remembered while they have
    /// not reached `min_requests`
    pub candidates_max: usize,
    /// Interval in which the candidates are forgotten
    pub candidates_interval: Duration,
}

impl Default for ClientLimits {
    fn default() -> Self {
        ClientLimits {
            min_requests: 100,
            clients_max: 200,
            versions_max: 10,
            candidates_max: 10000,
            candidates_interval: Duration::from_secs(24 * 3600),
        }
    }
}

struct ClientTrackerState {
    /// names that are values of their own, with their versions
    clients: HashMap<String, HashSet<String>>,
    /// names (`name`) and versions (`name/version`) that were seen, but not
    /// often enough yet
    candidates: HashMap<String, u64>,
    candidates_since: Instant,
}

/// Keeps the number of values of the labels `client` and `version` bounded.
///
/// The User-Agent is a text that anybody can choose, and every value of a
/// label is an own time series. So a name only becomes a value after it was
/// seen `min_requests` times, and only as long as there are less than
/// `clients_max` names. The same holds for the versions of a client. All
/// other requests are counted as `other`.
pub struct ClientTracker {
    limits: ClientLimits,
    state: Mutex<ClientTrackerState>,
}

impl ClientTracker {
    pub fn new(limits: ClientLimits) -> Self {
        ClientTracker {
            limits,
            state: Mutex::new(ClientTrackerState {
                clients: HashMap::new(),
                candidates: HashMap::new(),
                candidates_since: Instant::now(),
            }),
        }
    }

    /// Counts one sighting of a candidate, true if it reached the minimum
    fn seen_often_enough(&self, state: &mut ClientTrackerState, key: String) -> bool {
        if self.limits.min_requests <= 1 {
            return true;
        }
        if !state.candidates.contains_key(&key) && state.candidates.len() >= self.limits.candidates_max {
            return false;
        }
        let count = state.candidates.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count >= self.limits.min_requests {
            state.candidates.remove(&key);
            return true;
        }
        false
    }

    /// Values of the labels `client` and `version` for one request, from the
    /// output of [`client_label`]. The version is `None` if it shall not be
    /// counted: for `none`, `browser` and `other`, or if versions are off.
    pub fn labels(&self, name: &str, version: Option<&str>) -> (String, Option<String>) {
        self.labels_at(name, version, Instant::now())
    }

    fn labels_at(&self, name: &str, version: Option<&str>, now: Instant) -> (String, Option<String>) {
        if name == CLIENT_NONE || name == CLIENT_BROWSER || name == CLIENT_OTHER {
            return (name.to_string(), None);
        }
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        if now.saturating_duration_since(state.candidates_since) >= self.limits.candidates_interval {
            state.candidates.clear();
            state.candidates_since = now;
        }

        if !state.clients.contains_key(name) {
            if state.clients.len() >= self.limits.clients_max
                || !self.seen_often_enough(&mut state, name.to_string())
            {
                return (CLIENT_OTHER.to_string(), None);
            }
            state.clients.insert(name.to_string(), HashSet::new());
        }

        if self.limits.versions_max == 0 {
            return (name.to_string(), None);
        }
        let version = match version {
            Some(version) => version,
            None => return (name.to_string(), Some(VERSION_NONE.to_string())),
        };
        let known = state.clients.get(name).map(|v| v.contains(version)).unwrap_or(false);
        if !known {
            let full = state.clients.get(name).map(|v| v.len()).unwrap_or(0) >= self.limits.versions_max;
            if full || !self.seen_often_enough(&mut state, format!("{}/{}", name, version)) {
                return (name.to_string(), Some(CLIENT_OTHER.to_string()));
            }
            if let Some(versions) = state.clients.get_mut(name) {
                versions.insert(version.to_string());
            }
        }
        (name.to_string(), Some(version.to_string()))
    }
}

impl RegistryLinks {
    /// Counts one request in the metrics per client
    pub fn count_client(&self, user_agent: Option<&str>, status: u16) {
        let (name, version) = client_label(user_agent);
        let (client, version) = self.clients.labels(&name, version.as_deref());
        self.api_calls_by_client
            .with_label_values(&[client.as_str(), status_class(status)])
            .inc();
        if let Some(version) = version {
            self.api_client_versions
                .with_label_values(&[client.as_str(), version.as_str()])
                .inc();
        }
    }
}

#[derive(Clone)]
pub struct RegistryLinks {
    pub registry: Registry,
    pub timer: HistogramVec,

    pub api_calls: IntCounterVec,
    pub content_type_requests: IntCounterVec,
    pub api_calls_by_client: IntCounterVec,
    pub api_client_versions: IntCounterVec,
    pub clients: Arc<ClientTracker>,
    pub clicks: IntCounter,
    pub cache_hits: IntCounter,
    pub cache_misses: IntCounter,
    pub list_file_hits: IntCounter,

    pub stations_broken: IntGauge,
    pub stations_working: IntGauge,
    pub stations_extended_info: IntGauge,
    pub stations_todo: IntGauge,
    pub stations_deletable_never_worked: IntGauge,
    pub stations_deletable_were_working: IntGauge,
    pub country_count: IntGauge,
    pub tags_count: IntGauge,
    pub language_count: IntGauge,
}

pub fn create_registry(prefix: &str, client_limits: ClientLimits) -> Result<RegistryLinks> {
    // Create a Counter.
    let timer = register_histogram_vec!("timer", "Timer for the api", &["method"])?;
    let api_calls = IntCounterVec::new(
        opts!("api_calls", "Calls to the api"),
        &["method", "url", "status_code"],
    )?;
    let content_type_requests = IntCounterVec::new(
        opts!("content_type_requests", "Requests counted by content-type and method"),
        &["method", "content_type"],
    )?;
    let api_calls_by_client = IntCounterVec::new(
        opts!("api_calls_by_client", "Calls to the api by client (name in the User-Agent) and class of the status code"),
        &["client", "status"],
    )?;
    let api_client_versions = IntCounterVec::new(
        opts!("api_client_versions", "Calls to the api by client and its version (first two parts)"),
        &["client", "version"],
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
    let stations_extended_info = IntGauge::new(
        "stations_extended_info",
        "Count of stations that send the headers of their owner (has_extended_info)",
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
    registry.register(Box::new(api_calls_by_client.clone()))?;
    registry.register(Box::new(api_client_versions.clone()))?;
    registry.register(Box::new(clicks.clone()))?;
    registry.register(Box::new(cache_hits.clone()))?;
    registry.register(Box::new(cache_misses.clone()))?;
    registry.register(Box::new(list_file_hits.clone()))?;
    registry.register(Box::new(stations_broken.clone()))?;
    registry.register(Box::new(stations_working.clone()))?;
    registry.register(Box::new(stations_extended_info.clone()))?;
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
        api_calls_by_client,
        api_client_versions,
        clients: Arc::new(ClientTracker::new(client_limits)),
        clicks,
        cache_hits,
        cache_misses,
        list_file_hits,
        stations_broken,
        stations_working,
        stations_extended_info,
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
    // one query for the three numbers, see MET-0 in TODO.md
    let station_counts = connection_new.get_station_counts()?;
    let stations_todo = connection_new.get_station_count_todo(24)?;
    let stations_deletable_never_worked =
        connection_new.get_deletable_never_working(broken_stations_never_working_timeout)?;
    let stations_deletable_were_working =
        connection_new.get_deletable_were_working(broken_stations_timeout)?;

    let country_count = connection_new.get_country_count()?;
    let tags_count = connection_new.get_tag_count()?;
    let language_count = connection_new.get_language_count()?;

    registry.stations_broken.set(station_counts.broken.try_into()?);
    registry.stations_working.set(station_counts.working.try_into()?);
    registry
        .stations_extended_info
        .set(station_counts.extended_info.try_into()?);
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

    #[test]
    fn client_label_splits_name_and_version() {
        fn label(ua: &str) -> (String, Option<String>) {
            client_label(Some(ua))
        }
        fn some(name: &str, version: &str) -> (String, Option<String>) {
            (name.to_string(), Some(version.to_string()))
        }
        fn none(name: &str) -> (String, Option<String>) {
            (name.to_string(), None)
        }
        assert_eq!(label("RadioDroid2/0.86"), some("radiodroid2", "0.86"));
        assert_eq!(label("VLC/3.0.21 LibVLC/3.0.21"), some("vlc", "3.0"));
        assert_eq!(label("python-requests/2.32.3"), some("python-requests", "2.32"));
        assert_eq!(label("okhttp/4.12.0"), some("okhttp", "4.12"));
        assert_eq!(label("curl/8.5.0"), some("curl", "8.5"));
        assert_eq!(label("  curl/8.5.0  "), some("curl", "8.5"));
        assert_eq!(label("my_app+x/7"), some("my_app+x", "7"));
        assert_eq!(label("App/1.0-Beta.3"), some("app", "1.0-beta"));
        assert_eq!(label("App/2."), some("app", "2"));
        assert_eq!(label("Dalvik/2.1.0 (Linux; U; Android 14)"), some("dalvik", "2.1"));
        assert_eq!(label("MyRadio"), none("myradio"));
        assert_eq!(label("MyRadio (Linux)"), none("myradio"));
        assert_eq!(
            label("Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0"),
            none(CLIENT_BROWSER)
        );
        assert_eq!(client_label(None), none(CLIENT_NONE));
        assert_eq!(label(""), none(CLIENT_NONE));
        assert_eq!(label("   "), none(CLIENT_NONE));
        // the header `-` of the access log is not a missing header
        assert_eq!(label("-"), none("-"));
    }

    #[test]
    fn client_label_odd_input() {
        fn label(ua: &str) -> (String, Option<String>) {
            client_label(Some(ua))
        }
        let other = (CLIENT_OTHER.to_string(), None);
        // only a slash, no name
        assert_eq!(label("/"), other);
        assert_eq!(label("/1.0"), other);
        // characters that are not allowed in a name
        assert_eq!(label("Радио/1.0"), other);
        assert_eq!(label("收音机/2.0"), other);
        assert_eq!(label("Rädio/1.0"), other);
        assert_eq!(label("a\"b/1.0"), other);
        assert_eq!(label("a{b}/1.0"), other);
        assert_eq!(label("a,b/1.0"), other);
        assert_eq!(label("name:x/1.0"), other);
        // too long
        assert_eq!(label(&format!("{}/1.0", "a".repeat(41))), other);
        assert_eq!(label(&"a".repeat(100000)), other);
        assert_eq!(label(&format!("{}/1.0", "a".repeat(40))), ("a".repeat(40), Some("1.0".to_string())));
        // a version that is not usable is no version, the name stays
        let app = ("app".to_string(), None);
        assert_eq!(label("App/"), app);
        assert_eq!(label("App/."), app);
        assert_eq!(label("App/.5"), app);
        assert_eq!(label("App//"), app);
        assert_eq!(label("App/1.0/2"), app);
        assert_eq!(label("App/версия"), app);
        assert_eq!(label(&format!("App/{}", "1".repeat(21))), app);
        assert_eq!(label("App/1.0\tfoo"), ("app".to_string(), Some("1.0".to_string())));
        // names of the fixed values can be sent, they are no new values
        assert_eq!(label("other/1.0"), (CLIENT_OTHER.to_string(), Some("1.0".to_string())));
    }

    #[test]
    fn client_label_same_input_same_output() {
        for ua in ["RadioDroid2/0.86", "VLC/3.0.21 LibVLC/3.0.21", "Mozilla/5.0", "", "/", "Радио/1.0"] {
            assert_eq!(client_label(Some(ua)), client_label(Some(ua)), "{}", ua);
        }
        // every output is short and has only allowed characters
        for ua in ["RadioDroid2/0.86", "A B C", "x/y/z", "ÄÖÜ", "a/1.2.3.4.5", "-", "+/+"] {
            let (name, version) = client_label(Some(ua));
            assert!(name.len() <= CLIENT_NAME_MAX_LEN && name.chars().all(is_client_label_char), "{}", ua);
            assert_eq!(name, name.to_lowercase(), "{}", ua);
            if let Some(version) = version {
                assert!(
                    version.len() <= CLIENT_VERSION_MAX_LEN && version.chars().all(is_client_label_char),
                    "{}",
                    ua
                );
            }
        }
    }

    #[test]
    fn status_class_of_status_codes() {
        assert_eq!(status_class(200), "2xx");
        assert_eq!(status_class(204), "2xx");
        assert_eq!(status_class(304), "3xx");
        assert_eq!(status_class(404), "4xx");
        assert_eq!(status_class(415), "4xx");
        assert_eq!(status_class(503), "5xx");
        assert_eq!(status_class(101), "1xx");
        assert_eq!(status_class(99), "other");
        assert_eq!(status_class(600), "other");
    }

    fn tracker(min_requests: u64, clients_max: usize, versions_max: usize, candidates_max: usize) -> ClientTracker {
        ClientTracker::new(ClientLimits {
            min_requests,
            clients_max,
            versions_max,
            candidates_max,
            candidates_interval: Duration::from_secs(3600),
        })
    }

    fn pair(client: &str, version: Option<&str>) -> (String, Option<String>) {
        (client.to_string(), version.map(|v| v.to_string()))
    }

    #[test]
    fn tracker_name_needs_the_minimum() {
        let t = tracker(3, 10, 10, 100);
        assert_eq!(t.labels("app", None), pair(CLIENT_OTHER, None));
        assert_eq!(t.labels("app", None), pair(CLIENT_OTHER, None));
        // the request that reaches the minimum is counted with the name
        assert_eq!(t.labels("app", None), pair("app", Some(VERSION_NONE)));
        assert_eq!(t.labels("app", None), pair("app", Some(VERSION_NONE)));
        // one request with an invented name creates nothing
        assert_eq!(t.labels("invented", Some("1.0")), pair(CLIENT_OTHER, None));
    }

    #[test]
    fn tracker_fixed_names_need_no_minimum_and_no_place() {
        let t = tracker(100, 0, 10, 0);
        for name in [CLIENT_NONE, CLIENT_BROWSER, CLIENT_OTHER] {
            assert_eq!(t.labels(name, Some("1.0")), pair(name, None));
        }
        assert_eq!(t.labels("app", None), pair(CLIENT_OTHER, None));
    }

    #[test]
    fn tracker_max_number_of_names() {
        let t = tracker(1, 2, 10, 100);
        assert_eq!(t.labels("a", None).0, "a");
        assert_eq!(t.labels("b", None).0, "b");
        assert_eq!(t.labels("c", None).0, CLIENT_OTHER);
        // known names stay
        assert_eq!(t.labels("a", None).0, "a");
        assert_eq!(t.labels("c", None).0, CLIENT_OTHER);
    }

    #[test]
    fn tracker_version_needs_the_minimum_too() {
        let t = tracker(2, 10, 10, 100);
        assert_eq!(t.labels("app", Some("1.0")), pair(CLIENT_OTHER, None));
        // name is known now, the version was seen once
        assert_eq!(t.labels("app", Some("1.0")), pair("app", Some(CLIENT_OTHER)));
        assert_eq!(t.labels("app", Some("1.0")), pair("app", Some("1.0")));
        assert_eq!(t.labels("app", Some("1.0")), pair("app", Some("1.0")));
        assert_eq!(t.labels("app", Some("9.9")), pair("app", Some(CLIENT_OTHER)));
        assert_eq!(t.labels("app", None), pair("app", Some(VERSION_NONE)));
    }

    #[test]
    fn tracker_max_number_of_versions_per_client() {
        let t = tracker(1, 10, 2, 100);
        assert_eq!(t.labels("app", Some("1.0")), pair("app", Some("1.0")));
        assert_eq!(t.labels("app", Some("1.1")), pair("app", Some("1.1")));
        assert_eq!(t.labels("app", Some("1.2")), pair("app", Some(CLIENT_OTHER)));
        assert_eq!(t.labels("app", Some("1.0")), pair("app", Some("1.0")));
        // the limit is per client
        assert_eq!(t.labels("b", Some("1.2")), pair("b", Some("1.2")));
    }

    #[test]
    fn tracker_versions_switched_off() {
        let t = tracker(1, 10, 0, 100);
        assert_eq!(t.labels("app", Some("1.0")), pair("app", None));
        assert_eq!(t.labels("app", None), pair("app", None));
    }

    #[test]
    fn tracker_candidates_are_bounded_and_forgotten() {
        let t = tracker(2, 10, 10, 2);
        let start = Instant::now();
        assert_eq!(t.labels_at("a", None, start).0, CLIENT_OTHER);
        assert_eq!(t.labels_at("b", None, start).0, CLIENT_OTHER);
        // no place for a third candidate, it is not remembered
        assert_eq!(t.labels_at("c", None, start).0, CLIENT_OTHER);
        assert_eq!(t.labels_at("c", None, start).0, CLIENT_OTHER);
        assert_eq!(t.state.lock().unwrap().candidates.len(), 2);
        // a candidate that reaches the minimum frees its place
        assert_eq!(t.labels_at("a", None, start).0, "a");
        assert_eq!(t.state.lock().unwrap().candidates.len(), 1);
        // after the interval the candidates are forgotten, the names stay
        let later = start + Duration::from_secs(3600);
        assert_eq!(t.labels_at("b", None, later).0, CLIENT_OTHER);
        assert_eq!(t.state.lock().unwrap().candidates.get("b"), Some(&1));
        assert_eq!(t.labels_at("a", None, later).0, "a");
    }

    #[test]
    fn count_client_writes_both_metrics() {
        let registry = create_registry(
            "test_metua",
            ClientLimits {
                min_requests: 2,
                ..ClientLimits::default()
            },
        )
        .unwrap();
        registry.count_client(Some("RadioDroid2/0.86"), 200);
        registry.count_client(Some("RadioDroid2/0.86"), 200);
        registry.count_client(Some("RadioDroid2/0.86.1"), 404);
        registry.count_client(Some("Mozilla/5.0 (X11)"), 200);
        registry.count_client(None, 500);
        let calls = |client: &str, status: &str| {
            registry.api_calls_by_client.with_label_values(&[client, status]).get()
        };
        assert_eq!(calls(CLIENT_OTHER, "2xx"), 1);
        assert_eq!(calls("radiodroid2", "2xx"), 1);
        assert_eq!(calls("radiodroid2", "4xx"), 1);
        assert_eq!(calls(CLIENT_BROWSER, "2xx"), 1);
        assert_eq!(calls(CLIENT_NONE, "5xx"), 1);
        let versions = |client: &str, version: &str| {
            registry.api_client_versions.with_label_values(&[client, version]).get()
        };
        assert_eq!(versions("radiodroid2", CLIENT_OTHER), 1);
        assert_eq!(versions("radiodroid2", "0.86"), 1);
    }
}
