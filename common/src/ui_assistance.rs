//! Explicit, fallible conversions at the assistance RPC boundary.
use crate::proto::kompress::ui_assistance as p;
use ui_guide::{protocol as g, types as t};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidGuideValue;
impl std::fmt::Display for InvalidGuideValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid guide value")
    }
}
impl std::error::Error for InvalidGuideValue {}

/// A protobuf enum field as it arrives on the wire, before it is parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtoEnum(pub i32);

macro_rules! proto_enum {
    ($ty:ident { $($variant:ident),+ $(,)? }) => {
        impl From<t::$ty> for p::$ty {
            fn from(v: t::$ty) -> Self {
                match v {
                    $(t::$ty::$variant => Self::$variant,)+
                }
            }
        }
        impl TryFrom<p::$ty> for t::$ty {
            type Error = InvalidGuideValue;
            fn try_from(v: p::$ty) -> Result<Self, Self::Error> {
                match v {
                    p::$ty::Unspecified => Err(InvalidGuideValue),
                    $(p::$ty::$variant => Ok(Self::$variant),)+
                }
            }
        }
        impl TryFrom<ProtoEnum> for t::$ty {
            type Error = InvalidGuideValue;
            fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
                p::$ty::try_from(v.0)
                    .map_err(|_| InvalidGuideValue)?
                    .try_into()
            }
        }
    };
}

proto_enum!(StructArea {
    Profile, Table, Script, Validation, Role, User, Accounting, Analytics, Backup
});
proto_enum!(PermissionAction {
    Manage, Read, Insert, Update, Delete, Export, Import, Create, EditOwn, DeleteOwn
});
proto_enum!(ResourceKind {
    Table, Profile, Journal, ExchangeRates, StructuralArea, Diagnostics, AllData, AllJournals,
    AllExchangeRates, Templates
});
proto_enum!(PermissionEffect { Allow, Deny });
proto_enum!(DecisionOrigin { Direct, Inherited, None });
proto_enum!(TableKind { System, Dynamic });
proto_enum!(PeriodKind { Month, Year, Partial });
proto_enum!(SetupStepCategory {
    EnableModule, CreateTables, AssignColumns, ConfigurePolicy
});
proto_enum!(ValidationCategory {
    Required, Type, Range, Pattern, Length, Whitelist, Unique, Relation, Custom
});
proto_enum!(DiagnosticComponent { Modules });
proto_enum!(FormatHint {
    Text, Boolean, Integer, Decimal, Money, Date, Time, Timestamp, Duration, Identifier
});
proto_enum!(FieldMeaning {
    UserDefined, SystemIdentifier, CreatedAt, UpdatedAt, Link, Accounting, ModuleDefined
});

fn wire_slug(value: String) -> Result<String, InvalidGuideValue> {
    if t::is_slug(&value) {
        Ok(value)
    } else {
        Err(InvalidGuideValue)
    }
}

impl From<t::UserText> for p::UserText {
    fn from(v: t::UserText) -> Self {
        Self {
            untrusted_user_text: v.as_str().to_owned(),
        }
    }
}
impl TryFrom<p::UserText> for t::UserText {
    type Error = InvalidGuideValue;
    fn try_from(v: p::UserText) -> Result<Self, Self::Error> {
        Ok(Self::new(&v.untrusted_user_text))
    }
}

impl From<t::FluentKey> for p::FluentKey {
    fn from(v: t::FluentKey) -> Self {
        Self {
            key: v.as_str().to_owned(),
        }
    }
}
impl TryFrom<p::FluentKey> for t::FluentKey {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FluentKey) -> Result<Self, Self::Error> {
        Self::new(&v.key).map_err(|_| InvalidGuideValue)
    }
}

impl From<g::PermissionResource> for p::PermissionResource {
    fn from(v: g::PermissionResource) -> Self {
        Self {
            kind: p::ResourceKind::from(v.kind) as i32,
            table: v.table.map(Into::into),
            area: v.area.map(|a| p::StructArea::from(a) as i32),
        }
    }
}
impl TryFrom<p::PermissionResource> for g::PermissionResource {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PermissionResource) -> Result<Self, Self::Error> {
        let out = Self {
            kind: ProtoEnum(v.kind).try_into()?,
            table: v.table.map(TryInto::try_into).transpose()?,
            area: v.area.map(|a| ProtoEnum(a).try_into()).transpose()?,
        };
        if out.valid() {
            Ok(out)
        } else {
            Err(InvalidGuideValue)
        }
    }
}

impl From<g::VisibleTable> for p::VisibleTable {
    fn from(v: g::VisibleTable) -> Self {
        Self {
            name: Some(v.name.into()),
            kind: p::TableKind::from(v.kind) as i32,
        }
    }
}
impl TryFrom<p::VisibleTable> for g::VisibleTable {
    type Error = InvalidGuideValue;
    fn try_from(v: p::VisibleTable) -> Result<Self, Self::Error> {
        Ok(Self {
            name: v.name.ok_or(InvalidGuideValue)?.try_into()?,
            kind: ProtoEnum(v.kind).try_into()?,
        })
    }
}

impl From<g::Tables> for p::Tables {
    fn from(v: g::Tables) -> Self {
        Self {
            tables: v.tables.into_iter().map(Into::into).collect(),
            truncated: v.truncated,
        }
    }
}
impl TryFrom<p::Tables> for g::Tables {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Tables) -> Result<Self, Self::Error> {
        Ok(Self {
            tables: v
                .tables
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            truncated: v.truncated,
        })
    }
}

impl From<g::Permission> for p::Permission {
    fn from(v: g::Permission) -> Self {
        Self {
            resource: Some(v.resource.into()),
            action: p::PermissionAction::from(v.action) as i32,
            effect: p::PermissionEffect::from(v.effect) as i32,
        }
    }
}
impl TryFrom<p::Permission> for g::Permission {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Permission) -> Result<Self, Self::Error> {
        let permission = Self {
            resource: v.resource.ok_or(InvalidGuideValue)?.try_into()?,
            action: ProtoEnum(v.action).try_into()?,
            effect: ProtoEnum(v.effect).try_into()?,
        };
        if !permission.resource.accepts(permission.action) {
            return Err(InvalidGuideValue);
        }
        Ok(permission)
    }
}

impl From<g::FieldType> for p::FieldType {
    fn from(v: g::FieldType) -> Self {
        Self {
            kind: v.kind,
            precision: v.precision,
        }
    }
}
impl TryFrom<p::FieldType> for g::FieldType {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FieldType) -> Result<Self, Self::Error> {
        Ok(Self {
            kind: wire_slug(v.kind)?,
            precision: v.precision,
        })
    }
}

impl From<g::FieldExplanation> for p::FieldExplanation {
    fn from(v: g::FieldExplanation) -> Self {
        Self {
            field_type: Some(v.field_type.into()),
            required: v.required,
            format_hint: p::FormatHint::from(v.format_hint) as i32,
            meaning: p::FieldMeaning::from(v.meaning) as i32,
            required_by: v.required_by,
        }
    }
}
impl TryFrom<p::FieldExplanation> for g::FieldExplanation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FieldExplanation) -> Result<Self, Self::Error> {
        Ok(Self {
            field_type: v.field_type.ok_or(InvalidGuideValue)?.try_into()?,
            required: v.required,
            required_by: v.required_by,
            format_hint: ProtoEnum(v.format_hint).try_into()?,
            meaning: ProtoEnum(v.meaning).try_into()?,
        })
    }
}

impl From<g::ErrorExplanation> for p::ErrorExplanation {
    fn from(v: g::ErrorExplanation) -> Self {
        Self {
            known: v.known,
            template: v.template,
        }
    }
}
impl TryFrom<p::ErrorExplanation> for g::ErrorExplanation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ErrorExplanation) -> Result<Self, Self::Error> {
        Ok(Self {
            known: v.known,
            template: v.template,
        })
    }
}

impl From<g::HelpEntry> for p::HelpEntry {
    fn from(v: g::HelpEntry) -> Self {
        Self {
            id: v.id,
            title_key: Some(v.title_key.into()),
            text: v.text,
        }
    }
}
impl TryFrom<p::HelpEntry> for g::HelpEntry {
    type Error = InvalidGuideValue;
    fn try_from(v: p::HelpEntry) -> Result<Self, Self::Error> {
        Ok(Self {
            id: wire_slug(v.id)?,
            title_key: v.title_key.ok_or(InvalidGuideValue)?.try_into()?,
            text: v.text,
        })
    }
}

impl From<g::HelpResults> for p::HelpResults {
    fn from(v: g::HelpResults) -> Self {
        Self {
            entries: v.entries.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::HelpResults> for g::HelpResults {
    type Error = InvalidGuideValue;
    fn try_from(v: p::HelpResults) -> Result<Self, Self::Error> {
        Ok(Self {
            entries: v
                .entries
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::Permissions> for p::Permissions {
    fn from(v: g::Permissions) -> Self {
        Self {
            rules: v.rules.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::Permissions> for g::Permissions {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Permissions) -> Result<Self, Self::Error> {
        Ok(Self {
            rules: v
                .rules
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::AccountingPeriod> for p::AccountingPeriod {
    fn from(v: g::AccountingPeriod) -> Self {
        Self {
            kind: p::PeriodKind::from(v.kind) as i32,
            start: v.start,
            end: v.end,
            open: v.open,
            predecessor_closed: v.predecessor_closed,
        }
    }
}
impl TryFrom<p::AccountingPeriod> for g::AccountingPeriod {
    type Error = InvalidGuideValue;
    fn try_from(v: p::AccountingPeriod) -> Result<Self, Self::Error> {
        Ok(Self {
            kind: ProtoEnum(v.kind).try_into()?,
            start: v.start,
            end: v.end,
            open: v.open,
            predecessor_closed: v.predecessor_closed,
        })
    }
}

impl From<g::AccountingState> for p::AccountingState {
    fn from(v: g::AccountingState) -> Self {
        Self {
            periods: v.periods.into_iter().map(Into::into).collect(),
            profile_approved: v.profile_approved,
        }
    }
}
impl TryFrom<p::AccountingState> for g::AccountingState {
    type Error = InvalidGuideValue;
    fn try_from(v: p::AccountingState) -> Result<Self, Self::Error> {
        Ok(Self {
            periods: v
                .periods
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            profile_approved: v.profile_approved,
        })
    }
}

impl From<g::ModuleState> for p::ModuleState {
    fn from(v: g::ModuleState) -> Self {
        Self {
            module: v.module,
            enabled: v.enabled,
            missing_setup: v
                .missing_setup
                .into_iter()
                .map(|s| p::SetupStepCategory::from(s) as i32)
                .collect(),
        }
    }
}
impl TryFrom<p::ModuleState> for g::ModuleState {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ModuleState) -> Result<Self, Self::Error> {
        Ok(Self {
            module: wire_slug(v.module)?,
            enabled: v.enabled,
            missing_setup: v
                .missing_setup
                .into_iter()
                .map(|s| ProtoEnum(s).try_into())
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::Modules> for p::Modules {
    fn from(v: g::Modules) -> Self {
        Self {
            modules: v.modules.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::Modules> for g::Modules {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Modules) -> Result<Self, Self::Error> {
        Ok(Self {
            modules: v
                .modules
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::SchemaColumn> for p::SchemaColumn {
    fn from(v: g::SchemaColumn) -> Self {
        Self {
            name: Some(v.name.into()),
            field_type: Some(v.field_type.into()),
            required: v.required,
            hidden: v.hidden,
            required_by: v.required_by,
        }
    }
}
impl TryFrom<p::SchemaColumn> for g::SchemaColumn {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SchemaColumn) -> Result<Self, Self::Error> {
        Ok(Self {
            name: v.name.ok_or(InvalidGuideValue)?.try_into()?,
            field_type: v.field_type.ok_or(InvalidGuideValue)?.try_into()?,
            required: v.required,
            required_by: v.required_by,
            hidden: v.hidden,
        })
    }
}

impl From<g::SchemaLink> for p::SchemaLink {
    fn from(v: g::SchemaLink) -> Self {
        Self {
            column: Some(v.column.into()),
            target_table: Some(v.target_table.into()),
        }
    }
}
impl TryFrom<p::SchemaLink> for g::SchemaLink {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SchemaLink) -> Result<Self, Self::Error> {
        Ok(Self {
            column: v.column.ok_or(InvalidGuideValue)?.try_into()?,
            target_table: v.target_table.ok_or(InvalidGuideValue)?.try_into()?,
        })
    }
}

impl From<g::SchemaIndex> for p::SchemaIndex {
    fn from(v: g::SchemaIndex) -> Self {
        Self {
            columns: v.columns.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::SchemaIndex> for g::SchemaIndex {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SchemaIndex) -> Result<Self, Self::Error> {
        Ok(Self {
            columns: v
                .columns
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::Schema> for p::Schema {
    fn from(v: g::Schema) -> Self {
        Self {
            columns: v.columns.into_iter().map(Into::into).collect(),
            links: v.links.into_iter().map(Into::into).collect(),
            indexes: v.indexes.into_iter().map(Into::into).collect(),
            script_target_columns: v.script_target_columns.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::Schema> for g::Schema {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Schema) -> Result<Self, Self::Error> {
        Ok(Self {
            columns: v
                .columns
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            links: v
                .links
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            indexes: v
                .indexes
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            script_target_columns: v
                .script_target_columns
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::Authority> for p::Authority {
    fn from(v: g::Authority) -> Self {
        Self {
            allowed: v.allowed,
            origin: p::DecisionOrigin::from(v.origin) as i32,
            grantable: v.grantable,
        }
    }
}
impl TryFrom<p::Authority> for g::Authority {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Authority) -> Result<Self, Self::Error> {
        Ok(Self {
            allowed: v.allowed,
            origin: ProtoEnum(v.origin).try_into()?,
            grantable: v.grantable,
        })
    }
}

impl From<g::ValidationRule> for p::ValidationRule {
    fn from(v: g::ValidationRule) -> Self {
        Self {
            column: Some(v.column.into()),
            category: p::ValidationCategory::from(v.category) as i32,
            assigned: v.assigned,
            required: v.required,
            locked: v.locked,
        }
    }
}
impl TryFrom<p::ValidationRule> for g::ValidationRule {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ValidationRule) -> Result<Self, Self::Error> {
        Ok(Self {
            column: v.column.ok_or(InvalidGuideValue)?.try_into()?,
            category: ProtoEnum(v.category).try_into()?,
            assigned: v.assigned,
            required: v.required,
            locked: v.locked,
        })
    }
}

impl From<g::Validation> for p::Validation {
    fn from(v: g::Validation) -> Self {
        Self {
            rules: v.rules.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::Validation> for g::Validation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Validation) -> Result<Self, Self::Error> {
        Ok(Self {
            rules: v
                .rules
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<g::ComponentHealth> for p::ComponentHealth {
    fn from(v: g::ComponentHealth) -> Self {
        Self {
            component: p::DiagnosticComponent::from(v.component) as i32,
            healthy: v.healthy,
        }
    }
}
impl TryFrom<p::ComponentHealth> for g::ComponentHealth {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ComponentHealth) -> Result<Self, Self::Error> {
        Ok(Self {
            component: ProtoEnum(v.component).try_into()?,
            healthy: v.healthy,
        })
    }
}

impl From<g::Diagnostics> for p::Diagnostics {
    fn from(v: g::Diagnostics) -> Self {
        Self {
            components: v.components.into_iter().map(Into::into).collect(),
        }
    }
}
impl TryFrom<p::Diagnostics> for g::Diagnostics {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Diagnostics) -> Result<Self, Self::Error> {
        Ok(Self {
            components: v
                .components
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! check_enum {
        ($ty:ident) => {
            for value in t::$ty::ALL {
                let wire = p::$ty::from(*value);
                assert_eq!(t::$ty::try_from(wire).unwrap(), *value);
                assert_eq!(t::$ty::try_from(ProtoEnum(wire as i32)).unwrap(), *value);
            }
            assert!(t::$ty::try_from(ProtoEnum(0)).is_err());
            assert!(t::$ty::try_from(ProtoEnum(999)).is_err());
        };
    }

    #[test]
    fn enum_round_trips_and_rejects_unspecified() {
        check_enum!(StructArea);
        check_enum!(PermissionAction);
        check_enum!(ResourceKind);
        check_enum!(PermissionEffect);
        check_enum!(DecisionOrigin);
        check_enum!(TableKind);
        check_enum!(PeriodKind);
        check_enum!(SetupStepCategory);
        check_enum!(ValidationCategory);
        check_enum!(DiagnosticComponent);
        check_enum!(FormatHint);
        check_enum!(FieldMeaning);
    }

    #[test]
    fn template_permissions_require_a_matching_resource_on_the_wire() {
        let mut rule = p::Permission {
            resource: Some(p::PermissionResource {
                kind: p::ResourceKind::Templates as i32,
                ..Default::default()
            }),
            action: p::PermissionAction::EditOwn as i32,
            effect: p::PermissionEffect::Allow as i32,
        };
        let permission = g::Permission::try_from(rule.clone()).unwrap();
        assert_eq!(p::Permission::from(permission), rule);
        rule.action = p::PermissionAction::Update as i32;
        assert!(g::Permission::try_from(rule).is_err());
    }

    #[test]
    fn dynamic_slugs_validate_at_wire_boundary() {
        let valid = p::FieldType {
            kind: "currency".into(),
            precision: None,
        };
        assert_eq!(g::FieldType::try_from(valid).unwrap().kind, "currency");

        let invalid = p::FieldType {
            kind: "INVALID-KIND".into(),
            precision: None,
        };
        assert!(g::FieldType::try_from(invalid).is_err());

        let module = p::ModuleState {
            module: "carry_basic".into(),
            enabled: true,
            missing_setup: vec![],
        };
        assert_eq!(g::ModuleState::try_from(module).unwrap().module, "carry_basic");
    }
}
