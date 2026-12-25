use steel::steel_vm::engine::Engine;
use steel::steel_vm::register_fn::RegisterFn;

pub fn register(engine: &mut Engine) {
    engine.register_fn("einvoice-counting-factor", |code: String| {
        InvoiceKind::from_code(&code).factor()
    });
}

/// The economic effect of a Peppol document, shared by issued and received rows.
enum InvoiceKind {
    Invoice,
    CreditNote,
    NonTax,
    Correction,
}

impl InvoiceKind {
    fn from_code(code: &str) -> Self {
        match code {
            "81" | "83" | "261" | "381" | "396" | "532" => Self::CreditNote,
            "71" | "386" => Self::NonTax,
            "384" => Self::Correction,
            _ => Self::Invoice,
        }
    }

    fn factor(self) -> isize {
        match self {
            Self::CreditNote => -1,
            Self::NonTax | Self::Correction => 0,
            Self::Invoice => 1,
        }
    }
}
