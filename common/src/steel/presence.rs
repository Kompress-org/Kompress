/// Missing inputs suppress derivation, including all of its effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DerivationDecision {
    Run,
    Empty,
}

pub fn derivation_decision(inputs_present: impl IntoIterator<Item = bool>) -> DerivationDecision {
    if inputs_present.into_iter().all(|present| present) {
        DerivationDecision::Run
    } else {
        DerivationDecision::Empty
    }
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
}
