// src/client/terminal.rs
use crossterm::event::{self, Event};
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, stdout};

pub struct AppTerminal {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
}

impl AppTerminal {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        enable_raw_mode()?;  // Moved before execute!
        let mut stdout = stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self { terminal })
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

    pub fn handle_command(&mut self, command_input: &str, is_saved: &mut bool) -> Result<(bool, String), Box<dyn std::error::Error>> {
        match command_input {
            "w" => {
                // Save the state
                *is_saved = true;
                Ok((false, "State saved.".to_string())) // Do not exit
            }
            "q" => {
                // Quit if saved
                if *is_saved {
                    self.cleanup()?;
                    Ok((true, "Exiting.".to_string())) // Exit
                } else {
                    Ok((false, "No changes saved. Use :q! to force quit.".to_string())) // Do not exit
                }
            }
            "q!" => {
                // Force quit without saving
                self.cleanup()?;
                Ok((true, "Force exiting without saving.".to_string())) // Exit
            }
            "wq" => {
                // Save and quit
                *is_saved = true;
                self.cleanup()?;
                Ok((true, "State saved. Exiting.".to_string())) // Exit
            }
            _ => {
                // Handle other commands here
                Ok((false, format!("Command not recognized: {}", command_input))) // Do not exit
            }
        }
    }
}
