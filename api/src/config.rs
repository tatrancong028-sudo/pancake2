use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub meta_verify_token: String,
    pub meta_app_secret: String,
    pub meta_page_access_token: String,
    pub meta_graph_version: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(8080),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite:./data/pancake.db".into()),
            meta_verify_token: env::var("META_VERIFY_TOKEN").unwrap_or_default(),
            meta_app_secret: env::var("META_APP_SECRET").unwrap_or_default(),
            meta_page_access_token: env::var("META_PAGE_ACCESS_TOKEN").unwrap_or_default(),
            meta_graph_version: env::var("META_GRAPH_VERSION").unwrap_or_else(|_| "v21.0".into()),
        }
    }

    pub fn sqlite_path(&self) -> String {
        self.database_url
            .strip_prefix("sqlite:")
            .unwrap_or(&self.database_url)
            .to_string()
    }
}
