// src/client/ui/handlers/state.rs

use std::env;

pub struct AppState {
    pub is_saved: bool,
    pub current_dir: String,
    pub total_count: usize,
    pub current_position: usize,
}

impl AppState {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let current_dir = env::current_dir()?
            .to_string_lossy()
            .to_string();
        Ok(AppState {
            is_saved: false,
            current_dir,
            total_count: 0,
            current_position: 0,
        })
    }

    pub fn update_total_count(&mut self, total_count: usize) {
        self.total_count = total_count;
    }

    pub fn update_current_position(&mut self, current_position: usize) {
        self.current_position = current_position;
    }
}
