//! Catalog content is curated from the UI, never derived from application state.
mod destinations;
mod edges;
mod gui_entries;
mod help;
mod workflows;
use super::*;
pub fn reference(id: DestinationId) -> DestinationRef { DestinationRef { id, table: None } }
fn edge(from: DestinationId, to: DestinationId, client: ClientKind, step: StepKind) -> Edge {
    Edge { from: reference(from), to: reference(to), client, step, instruction: None, then: None, requirement: Requirement::Authenticated }
}
pub fn seed() -> Catalog {
    let destinations = destinations::destinations();
    let edges = edges::edges(&destinations);
    Catalog { destinations, edges, workflows: workflows::workflows() }
}
pub use edges::{tui_anywhere_edges, tui_open_table};
pub use gui_entries::{PALETTE_BUTTON, gui_entry};
pub use help::{help, search_help};

fn button_edge(from: DestinationId, to: DestinationId, instruction: InstructionId) -> Edge {
    Edge { from: reference(from), to: reference(to), client: ClientKind::Tui,
        step: StepKind::Action(ActionId::Select), instruction: Some(instruction), then: None,
        requirement: Requirement::Authenticated }
}
