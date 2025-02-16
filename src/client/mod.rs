// src/client/mod.rs
use ratatui::{
    backend::CrosstermBackend,
    widgets::{Block, Borders, Paragraph},
    layout::{Layout, Constraint, Direction},
    Terminal,
    style::{Style, Color},
    Frame,
};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::io;
use crate::proto::multieko2::{
    AdresarRequest,
    adresar_client::AdresarClient,
};

pub async fn run_client() -> Result<(), Box<dyn std::error::Error>> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut client = AdresarClient::connect("http://[::1]:50051").await?;

    let mut firma = String::new();
    let mut kz = String::new();
    let mut drc = String::new();
    let mut ulica = String::new();
    let mut psc = String::new();
    let mut mesto = String::new();
    let mut stat = String::new();
    let mut banka = String::new();
    let mut ucet = String::new();
    let mut skladm = String::new();
    let mut ico = String::new();
    let mut kontakt = String::new();
    let mut telefon = String::new();
    let mut skladu = String::new();
    let mut fax = String::new();

    let mut current_field = 0;
    let fields = vec!["Firma", "KZ", "DRC", "Ulica", "PSC", "Mesto", "Stat", "Banka", "Ucet", "Skladm", "ICO", "Kontakt", "Telefon", "Skladu", "Fax"];

    loop {
        terminal.draw(|f| {
            ui(f, &fields, &mut current_field, &[
                &firma, &kz, &drc, &ulica, &psc, &mesto, &stat, &banka, &ucet, &skladm, &ico, &kontakt, &telefon, &skladu, &fax,
            ]);
        })?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char(c) => {
                    match current_field {
                        0 => firma.push(c),
                        1 => kz.push(c),
                        2 => drc.push(c),
                        3 => ulica.push(c),
                        4 => psc.push(c),
                        5 => mesto.push(c),
                        6 => stat.push(c),
                        7 => banka.push(c),
                        8 => ucet.push(c),
                        9 => skladm.push(c),
                        10 => ico.push(c),
                        11 => kontakt.push(c),
                        12 => telefon.push(c),
                        13 => skladu.push(c),
                        14 => fax.push(c),
                        _ => (),
                    }
                }
                KeyCode::Backspace => {
                    match current_field {
                        0 => firma.pop(),
                        1 => kz.pop(),
                        2 => drc.pop(),
                        3 => ulica.pop(),
                        4 => psc.pop(),
                        5 => mesto.pop(),
                        6 => stat.pop(),
                        7 => banka.pop(),
                        8 => ucet.pop(),
                        9 => skladm.pop(),
                        10 => ico.pop(),
                        11 => kontakt.pop(),
                        12 => telefon.pop(),
                        13 => skladu.pop(),
                        14 => fax.pop(),
                        _ => None,
                    };
                }
                KeyCode::Down => {
                    if current_field < fields.len() - 1 {
                        current_field += 1;
                    }
                }
                KeyCode::Up => {
                    if current_field > 0 {
                        current_field -= 1;
                    }
                }
                KeyCode::Enter => {
                    if current_field == fields.len() - 1 {
                        break;
                    } else {
                        current_field += 1;
                    }
                }
                _ => {}
            }
        }
    }

    // Cleanup terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    let request = tonic::Request::new(AdresarRequest {
        firma,
        kz,
        drc,
        ulica,
        psc,
        mesto,
        stat,
        banka,
        ucet,
        skladm,
        ico,
        kontakt,
        telefon,
        skladu,
        fax,
    });

    let response = client.create_adresar(request).await?;
    println!("Adresar created: {:?}", response.into_inner());

    Ok(())
}

fn ui(
    f: &mut Frame,
    fields: &[&str],
    current_field: &mut usize,
    inputs: &[&String],
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints::<&[Constraint]>(
            &fields
                .iter()
                .map(|_| Constraint::Length(3))
                .collect::<Vec<Constraint>>(),
        )
        .split(f.area());

    for (i, field) in fields.iter().enumerate() {
        let input = inputs[i].clone();
        let paragraph = Paragraph::new(input)
            .block(Block::default().borders(Borders::ALL).title(*field))
            .style(if i == *current_field {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            });

        f.render_widget(paragraph, chunks[i]);
    }
}
