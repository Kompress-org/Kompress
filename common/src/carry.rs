//! Carry rules: what the fields of a new record are filled with when it is
//! opened from the record you are on.
//!
//! A table's rules are grouped by where the new record is opened. Tables and
//! fields are named by the display names people see, so the rules read the
//! same on the server, in both clients and in a blueprint.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::field_type::FieldType;
use crate::proto::kompress::common::Empty;
use crate::proto::kompress::carry_rules as proto;
use crate::proto::kompress::carry_rules::carry_destination::Kind;

/// Where the new record is opened, seen from the record you are on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CarryDestination {
    /// A new record in the same table.
    This,
    /// A new record in `table`, whose `link_column` points back at the record
    /// you are on.
    Child { table: String, link_column: String },
    /// A new record in the table that this record's `link_column` points to.
    Parent { link_column: String },
}

/// What one field of the new record is filled with.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum CarryRule {
    /// The value of `source` on the record you are on.
    Copy { source: String },
    /// The value of `source` with its trailing number raised by one and its
    /// width kept: `2026/0417` becomes `2026/0418`.
    Increment { source: String },
    /// The value last typed into this field, on any record.
    Sticky,
    /// Today's date.
    Today,
    /// Empty, even where a new record would otherwise get a default.
    Clear,
}

/// A rule without its source, for choosing a rule before its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarryRuleKind {
    Copy,
    Increment,
    Sticky,
    Today,
    Clear,
}

/// The rules for one destination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarryTransfer {
    pub destination: CarryDestination,
    /// Destination field -> what it is filled with. A field without a rule
    /// gets what a new record has anyway.
    pub fields: BTreeMap<String, CarryRule>,
}

impl CarryRuleKind {
    pub const ALL: [Self; 5] = [
        Self::Copy,
        Self::Increment,
        Self::Sticky,
        Self::Today,
        Self::Clear,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Increment => "increment",
            Self::Sticky => "sticky",
            Self::Today => "today",
            Self::Clear => "clear",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// What the rule does, phrased for the reader of a completion list.
    pub fn description(self) -> &'static str {
        match self {
            Self::Copy => "the value of the source field",
            Self::Increment => "the source field's value, trailing number raised by one",
            Self::Sticky => "the value you last typed in this field, on any record",
            Self::Today => "today's date, written the way the field displays it",
            Self::Clear => "empty, even where a new record gets a default",
        }
    }

    /// Whether the rule reads a source field.
    pub fn needs_source(self) -> bool {
        matches!(self, Self::Copy | Self::Increment)
    }

    /// Whether this rule makes sense for a field of `field_type`: today only
    /// for a date, a raised number only for text and whole numbers.
    pub fn fits(self, field_type: &FieldType) -> bool {
        match self {
            Self::Today => matches!(field_type, FieldType::Date),
            Self::Increment => matches!(field_type, FieldType::Text) || field_type.is_integer(),
            Self::Copy | Self::Sticky | Self::Clear => true,
        }
    }

    /// The rule of this kind. `source` is kept only by the kinds that read one.
    pub fn rule(self, source: impl Into<String>) -> CarryRule {
        match self {
            Self::Copy => CarryRule::Copy {
                source: source.into(),
            },
            Self::Increment => CarryRule::Increment {
                source: source.into(),
            },
            Self::Sticky => CarryRule::Sticky,
            Self::Today => CarryRule::Today,
            Self::Clear => CarryRule::Clear,
        }
    }
}

impl CarryRule {
    pub fn kind(&self) -> CarryRuleKind {
        match self {
            Self::Copy { .. } => CarryRuleKind::Copy,
            Self::Increment { .. } => CarryRuleKind::Increment,
            Self::Sticky => CarryRuleKind::Sticky,
            Self::Today => CarryRuleKind::Today,
            Self::Clear => CarryRuleKind::Clear,
        }
    }

    /// The field of the record you are on that the rule reads.
    pub fn source(&self) -> Option<&str> {
        match self {
            Self::Copy { source } | Self::Increment { source } => Some(source),
            Self::Sticky | Self::Today | Self::Clear => None,
        }
    }
}

/// Checks what needs no catalog: no name is blank, every destination has at
/// least one field rule, and the destinations are listed in order, each once.
/// Whether the names exist is the server's check.
pub fn validate(transfers: &[CarryTransfer]) -> Result<(), String> {
    let blank = |name: &str| name.trim().is_empty();
    for pair in transfers.windows(2) {
        if pair[0].destination >= pair[1].destination {
            return Err(format!(
                "carry destination {:?} is listed out of order or twice",
                pair[1].destination
            ));
        }
    }
    for transfer in transfers {
        match &transfer.destination {
            CarryDestination::This => {}
            CarryDestination::Child { table, link_column } => {
                if blank(table) || blank(link_column) {
                    return Err("a child carry destination names its table and link column".into());
                }
            }
            CarryDestination::Parent { link_column } => {
                if blank(link_column) {
                    return Err("a parent carry destination names its link column".into());
                }
            }
        }
        if transfer.fields.is_empty() {
            return Err(format!(
                "carry destination {:?} has no field rules",
                transfer.destination
            ));
        }
        for (field, rule) in &transfer.fields {
            if blank(field) {
                return Err("a carry rule names its field".into());
            }
            if rule.source().is_some_and(blank) {
                return Err(format!("carry rule for {field} needs a source field"));
            }
        }
    }
    Ok(())
}

/// Puts transfers in the order [`validate`] expects.
pub fn sort(transfers: &mut [CarryTransfer]) {
    transfers.sort_by(|left, right| left.destination.cmp(&right.destination));
}

impl From<&CarryTransfer> for proto::CarryTransfer {
    fn from(transfer: &CarryTransfer) -> Self {
        let kind = match &transfer.destination {
            CarryDestination::This => Kind::ThisTable(Empty {}),
            CarryDestination::Child { table, link_column } => Kind::Child(proto::CarryChild {
                table_name: table.clone(),
                link_column: link_column.clone(),
            }),
            CarryDestination::Parent { link_column } => Kind::Parent(proto::CarryParent {
                link_column: link_column.clone(),
            }),
        };
        Self {
            destination: Some(proto::CarryDestination { kind: Some(kind) }),
            fields: transfer
                .fields
                .iter()
                .map(|(field, rule)| proto::CarryFieldRule {
                    field: field.clone(),
                    rule: proto::CarryRuleKind::from(rule.kind()) as i32,
                    source: rule.source().unwrap_or_default().to_owned(),
                })
                .collect(),
        }
    }
}

impl From<CarryRuleKind> for proto::CarryRuleKind {
    fn from(kind: CarryRuleKind) -> Self {
        match kind {
            CarryRuleKind::Copy => Self::Copy,
            CarryRuleKind::Increment => Self::Increment,
            CarryRuleKind::Sticky => Self::Sticky,
            CarryRuleKind::Today => Self::Today,
            CarryRuleKind::Clear => Self::Clear,
        }
    }
}

impl TryFrom<proto::CarryTransfer> for CarryTransfer {
    type Error = String;

    fn try_from(transfer: proto::CarryTransfer) -> Result<Self, String> {
        let destination = match transfer.destination.and_then(|destination| destination.kind) {
            Some(Kind::ThisTable(_)) => CarryDestination::This,
            Some(Kind::Child(child)) => CarryDestination::Child {
                table: child.table_name,
                link_column: child.link_column,
            },
            Some(Kind::Parent(parent)) => CarryDestination::Parent {
                link_column: parent.link_column,
            },
            None => return Err("a carry transfer names its destination".into()),
        };
        let mut fields = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for field in transfer.fields {
            let kind = match proto::CarryRuleKind::try_from(field.rule) {
                Ok(proto::CarryRuleKind::Copy) => CarryRuleKind::Copy,
                Ok(proto::CarryRuleKind::Increment) => CarryRuleKind::Increment,
                Ok(proto::CarryRuleKind::Sticky) => CarryRuleKind::Sticky,
                Ok(proto::CarryRuleKind::Today) => CarryRuleKind::Today,
                Ok(proto::CarryRuleKind::Clear) => CarryRuleKind::Clear,
                Ok(proto::CarryRuleKind::Unspecified) | Err(_) => {
                    return Err(format!("carry rule for {} is unknown", field.field));
                }
            };
            if kind.needs_source() == field.source.is_empty() {
                return Err(format!(
                    "carry rule for {} has a source only when it is copy or increment",
                    field.field
                ));
            }
            if !seen.insert(field.field.clone()) {
                return Err(format!("carry rule for {} is given twice", field.field));
            }
            fields.insert(field.field, kind.rule(field.source));
        }
        Ok(Self {
            destination,
            fields,
        })
    }
}

/// A table's carry rules as one user sees them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarryRules {
    /// Rules the superadmin set for everyone.
    pub defaults: Vec<CarryTransfer>,
    /// The user's own rules, which apply instead of the defaults.
    pub mine: Option<MyCarryRules>,
}

/// A user's own rules for one table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyCarryRules {
    /// Empty means the user keeps no rules at all.
    pub transfers: Vec<CarryTransfer>,
    /// The defaults as they were when the user last saved these rules.
    pub seen_defaults: Vec<CarryTransfer>,
}

impl CarryRules {
    /// The rules that fill the user's new records.
    pub fn effective(&self) -> &[CarryTransfer] {
        self.mine.as_ref().map_or(&self.defaults, |mine| &mine.transfers)
    }

    /// Whether the defaults changed after the user last saved their own rules.
    pub fn defaults_changed(&self) -> bool {
        self.mine.as_ref().is_some_and(|mine| mine.seen_defaults != self.defaults)
    }
}

fn transfers_to_proto(transfers: &[CarryTransfer]) -> Vec<proto::CarryTransfer> {
    transfers.iter().map(proto::CarryTransfer::from).collect()
}

fn transfers_from_proto(transfers: Vec<proto::CarryTransfer>) -> Result<Vec<CarryTransfer>, String> {
    transfers.into_iter().map(CarryTransfer::try_from).collect()
}

impl From<&CarryRules> for proto::CarryRules {
    fn from(rules: &CarryRules) -> Self {
        Self {
            defaults: transfers_to_proto(&rules.defaults),
            mine: rules.mine.as_ref().map(|mine| proto::MyCarryRules {
                transfers: transfers_to_proto(&mine.transfers),
                seen_defaults: transfers_to_proto(&mine.seen_defaults),
            }),
        }
    }
}

impl TryFrom<proto::CarryRules> for CarryRules {
    type Error = String;

    fn try_from(rules: proto::CarryRules) -> Result<Self, String> {
        Ok(Self {
            defaults: transfers_from_proto(rules.defaults)?,
            mine: rules
                .mine
                .map(|mine| {
                    Ok::<_, String>(MyCarryRules {
                        transfers: transfers_from_proto(mine.transfers)?,
                        seen_defaults: transfers_from_proto(mine.seen_defaults)?,
                    })
                })
                .transpose()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_type::FieldPrecision;

    fn transfer(destination: CarryDestination, fields: &[(&str, CarryRule)]) -> CarryTransfer {
        CarryTransfer {
            destination,
            fields: fields
                .iter()
                .map(|(field, rule)| (field.to_string(), rule.clone()))
                .collect(),
        }
    }

    #[test]
    fn today_fits_only_dates_and_increment_only_text_and_integers() {
        let precision = FieldPrecision::default();
        assert!(CarryRuleKind::Today.fits(&FieldType::Date));
        assert!(!CarryRuleKind::Today.fits(&FieldType::Text));
        assert!(!CarryRuleKind::Today.fits(&FieldType::Instant(precision)));
        assert!(CarryRuleKind::Increment.fits(&FieldType::Text));
        assert!(CarryRuleKind::Increment.fits(&FieldType::BigInt));
        assert!(!CarryRuleKind::Increment.fits(&FieldType::Money));
        for kind in [CarryRuleKind::Copy, CarryRuleKind::Sticky, CarryRuleKind::Clear] {
            assert!(kind.fits(&FieldType::Link("t".into())));
        }
    }

    #[test]
    fn serde_spells_destinations_and_rules_as_tagged_objects() {
        let value = serde_json::to_value(transfer(
            CarryDestination::Child {
                table: "Lines".into(),
                link_column: "Order".into(),
            },
            &[
                ("Date", CarryRule::Copy { source: "Date".into() }),
                ("Note", CarryRule::Clear),
            ],
        ))
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "destination": {"kind": "child", "table": "Lines", "link_column": "Order"},
                "fields": {"Date": {"rule": "copy", "source": "Date"}, "Note": {"rule": "clear"}},
            })
        );
        assert!(
            serde_json::from_value::<CarryRule>(serde_json::json!({"rule": "copy"})).is_err()
        );
    }

    #[test]
    fn validate_wants_ordered_unique_destinations_with_rules() {
        let this = transfer(CarryDestination::This, &[("A", CarryRule::Today)]);
        let parent = transfer(
            CarryDestination::Parent {
                link_column: "Customer".into(),
            },
            &[("Name", CarryRule::Copy { source: "Name".into() })],
        );
        assert!(validate(&[this.clone(), parent.clone()]).is_ok());
        assert!(validate(&[parent.clone(), this.clone()]).is_err());
        assert!(validate(&[this.clone(), this.clone()]).is_err());
        assert!(validate(&[transfer(CarryDestination::This, &[])]).is_err());
        assert!(
            validate(&[transfer(
                CarryDestination::This,
                &[("A", CarryRule::Increment { source: " ".into() })]
            )])
            .is_err()
        );
        let mut unordered = vec![parent, this];
        sort(&mut unordered);
        assert!(validate(&unordered).is_ok());
    }

    #[test]
    fn proto_round_trip_keeps_rules_and_rejects_stray_sources() {
        let original = transfer(
            CarryDestination::Parent {
                link_column: "Customer".into(),
            },
            &[
                ("Number", CarryRule::Increment { source: "Number".into() }),
                ("Seen", CarryRule::Sticky),
            ],
        );
        let wire = proto::CarryTransfer::from(&original);
        assert_eq!(CarryTransfer::try_from(wire.clone()).unwrap(), original);
        let mut stray = wire;
        stray.fields[1].source = "Number".into();
        assert!(CarryTransfer::try_from(stray).is_err());
    }

    #[test]
    fn own_rules_apply_instead_of_defaults_and_note_changed_defaults() {
        let today = transfer(CarryDestination::This, &[("Date", CarryRule::Today)]);
        let clear = transfer(CarryDestination::This, &[("Date", CarryRule::Clear)]);
        let mut rules = CarryRules { defaults: vec![today.clone()], mine: None };
        assert_eq!(rules.effective(), [today.clone()]);
        assert!(!rules.defaults_changed());

        rules.mine = Some(MyCarryRules { transfers: Vec::new(), seen_defaults: vec![today.clone()] });
        assert!(rules.effective().is_empty());
        assert!(!rules.defaults_changed());

        rules.defaults = vec![clear];
        assert!(rules.defaults_changed());
        let wire = proto::CarryRules::from(&rules);
        assert_eq!(CarryRules::try_from(wire).unwrap(), rules);
    }
}
