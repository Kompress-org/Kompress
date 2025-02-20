// src/client/ui/handlers/form.rs
use crate::client::components1::render_form;
use crate::client::colors::Theme;
use ratatui::layout::Rect;
use ratatui::Frame;
pub struct FormState {
    pub id: i64,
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
    pub has_unsaved_changes: bool,
    pub current_cursor_pos: usize,
}
impl FormState {
    pub fn new() -> Self {
        FormState {
            id: 0,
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
            has_unsaved_changes: false,
            current_cursor_pos: 0,
            fields: vec![
                "Firma", "KZ", "DRC", "Ulica", "PSC", "Mesto", "Stat", "Banka",
                "Ucet", "Skladm", "ICO", "Kontakt", "Telefon", "Skladu", "Fax",
            ],
        }
    }
    pub fn render(
        &self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        is_edit_mode: bool,
        total_count: u64,
        current_position: u64,
    ) {
        render_form(
            f,
            area,
            self,
            &self.fields,
            &self.current_field,
            &[
                &self.firma, &self.kz, &self.drc, &self.ulica, &self.psc, &self.mesto, &self.stat, &self.banka,
                &self.ucet, &self.skladm, &self.ico, &self.kontakt, &self.telefon, &self.skladu, &self.fax,
            ],
            &theme,
            is_edit_mode,
            total_count,
            current_position,
        );
    }
    pub fn reset_to_empty(&mut self) {
        self.firma.clear();
        self.kz.clear();
        self.drc.clear();
        self.ulica.clear();
        self.psc.clear();
        self.mesto.clear();
        self.stat.clear();
        self.banka.clear();
        self.ucet.clear();
        self.skladm.clear();
        self.ico.clear();
        self.kontakt.clear();
        self.telefon.clear();
        self.skladu.clear();
        self.fax.clear();
        self.has_unsaved_changes = false;
    }

    pub fn get_current_input(&self) -> &str {
        match self.current_field {
            0 => &self.firma,
            1 => &self.kz,
            2 => &self.drc,
            3 => &self.ulica,
            4 => &self.psc,
            5 => &self.mesto,
            6 => &self.stat,
            7 => &self.banka,
            8 => &self.ucet,
            9 => &self.skladm,
            10 => &self.ico,
            11 => &self.kontakt,
            12 => &self.telefon,
            13 => &self.skladu,
            14 => &self.fax,
            _ => "",
        }
    }

    pub fn get_current_input_mut(&mut self) -> &mut String {
        match self.current_field {
            0 => &mut self.firma,
            1 => &mut self.kz,
            2 => &mut self.drc,
            3 => &mut self.ulica,
            4 => &mut self.psc,
            5 => &mut self.mesto,
            6 => &mut self.stat,
            7 => &mut self.banka,
            8 => &mut self.ucet,
            9 => &mut self.skladm,
            10 => &mut self.ico,
            11 => &mut self.kontakt,
            12 => &mut self.telefon,
            13 => &mut self.skladu,
            14 => &mut self.fax,
            _ => &mut self.firma, // Default to first field
        }
    }
}
