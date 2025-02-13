use crate::server::run_server;
use crate::client::run_client;
use sqlx::PgPool;

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Set up local PostgreSQL connection
    let db_pool = PgPool::connect("postgres://user:password@localhost/multieko2").await?;

    // Run the server in the background
    let server_handle = tokio::spawn(async move {
        run_server(db_pool).await.unwrap();
    });

    // Run the client
    run_client("http://[::1]:50051".to_string()).await?;

    // Wait for the server to finish (it won't, but this keeps the app running)
    server_handle.await?;

    Ok(())
}
