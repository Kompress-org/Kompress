// src/client/ui/handlers/form.rs

use crate::client::components1::render_form;
use crate::client::colors::Theme;
use ratatui::layout::Rect;
use ratatui::Frame;

pub struct FormState {
    pub firma: String,
    pub kz: String,
    pub drc: String,
    pub ulica: String,
    pub psc: String,
    pub mesto: String,
    pub stat: String,
    pub banka: String,
    pub ucet: String,
    pub skladm: String,
    pub ico: String,
    pub kontakt: String,
    pub telefon: String,
    pub skladu: String,
    pub fax: String,
    pub current_field: usize,
    pub fields: Vec<&'static str>,
}

impl FormState {
    pub fn new() -> Self {
        FormState {
            firma: String::new(),
            kz: String::new(),
            drc: String::new(),
            ulica: String::new(),
            psc: String::new(),
            mesto: String::new(),
            stat: String::new(),
            banka: String::new(),
            ucet: String::new(),
            skladm: String::new(),
            ico: String::new(),
            kontakt: String::new(),
            telefon: String::new(),
            skladu: String::new(),
            fax: String::new(),
            current_field: 0,
            fields: vec![
                "Firma", "KZ", "DRC", "Ulica", "PSC", "Mesto", "Stat", "Banka",
                "Ucet", "Skladm", "ICO", "Kontakt", "Telefon", "Skladu", "Fax",
            ],
        }
    }

    pub fn render(
        &mut self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        is_edit_mode: bool,
        total_count: usize,
        current_position: usize,
    ) {
        render_form(
            f,
            area,
            &self.fields,
            &mut self.current_field,
            &[
                &self.firma, &self.kz, &self.drc, &self.ulica, &self.psc, &self.mesto, &self.stat, &self.banka,
                &self.ucet, &self.skladm, &self.ico, &self.kontakt, &self.telefon, &self.skladu, &self.fax,
            ],
            &theme,
            is_edit_mode,
            total_count as u64,  // Convert to u64 here
            current_position as u64,  // Convert to u64 here
        );
    }
}
