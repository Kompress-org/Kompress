// src/main.rs
use tonic::transport::Server;
use sqlx::PgPool;
use crate::db;
use crate::server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load .env file
    dotenvy::dotenv().ok();

    // Initialize database
    let db_config = db::DatabaseConfig::from_env();
    let db_pool = db::create_pool(&db_config)
        .await
        .expect("Failed to create database pool");


    // Check database connection
    db::check_connection(&db_pool)
        .await
        .expect("Failed to connect to database");

    // Choose mode based on command line arguments
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("server") => server::run_server(db_pool).await?,
        Some("client") => client::run_client().await?,
        Some("standalone") => standalone::run().await?,
        _ => println!("Usage: [server|client|standalone]"),
    }
    Ok(())
}
