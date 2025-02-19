// src/client/ui/handlers/ui.rs

use crossterm::event::Event;
use crate::client::terminal::AppTerminal;
use crate::client::colors::Theme;
use crate::client::config::Config;
use ratatui::layout::Rect;
use crate::client::ui::handlers::{
    event::EventHandler,
    form::FormState,
    state::AppState,
    render::render_ui
};

pub async fn run_ui() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;
    let mut app_terminal = AppTerminal::new().await?;
    let theme = Theme::dark();

    let mut form_state = FormState::new();
    let mut event_handler = EventHandler::new();
    let mut app_state = AppState::new()?;

    // Fetch the total count of Adresar entries
    let total_count = app_terminal.get_adresar_count().await?;
    app_state.update_total_count(total_count);
    app_state.update_current_position(total_count.saturating_add(1));  // Start in new entry mode
    form_state.reset_to_empty();

    // Load initial data if there are existing entries
    if total_count > 0 {
        let response = app_terminal
            .get_adresar_by_position(total_count)
            .await?;
        update_form_state_from_response(&mut form_state, response);
    }

    loop {
        let total_count = app_terminal.get_adresar_count().await?;
        app_state.update_total_count(total_count);

        app_terminal.draw(|f| {
            render_ui(
                f,
                &mut form_state,
                &theme,
                event_handler.is_edit_mode,
                app_state.total_count,
                app_state.current_position,
                &app_state.current_dir,
                &event_handler.command_input,
                event_handler.command_mode,
                &event_handler.command_message,
            );
        })?;

        let event = app_terminal.read_event()?;
        let (should_exit, message) = event_handler.handle_event(
            event,
            &config,
            &mut app_terminal,
            &mut form_state,
            &mut app_state.is_saved,
            app_state.total_count,
            &mut app_state.current_position,
        ).await?;

        // Handle position changes and update form state
        if !event_handler.is_edit_mode {
            if app_state.current_position > total_count {
                // New entry - reset form
                form_state.reset_to_empty();
                form_state.current_field = 0;
            } else if app_state.current_position >= 1 && app_state.current_position <= total_count {
                // Existing entry - load data
                match app_terminal
                    .get_adresar_by_position(app_state.current_position)
                    .await
                {
                    Ok(response) => {
                        update_form_state_from_response(&mut form_state, response);
                    }
                    Err(e) => {
                        event_handler.command_message =
                            format!("Error loading entry: {}", e);
                    }
                }
            } else {
                // Invalid position - reset to first entry
                app_state.current_position = 1;
            }
        }

        event_handler.command_message = message;
        if should_exit {
            return Ok(());
        }
    }
}

// Helper function to update form state from gRPC response
fn update_form_state_from_response(form_state: &mut FormState, response: crate::proto::multieko2::AdresarResponse) {
    form_state.firma = response.firma;
    form_state.kz = response.kz;
    form_state.drc = response.drc;
    form_state.ulica = response.ulica;
    form_state.psc = response.psc;
    form_state.mesto = response.mesto;
    form_state.stat = response.stat;
    form_state.banka = response.banka;
    form_state.ucet = response.ucet;
    form_state.skladm = response.skladm;
    form_state.ico = response.ico;
    form_state.kontakt = response.kontakt;
    form_state.telefon = response.telefon;
    form_state.skladu = response.skladu;
    form_state.fax = response.fax;

    form_state.current_field = 0;
    form_state.has_unsaved_changes = false;
}
