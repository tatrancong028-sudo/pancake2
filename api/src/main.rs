mod auth;
mod config;
mod db;
mod error;
mod graph;
mod inbox;
mod models;
mod state;
mod webhook;

use axum::{
    routing::{get, patch, post},
    Router,
};
use config::Config;
use db::Db;
use graph::GraphClient;
use state::AppState;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pancake_api=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env();
    let db = Db::open(&config.sqlite_path()).expect("open database");
    let graph = GraphClient::new(&config);

    let state = AppState {
        config: Arc::new(config.clone()),
        db: Arc::new(db),
        graph,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/webhook", get(webhook::verify).post(webhook::receive))
        .route("/demo/inbound", post(webhook::demo_inbound))
        .route("/auth/login", post(auth::login))
        .route("/auth/me", get(auth::me))
        .route("/agents", get(auth::list_agents))
        .route("/conversations", get(inbox::list_conversations))
        .route("/conversations/{id}", get(inbox::get_conversation))
        .route(
            "/conversations/{id}/messages",
            get(inbox::list_messages).post(inbox::send_reply),
        )
        .route(
            "/conversations/{id}/assign",
            patch(inbox::assign_conversation),
        )
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .expect("invalid HOST/PORT");
    tracing::info!("listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind failed");
    axum::serve(listener, app).await.expect("server failed");
}
