use crate::proto::api::accounting_client::AccountingClient;

pub async fn run_client() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = AccountingClient::connect("http://[::1]:50051").await?;
    // Client implementation
    Ok(())
}
