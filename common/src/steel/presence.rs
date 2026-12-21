use crate::proto::kompress::tables_data::ValueState;

/// Only Run permits evaluating the expression or proposing effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DerivationDecision {
    Run,
    Empty,
    Waiting,
    Invalid,
}

/// A missing input must never hide an unresolved or invalid dependency.
pub fn derive_states(inputs: impl IntoIterator<Item = ValueState>) -> DerivationDecision {
    let mut decision = DerivationDecision::Run;
    for input in inputs {
        match input {
            ValueState::Invalid => return DerivationDecision::Invalid,
            ValueState::Waiting => decision = DerivationDecision::Waiting,
            ValueState::Empty if decision == DerivationDecision::Run => {
                decision = DerivationDecision::Empty;
            }
            ValueState::Empty | ValueState::Ready => {}
        }
    }
    decision
}

pub fn derivation_decision(inputs_present: impl IntoIterator<Item = bool>) -> DerivationDecision {
    derive_states(inputs_present.into_iter().map(|present| {
        if present { ValueState::Ready } else { ValueState::Empty }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_presence_decision_requires_every_input() {
        assert_eq!(derivation_decision([]), DerivationDecision::Run);
        assert_eq!(derivation_decision([true, true]), DerivationDecision::Run);
        assert_eq!(
            derivation_decision([true, false]),
            DerivationDecision::Empty
        );
        assert_eq!(derivation_decision([false]), DerivationDecision::Empty);
    }

    #[test]
    fn waiting_survives_empty_and_invalid_is_always_visible() {
        use ValueState::*;
        for inputs in [[Empty, Waiting], [Waiting, Empty], [Ready, Waiting]] {
            assert_eq!(derive_states(inputs), DerivationDecision::Waiting);
        }
        for inputs in [[Waiting, Invalid], [Invalid, Empty], [Invalid, Waiting]] {
            assert_eq!(derive_states(inputs), DerivationDecision::Invalid);
        }
    }
}
