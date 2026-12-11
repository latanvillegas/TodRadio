use std::time::Duration;
use clap::{Parser, Args, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CacheType {
    None,
    BuiltIn,
    Redis,
    Memcached,
}

impl From<CacheType> for String {
    fn from(c: CacheType) -> Self {
        match c {
            CacheType::None => String::from("none"),
            CacheType::BuiltIn => String::from("builtin"),
            CacheType::Redis => String::from("redis"),
            CacheType::Memcached => String::from("memcached"),
        }
    }
}

#[derive(Parser, Debug, Clone)]
#[command(version, about = "HTTP Rest API for radiobrowser", author = "segler_alex@web.de")]
pub struct CliArgs {
    /// Path to config file
    #[arg(short = 'f', long, env = "CONFIG_FILE", default_value = "/etc/radiobrowser/config.toml")]
    pub config_file: String,

    #[command(subcommand)]
    pub command: Option<Commands>,
    
    #[clap(flatten)]
    pub config_options: ConfigOptions,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// CLI commands
    Cli {
        #[command(subcommand)]
        subcommand: CliSubcommands,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum CliSubcommands {
    /// Reset the station history
    ResetHistory,
    
    /// Remove duplicated steps in the station history
    CleanHistory,
    
    /// Do a database migration if necessary
    Migrate,

    /// Only server API
    API,

    /// Only do cleanup jobs
    CleanUpWorker,

    /// Create a manual backup of all stations
    Backup {
        /// Directory to store the backup file
        #[arg(short, long)]
        dir: Option<String>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct ConfigOptions {
    /// Path to log dir
    #[arg(short = 'l', long, env = "LOG_DIR", default_value = ".")]
    pub log_dir: String,

    /// Path to csv file for language replacement
    #[arg(long, env = "REPLACE_LANGUAGE_FILE", default_value = "language-replace.csv")]
    pub replace_language_file: String,

    /// Path to csv file for tag replacement
    #[arg(long, env = "REPLACE_TAG_FILE", default_value = "tag-replace.csv")]
    pub replace_tag_file: String,

    /// Path to csv file for state replacement
    #[arg(long, env = "REPLACE_STATE_FILE", default_value = "state-replace.csv")]
    pub replace_state_file: String,

    /// Path to csv file for language to code mapping
    #[arg(long, env = "LANGUAGE_TO_CODE_FILE", default_value = "language-to-code.csv")]
    pub language_to_code_file: String,

    /// Path to csv file for country subdivision code mapping
    #[arg(long, env = "ISO_3166_2_FILE", default_value = "iso_3166_2.csv")]
    pub iso_3166_2_list: String,

    /// Path to csv file to update streams by uuid
    #[arg(long, env = "STREAMS_UPDATE", default_value = "update-stream-by-uuid.json")]
    pub stream_update_list: String,

    /// Path to csv file to delete streams by uuid
    #[arg(long, env = "STREAMS_DELETE", default_value = "delete-stream-by-uuid.csv")]
    pub stream_deletion_list: String,

    /// Log in JSON format
    #[arg(short = 'j', long, env = "LOG_JSON", default_value_t = false)]
    pub log_json: bool,

    /// Database connection url
    #[arg(short = 'd', long, env = "DATABASE_URL", default_value = "mysql://radiouser:password@localhost/radio")]
    pub database: String,

    /// Database connection url
    #[arg(long, env = "DATABASE_READONLY_URL")]
    pub database_readonly: Option<String>,

    /// Listening host ip
    #[arg(long, env = "HOST", default_value = "127.0.0.1")]
    pub listen_host: String,

    /// Full server url that should be used in docs
    #[arg(short = 's', long, env = "SERVER_URL", default_value = "http://localhost")]
    pub server_url: String,

    /// Listening port
    #[arg(short = 'p', long, env = "PORT", default_value_t = 8080)]
    pub listen_port: i32,

    /// Export statistics through a prometheus compatible exporter
    #[arg(short = 'e', long, env = "PROMETHEUS_EXPORTER", default_value_t = true)]
    pub prometheus_exporter: bool,

    /// Prefix for all exported values on /metrics
    #[arg(long, env = "PROMETHEUS_EXPORTER_PREFIX", default_value = "radio_browser")]
    pub prometheus_exporter_prefix: String,

    /// Metrics per client: number of requests after which a name in the User-Agent (or a version of a client) becomes a value of its own, before that it counts as "other"
    #[arg(long, env = "METRICS_CLIENT_MIN_REQUESTS", default_value_t = 100)]
    pub metrics_client_min_requests: u64,

    /// Metrics per client: max number of client names that are values of their own, further names count as "other"
    #[arg(long, env = "METRICS_CLIENTS_MAX", default_value_t = 200)]
    pub metrics_clients_max: usize,

    /// Metrics per client: max number of versions per client that are values of their own, further versions count as "other". 0: versions are not counted
    #[arg(long, env = "METRICS_CLIENT_VERSIONS", default_value_t = 10)]
    pub metrics_client_versions: usize,

    /// Metrics per client: max number of names and versions that are remembered while they have not reached the minimum of requests
    #[arg(long, env = "METRICS_CLIENT_CANDIDATES_MAX", default_value_t = 10000)]
    pub metrics_client_candidates_max: usize,

    /// Metrics per client: interval in which the names and versions that have not reached the minimum of requests are forgotten
    #[arg(long, env = "METRICS_CLIENT_CANDIDATES_INTERVAL", default_value = "1day")]
    pub metrics_client_candidates_interval: String,

    /// Threads of the web server: how many requests are answered at the same time
    #[arg(short = 't', long, env = "THREADS", default_value_t = 1)]
    pub threads: usize,

    /// Address of other radiobrowser server to pull updates from
    #[arg(short = 'm', long, env = "MIRROR", action = clap::ArgAction::Append)]
    pub mirror: Option<Vec<String>>,

    /// List of IP adresses to blacklist from API access
    #[arg(short = 'B', long, env = "API_IP_BLACKLIST", action = clap::ArgAction::Append)]
    pub api_ip_blacklist: Option<Vec<String>>,

    /// Message to be sent to blacklisted IPs
    #[arg(short = 'M', long, env = "API_IP_BLACKLIST_MSG", default_value = "You were blacklisted")]
    pub api_ip_blacklist_message: String,

    /// Update caches at an interval
    #[arg(short = 'u', long, env = "UPDATE_CACHES_INTERVAL", default_value = "2mins")]
    pub update_caches_interval: String,

    /// Pull from mirrors at an interval
    #[arg(short = 'q', long, env = "MIRROR_PULL_INTERVAL", default_value = "5mins")]
    pub mirror_pull_interval: String,

    /// Download / redownload config interval
    #[arg(long, env = "REFRESH_CONFIG_INTERVAL", default_value = "1day")]
    pub refresh_config_interval: String,

    /// Cleanup tasks interval
    #[arg(long, env = "CLEANUP_INTERVAL", default_value = "1hour")]
    pub cleanup_interval: String,

    /// Do not do migrations, exit if migrations needed
    #[arg(long, env = "NO_MIGRATIONS", default_value_t = false)]
    pub no_migrations: bool,

    /// Ignore errors in migrations
    #[arg(short = 'i', long, env = "IGNORE_MIGRATION_ERRORS", default_value_t = false)]
    pub ignore_migration_errors: bool,

    /// Allows downgrade of database if tables were created with newer software version
    #[arg(short = 'a', long, env = "ALLOW_DATABASE_DOWNGRADE", default_value_t = false)]
    pub allow_database_downgrade: bool,

    /// Increases the log level. Can be specified multiple times 0..4
    #[arg(short = 'v', long, env = "LOG_LEVEL", action = clap::ArgAction::Count)]
    pub log_level: u8,

    /// Directory that contains the static files
    #[arg(short = 'g', long, env = "STATIC_FILES_DIR", default_value = "./static/")]
    pub static_files_dir: String,

    /// Source string for database check entries
    #[arg(long, env = "SOURCE")]
    pub source: Option<String>,

    /// Freeform location server string
    #[arg(long, env = "SERVERLOCATION", default_value = "")]
    pub server_location: String,

    /// 2 letter country code for server location
    #[arg(long, env = "SERVERCOUNTRYCODE", default_value = "")]
    pub server_country_code: String,

    /// User agent value for http requests
    #[arg(long, env = "USERAGENT", default_value = "stream-check/0.1")]
    pub useragent: String,

    /// One of none,builtin,redis,memcached
    #[arg(long, env = "CACHETYPE", value_enum, default_value_t = CacheType::None)]
    pub cache_type: CacheType,

    /// URL to access cache server
    #[arg(long, env = "CACHEURL", default_value = "")]
    pub cache_url: String,

    /// Time to life for cache items
    #[arg(long, env = "CACHETTL", default_value = "600secs")]
    pub cache_ttl: String,

    /// Max number of retries for station checks
    #[arg(short = 'r', long, env = "RETRIES", default_value_t = 5)]
    pub retries: u8,

    /// Possible clicks from the same IP. IPs are removed after this timespan
    #[arg(long, env = "CLICK_VALID_TIMEOUT", default_value = "1day")]
    pub click_valid_timeout: String,

    /// A vote counts for this timespan. Voting again renews the vote. 0 = votes never expire
    #[arg(long, env = "VOTE_WINDOW", default_value = "90days")]
    pub vote_window: String,

    /// The local votes of the other servers (pull servers) are fetched at this interval. 0 = never
    #[arg(long, env = "VOTE_FETCH_INTERVAL", default_value = "1day")]
    pub vote_fetch_interval: String,

    /// The local votes of another server are removed if they could not be fetched again for this timespan. 0 = never
    #[arg(long, env = "VOTE_PEER_TIMEOUT", default_value = "7days")]
    pub vote_peer_timeout: String,

    /// Broken streams are removed after this timespan, if they have never worked. Disabled by default
    #[arg(long, env = "BROKEN_STATIONS_NEVER_WORKING_TIMEOUT", default_value = "0secs")]
    pub broken_stations_never_working_timeout: String,

    /// Broken streams are removed after this timespan
    #[arg(long, env = "BROKEN_STATIONS_TIMEOUT", default_value = "5days")]
    pub broken_stations_timeout: String,

    /// Checks are removed after this timespan
    #[arg(long, env = "CHECKS_TIMEOUT", default_value = "5days")]
    pub checks_timeout: String,

    /// Clicks are removed after this timespan
    #[arg(long, env = "CLICKS_TIMEOUT", default_value = "5days")]
    pub clicks_timeout: String,

    /// Unused streaming servers are removed after this timespan
    #[arg(long, env = "UNUSED_STREAMING_SERVER_TIMEOUT", default_value = "1day")]
    pub unused_streaming_server_timeout: String,

    /// Max recursive link check depth
    #[arg(long, env = "MAX_DEPTH", default_value_t = 5)]
    pub max_depth: u8,

    /// Max size in bytes of url and log of a check step, longer ones are cut
    #[arg(long, env = "CHECK_STEP_LOG_MAX_SIZE", default_value_t = 16384)]
    pub check_step_log_max_size: usize,

    /// TCP connect/read timeout
    #[arg(long, env = "TCP_TIMEOUT", default_value = "10secs")]
    pub tcp_timeout: String,

    /// Database check pauses
    #[arg(long, env = "PAUSE", default_value = "10secs")]
    pub pause: String,

    /// Batch size for station checks
    #[arg(short = 'n', long, env = "STATIONS", default_value_t = 10)]
    pub stations: u32,

    /// Streams checked in parallel
    #[arg(short = 'c', long, env = "CONCURRENCY", default_value_t = 1)]
    pub concurrency: usize,

    /// Chunk size for downloading changes
    #[arg(long, env = "CHUNK_SIZE_CHANGES", default_value_t = 10000)]
    pub chunk_size_changes: u64,

    /// Chunk size for downloading checks
    #[arg(long, env = "CHUNK_SIZE_CHECKS", default_value_t = 10000)]
    pub chunk_size_checks: u64,

    /// Chunk size for downloading clicks
    #[arg(long, env = "CHUNK_SIZE_CLICKS", default_value_t = 10000)]
    pub chunk_size_clicks: u64,

    /// Chunk size for duplicates search
    #[arg(long, env = "CHUNK_SIZE_DUPLICATES", default_value_t = 100)]
    pub chunk_size_duplicates: u64,

    /// Keep only last x station history items
    #[arg(long, env = "MAX_STATION_HISTORY", default_value_t = 10)]
    pub max_station_history: u64,

    /// Delete broken stations according to rules
    #[arg(short = 'x', long, env = "DELETE", default_value_t = false)]
    pub delete: bool,

    /// Maximum stations that have the same url
    #[arg(long, env = "MAX_DUPLICATES", default_value_t = 0)]
    pub max_duplicates: usize,

    /// Minimum (width or height) of favicons extracted
    #[arg(long, env = "FAVICON_SIZE_MIN", default_value_t = 32)]
    pub favicon_size_min: usize,

    /// Maximum (width or height) of favicons extracted
    #[arg(long, env = "FAVICON_SIZE_MAX", default_value_t = 256)]
    pub favicon_size_max: usize,

    /// Optimum size of favicons extracted
    #[arg(long, env = "FAVICON_SIZE_OPTIMUM", default_value_t = 128)]
    pub favicon_size_optimum: usize,

    /// Enable station checks
    #[arg(long, env = "ENABLE_CHECK", default_value_t = false)]
    pub enable_check: bool,

    /// Enable cyclical recheck of stations
    #[arg(long, env = "ENABLE_RECHECK_STATIONS", default_value_t = false, action = clap::ArgAction::Set)]
    pub recheck_stations: bool,

    /// Database check pauses
    #[arg(long, env = "RECHECK_INTERVAL", default_value = "7days")]
    pub recheck_interval: String,

    /// Enable checking homepage for new icon
    #[arg(long, env = "ENABLE_EXTRACT_FAVICON", default_value_t = false)]
    pub enable_extract_favicon: bool,

    /// Recheck existing favicons
    #[arg(long, env = "RECHECK_EXISTING_FAVICON", default_value_t = false)]
    pub recheck_existing_favicon: bool,

    /// Enable server checks
    #[arg(long, env = "ENABLE_SERVER_CHECK", default_value_t = false)]
    pub server_info_check: bool,

    /// Chunk size for server check
    #[arg(long, env = "ENABLE_SERVER_CHECK_CHUNKSIZE", default_value_t = 100)]
    pub server_info_check_chunksize: u32,

    /// Directory for backups
    #[arg(long, env = "BACKUP_DIR", default_value = "/var/backups/radiobrowser")]
    pub backup_dir: String,

    /// Max age of the youngest backup before creating a new one
    #[arg(long, env = "BACKUP_MAX_AGE", default_value = "1day")]
    pub backup_max_age: String,

    /// Max count of backups before deleting oldest ones
    #[arg(long, env = "BACKUP_KEEP_COUNT", default_value_t = 10)]
    pub backup_keep_count: usize,

    /// Default number of entries to return in an API request
    #[arg(long, env = "API_DEFAULT_LIMIT", default_value_t = 1000)]
    pub api_default_limit: u64,

    /// Absolute limit of entries to return in an API request, even if client wants more
    #[arg(long, env = "API_MAX_LIMIT", default_value_t = 100000)]
    pub api_max_limit: u64,
    
    /// Enable syncing of click information when pulling from other RadioBrowser servers
    #[arg(long, env = "ENABLE_CLICK_SYNC", default_value_t = true, action = clap::ArgAction::Set)]
    pub enable_click_sync: bool,

    /// Enable syncing of check information when pulling from other RadioBrowser servers
    #[arg(long, env = "ENABLE_CHECK_SYNC", default_value_t = true, action = clap::ArgAction::Set)]
    pub enable_check_sync: bool,

    /// Max size in bytes of an answer that is stored in the cache (axum), bigger answers are never cached
    #[arg(long, env = "CACHE_MAX_SIZE", default_value_t = 1048576)]
    pub cache_max_size: usize,

    /// Max number of station lists that are read from the database and sent at the same time (axum), further requests wait
    #[arg(long, env = "API_MAX_PARALLEL_STREAMS", default_value_t = 16)]
    pub api_max_parallel_streams: usize,

    /// Number of proxies in front of this server that write the header X-Forwarded-For and are trusted. 0 = the header is ignored, the address of the connection is the client
    #[arg(long, env = "TRUSTED_PROXIES", default_value_t = 1)]
    pub trusted_proxies: usize,

    /// Directory for the files of the complete station list (axum). Empty: no files are written
    #[arg(long, env = "LIST_FILES_DIR", default_value = "")]
    pub list_files_dir: String,

    /// Interval in which the files of the complete station list are written again
    #[arg(long, env = "LIST_FILES_INTERVAL", default_value = "10mins")]
    pub list_files_interval: String,

    /// Output formats of the files of the complete station list, split by comma
    #[arg(long, env = "LIST_FILES_FORMATS", default_value = "json")]
    pub list_files_formats: String,

    /// Max character length of a tag
    #[arg(long, env = "MAX_LEN_TAG", default_value_t = 40)]
    pub max_cache_item_len: usize,

    /// Max character length of url, homepage and favicon of added stations
    #[arg(long, env = "MAX_URL_LEN", default_value_t = 1000)]
    pub max_url_len: usize,
}

#[derive(Debug, Clone)]
pub enum ConfigSubCommand {
    None,
    API,
    CleanUpWorker,
    Migrate,
    ResetHistory,
    CleanHistory,
    ManualBackup(String), // String contains the output directory path
}

#[derive(Debug, Clone)]
pub struct Config {
    pub allow_database_downgrade: bool,
    pub broken_stations_never_working_timeout: Duration,
    pub broken_stations_timeout: Duration,
    pub check_stations: u32,
    pub checks_timeout: Duration,
    pub click_valid_timeout: Duration,
    pub clicks_timeout: Duration,
    pub max_station_history: u64,
    pub unused_streaming_server_timeout: Duration,
    pub backup_dir: String,
    pub backup_max_age: Duration,
    pub backup_keep_count: usize,
    pub concurrency: usize,
    pub connection_string: String,
    pub connection_readonly_string: Option<String>,
    pub delete: bool,
    pub enable_check: bool,
    pub no_migrations: bool,
    pub ignore_migration_errors: bool,
    pub listen_host: String,
    pub listen_port: i32,
    pub log_dir: String,
    pub log_level: usize,
    pub log_json: bool,
    pub max_depth: u8,
    pub check_step_log_max_size: usize,
    pub mirror_pull_interval: Duration,
    pub pause: Duration,
    pub prometheus_exporter_prefix: String,
    pub prometheus_exporter: bool,
    pub retries: u8,
    pub server_url: String,
    pub servers_pull: Vec<String>,
    pub source: String,
    pub server_location: String,
    pub server_country_code: String,
    pub static_files_dir: String,
    pub tcp_timeout: Duration,
    pub threads: usize,
    pub update_caches_interval: Duration,
    pub useragent: String,
    pub cache_type: CacheType,
    pub cache_url: String,
    pub cache_ttl: Duration,
    pub chunk_size_changes: u64,
    pub chunk_size_checks: u64,
    pub chunk_size_clicks: u64,
    pub chunk_size_duplicates: u64,
    pub max_duplicates: usize,
    pub check_servers: bool,
    pub check_servers_chunksize: u32,
    pub language_replace_filepath: String,
    pub language_to_code_filepath: String,
    pub iso_3166_2_filepath: String,
    pub streams_to_update_filepath: String,
    pub streams_to_delete_filepath: String,
    pub tag_replace_filepath: String,
    pub state_replace_filepath: String,
    pub enable_extract_favicon: bool,
    pub recheck_existing_favicon: bool,
    pub favicon_size_min: usize,
    pub favicon_size_max: usize,
    pub favicon_size_optimum: usize,
    pub refresh_config_interval: Duration,
    pub cleanup_interval: Duration,
    pub api_default_limit: u64,
    pub api_max_limit: u64,
    pub enable_click_sync: bool,
    pub enable_check_sync: bool,
    pub recheck_stations: bool,
    pub recheck_interval: Duration,
    pub sub_command: ConfigSubCommand,
    pub api_ip_blacklist: Vec<String>,
    pub api_ip_blacklist_message: String,
    pub max_cache_item_len: usize,
    pub max_url_len: usize,
    pub cache_max_size: usize,
    pub api_max_parallel_streams: usize,
    pub trusted_proxies: usize,
    pub vote_window: Duration,
    pub vote_fetch_interval: Duration,
    pub vote_peer_timeout: Duration,
    pub list_files_dir: String,
    pub list_files_interval: Duration,
    pub list_files_formats: String,
    pub metrics_client_min_requests: u64,
    pub metrics_clients_max: usize,
    pub metrics_client_versions: usize,
    pub metrics_client_candidates_max: usize,
    pub metrics_client_candidates_interval: Duration,
}

impl Config {
    /// Limits for the values of the labels of the metrics per client
    pub fn metrics_client_limits(&self) -> crate::prometheus_exporter::ClientLimits {
        crate::prometheus_exporter::ClientLimits {
            min_requests: self.metrics_client_min_requests,
            clients_max: self.metrics_clients_max,
            versions_max: self.metrics_client_versions,
            candidates_max: self.metrics_client_candidates_max,
            candidates_interval: self.metrics_client_candidates_interval,
        }
    }
}
