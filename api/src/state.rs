use crate::config::Config;
use crate::db::Db;
use crate::graph::GraphClient;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: Arc<Db>,
    pub graph: GraphClient,
}
