use rmcp::ServiceExt;
use ui_guide::{mcp::GuideMcp, types::ClientKind};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if run().await.is_err() {
        // Never print user input, socket paths, payloads, tokens, or raw errors.
        eprintln!("ui-guide-mcp: unavailable or invalid invocation");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), ()> {
    let mut args = std::env::args().skip(1);
    let client = match args.next().as_deref() {
        None => None,
        Some("--client") => Some(
            args.next()
                .ok_or(())?
                .parse::<ClientKind>()
                .map_err(|_| ())?,
        ),
        Some(_) => return Err(()),
    };
    if args.next().is_some() {
        return Err(());
    }
    let service = GuideMcp {
        socket: None,
        client,
    }
    .serve(rmcp::transport::stdio())
    .await
    .map_err(|_| ())?;
    service.waiting().await.map_err(|_| ())?;
    Ok(())
}
