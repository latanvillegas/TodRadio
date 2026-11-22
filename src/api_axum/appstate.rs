use crate::{
    api::cache::GenericCache, config::Config, db::MysqlConnection,
    prometheus_exporter::RegistryLinks,
};
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db_readonly: MysqlConnection,
    pub db_readwrite: MysqlConnection,
    pub cache: GenericCache,
    pub registry: RegistryLinks,
    /// Limits the number of station lists that are streamed at the same time
    pub stream_limit: Arc<tokio::sync::Semaphore>,
    /// Files of the complete station list
    pub list_files: super::list_files::ListFiles,
}
