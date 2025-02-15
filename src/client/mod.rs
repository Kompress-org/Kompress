// src/client/mod.rs
use tonic::transport::Channel;
use crate::proto::multieko2::data_processor_client::DataProcessorClient;
use crate::proto::multieko2::DataRequest;

pub async fn run_client() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = DataProcessorClient::connect("http://[::1]:50051").await?;

    let request = tonic::Request::new(DataRequest {
        data: "hello world".to_string(),
    });

    let response = client.process_data(request).await?;

    println!("RESPONSE={:?}", response.into_inner().processed_data);

    Ok(())
}
