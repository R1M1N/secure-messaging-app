use std::env;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod api;
mod crypto;
mod mesh;
mod models;
mod storage;

use api::server::create_app_config;
use mesh::p2p::start_p2p_node;
use storage::database::Database;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "secure_messaging=debug,tokio=warn,warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    log::info!("Starting Secure Messaging Backend...");

    // Load environment variables
    dotenv::dotenv().ok();

    // Initialize database
    let database = Database::new("secure_messaging.db").await?;
    log::info!("Database initialized successfully");

    // Initialize P2P node
    let peer_id = start_p2p_node().await?;
    log::info!("P2P node started with peer ID: {}", peer_id);

    // Create HTTP server
    let app_config = create_app_config(database.clone(), peer_id);

    // Start the server
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse::<u16>()?;

    log::info!("Server starting on http://{}:{}", host, port);

    actix_web::HttpServer::new(move || {
        actix_web::App::new()
            .app_data(app_config.clone())
            .wrap(actix_cors::Cors::default()
                .allow_any_origin()
                .allow_any_method()
                .allow_any_header())
    })
    .bind((host.as_str(), port))?
    .run()
    .await?;

    Ok(())
}