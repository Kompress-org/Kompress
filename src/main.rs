use clap::{Parser, Subcommand};
use sqlx::PgPool;

#[derive(Parser)]
struct Cli {
    #[clap(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Standalone,
    Server,
    Client { server_url: String },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();

    match args.command {
        Commands::Standalone => {
            standalone::run().await?;
        }
        Commands::Server => {
            let db_pool = PgPool::connect("postgres://user:password@localhost/multieko2").await?;
            server::run_server(db_pool).await?;
        }
        Commands::Client { server_url } => {
            client::run_client(server_url).await?;
        }
    }

    Ok(())
}
