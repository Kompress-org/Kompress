//! Steel reference shorthand and completion rules shared by the frontends.

mod references;
pub use references::{ReferenceContext, SuggestionItem, SuggestionQuery};

pub use common::steel::client_runtime::expand_script_reference_shorthand;
