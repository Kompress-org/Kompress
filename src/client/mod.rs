use multieko2::accounting_client::AccountingClient;
use multieko2::{CreateAccountRequest, GetAccountRequest};

pub async fn run_client(server_url: String) -> Result<(), Box<dyn std::error::Error>> {
    let mut client = AccountingClient::connect(server_url).await?;

    // Create an account
    let create_response = client
        .create_account(CreateAccountRequest { name: "John Doe".into() })
        .await?;
    println!("Created account with ID: {}", create_response.into_inner().id);

    // Get an account
    let get_response = client
        .get_account(GetAccountRequest { id: "1".into() })
        .await?;
    let account = get_response.into_inner();
    println!("Account ID: {}, Name: {}", account.id, account.name);

    Ok(())
}
