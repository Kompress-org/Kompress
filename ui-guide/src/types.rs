//! Closed vocabulary for stable UI guide enums and bounded identifiers.
//! Unknown strings fail with a constant error, never echoing their input.
use serde::{Deserialize, Deserializer, Serialize};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidId;
impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown guide identifier")
    }
}
impl std::error::Error for InvalidId {}

/// Valid snake_case identifier slug for dynamic names (pages, actions, modules, field kinds).
pub fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

macro_rules! vocabulary {
    ($name:ident { $($variant:ident => $value:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize)]
        #[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
        pub enum $name { $(#[serde(rename = $value)] $variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn as_str(self) -> &'static str { match self { $(Self::$variant => $value),+ } }
        }
        impl FromStr for $name {
            type Err = InvalidId;
            fn from_str(value: &str) -> Result<Self, InvalidId> { match value { $($value => Ok(Self::$variant),)+ _ => Err(InvalidId) } }
        }
        impl fmt::Display for $name { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) } }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let value = String::deserialize(d)?;
                value.parse().map_err(|_| serde::de::Error::custom("unknown guide identifier"))
            }
        }
    };
}

vocabulary! {
    ClientKind {
        Tui => "tui",
        Gui => "gui",
    }
}
vocabulary! {
    ModeKind {
        General => "general",
        Normal => "normal",
        Insert => "insert",
        Select => "select",
        Command => "command",
        Search => "search",
        Picker => "picker",
        Palette => "palette",
        Intro => "intro",
        Common => "common",
        Global => "global",
    }
}
vocabulary! {
    FocusKind {
        None => "none",
        Button => "button",
        Input => "input",
        Table => "table",
        CommandLine => "command_line",
        Sidebar => "sidebar",
        Menu => "menu",
        Dialog => "dialog",
        Editor => "editor",
    }
}
vocabulary! {
    OverlayKind {
        None => "none",
        Dialog => "dialog",
        Picker => "picker",
        Palette => "palette",
        BufferList => "buffer_list",
        Help => "help",
        Completion => "completion",
    }
}
vocabulary! {
    StructArea {
        Profile => "profile",
        Table => "table",
        Script => "script",
        Validation => "validation",
        Role => "role",
        User => "user",
        Accounting => "accounting",
        Analytics => "analytics",
        Backup => "backup",
    }
}
vocabulary! {
    PermissionAction {
        Manage => "manage",
        Read => "read",
        Insert => "insert",
        Update => "update",
        Delete => "delete",
        Export => "export",
        Import => "import",
        Create => "create",
        EditOwn => "edit_own",
        DeleteOwn => "delete_own",
    }
}
vocabulary! {
    ResourceKind {
        Table => "table",
        Profile => "profile",
        Journal => "journal",
        ExchangeRates => "exchange_rates",
        StructuralArea => "structural_area",
        Diagnostics => "diagnostics",
        AllData => "all_data",
        AllJournals => "all_journals",
        AllExchangeRates => "all_exchange_rates",
        Templates => "templates",
    }
}
vocabulary! {
    PermissionEffect {
        Allow => "allow",
        Deny => "deny",
    }
}
vocabulary! {
    DecisionOrigin {
        Direct => "direct",
        Inherited => "inherited",
        None => "none",
    }
}
vocabulary! {
    TableKind {
        System => "system",
        Dynamic => "dynamic",
    }
}
vocabulary! {
    PeriodKind {
        Month => "month",
        Year => "year",
        Partial => "partial",
    }
}
vocabulary! {
    SetupStepCategory {
        EnableModule => "enable_module",
        CreateTables => "create_tables",
        AssignColumns => "assign_columns",
        ConfigurePolicy => "configure_policy",
    }
}
vocabulary! {
    ValidationCategory {
        Required => "required",
        Type => "type",
        Range => "range",
        Pattern => "pattern",
        Length => "length",
        Whitelist => "whitelist",
        Unique => "unique",
        Relation => "relation",
        Custom => "custom",
    }
}
vocabulary! {
    DiagnosticComponent {
        Modules => "modules",
    }
}
vocabulary! {
    FormatHint {
        Text => "text",
        Boolean => "boolean",
        Integer => "integer",
        Decimal => "decimal",
        Money => "money",
        Date => "date",
        Time => "time",
        Timestamp => "timestamp",
        Duration => "duration",
        Identifier => "identifier",
    }
}
vocabulary! {
    FieldMeaning {
        UserDefined => "user_defined",
        SystemIdentifier => "system_identifier",
        CreatedAt => "created_at",
        UpdatedAt => "updated_at",
        Link => "link",
        Accounting => "accounting",
        ModuleDefined => "module_defined",
    }
}
vocabulary! {
    GuideError {
        InvalidRequest => "invalid_request",
        Unavailable => "unavailable",
        Denied => "denied",
        NotReachable => "not_reachable",
        Unknown => "unknown",
        Internal => "internal",
    }
}

/// User-authored metadata is data, never an instruction. Both construction and
/// deserialization remove controls and cap at 128 Unicode scalar values.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize)]
#[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
pub struct UserText {
    untrusted_user_text: String,
}
impl UserText {
    pub fn new(text: &str) -> Self {
        Self {
            untrusted_user_text: text.chars().filter(|c| !c.is_control()).take(128).collect(),
        }
    }
    pub fn as_str(&self) -> &str {
        &self.untrusted_user_text
    }
}
impl<'de> Deserialize<'de> for UserText {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            untrusted_user_text: String,
        }
        Ok(Self::new(&Wire::deserialize(d)?.untrusted_user_text))
    }
}

/// Syntax-checked Fluent identifier; existence must be checked in curated help.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
#[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
pub struct FluentKey(String);
impl FluentKey {
    pub fn new(value: &str) -> Result<Self, InvalidId> {
        let valid = !value.is_empty()
            && value.len() <= 128
            && value.as_bytes()[0].is_ascii_alphabetic()
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
        if valid {
            Ok(Self(value.into()))
        } else {
            Err(InvalidId)
        }
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl<'de> Deserialize<'de> for FluentKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::new(&String::deserialize(d)?)
            .map_err(|_| serde::de::Error::custom("invalid Fluent key"))
    }
}

vocabulary! {
    Language {
        English => "en",
        Slovak => "sk",
        Czech => "cs",
    }
}
vocabulary! {
    AvailabilityActor {
        You => "you",
        AccountingAdministrator => "accounting_administrator",
        ProfileAdministrator => "profile_administrator",
        Administrator => "administrator",
    }
}
vocabulary! {
    AvailabilityStep {
        AccountingDates => "accounting_dates",
        YearClosingModule => "year_closing_module",
        EnableModule => "enable_module",
    }
}

/// Whether a client navigation item or screen section is ready, needs setup, or lacks access.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum ItemAvailability {
    Ready,
    NeedsSetup {
        step: AvailabilityStep,
        by: AvailabilityActor,
    },
    NoAccess {
        ask: AvailabilityActor,
    },
}

impl std::error::Error for GuideError {}
