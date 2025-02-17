// src/client/terminal.rs
use crossterm::event::{self, Event};
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, stdout};
use tonic::transport::Channel;
use crate::proto::multieko2::adresar_client::AdresarClient;
use crate::proto::multieko2::AdresarRequest;

pub struct AppTerminal {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    grpc_client: AdresarClient<Channel>, // gRPC client
}

impl AppTerminal {
    pub async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        enable_raw_mode()?;
        let mut stdout = stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;

        // Initialize gRPC client
        let grpc_client = AdresarClient::connect("http://[::1]:50051").await?;

        Ok(Self { terminal, grpc_client })
    }

    pub fn draw<F>(&mut self, f: F) -> Result<(), Box<dyn std::error::Error>>
    where
        F: FnOnce(&mut ratatui::Frame),
    {
        self.terminal.draw(f)?;
        Ok(())
    }

    pub fn read_event(&self) -> Result<Event, Box<dyn std::error::Error>> {
        Ok(event::read()?)
    }

    pub fn cleanup(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        disable_raw_mode()?;
        execute!(self.terminal.backend_mut(), LeaveAlternateScreen)?;
        Ok(())
    }

    pub async fn handle_command(
        &mut self,
        command_input: &str,
        is_saved: &mut bool,
        form_data: &AdresarRequest, // Pass form data here
    ) -> Result<(bool, String), Box<dyn std::error::Error>> {
        match command_input {
            "w" => {
                // Send data to the server
                let request = tonic::Request::new(form_data.clone());
                let response = self.grpc_client.create_adresar(request).await?;

                *is_saved = true;
                Ok((false, format!("State saved. Response: {:?}", response)))
            }
            "q" => {
                if *is_saved {
                    self.cleanup()?;
                    Ok((true, "Exiting.".to_string()))
                } else {
                    Ok((false, "No changes saved. Use :q! to force quit.".to_string()))
                }
            }
            "q!" => {
                self.cleanup()?;
                Ok((true, "Force exiting without saving.".to_string()))
            }
            "wq" => {
                *is_saved = true;
                self.cleanup()?;
                Ok((true, "State saved. Exiting.".to_string()))
            }
            _ => Ok((false, format!("Command not recognized: {}", command_input))),
        }
    }
}
