//! Column types of user tables.
//!
//! A column type is text only at the edges: [`FieldType::parse`] reads it from
//! a request, a stored row or a blueprint, and [`fmt::Display`] writes the
//! canonical spelling back out. Everything in between matches on the enum.
//! The only text inside is the target of a link, which is a user's table name,
//! and the options of an enum ledger, which the user names.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Why a column type spelling was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseFieldTypeErrorKind {
    Unknown,
    /// A precision that is not a plain number such as `3`.
    InvalidPrecision,
    PrecisionOutOfRange,
    /// An argument on a type that takes none, such as `date(3)`.
    UnexpectedArgument,
    MissingLinkTarget,
    /// Enum ledger options that are fewer than two, repeated, empty, or
    /// contain a comma or a parenthesis.
    InvalidEnumOptions,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseFieldTypeError {
    pub kind: ParseFieldTypeErrorKind,
    pub input: String,
}

impl fmt::Display for ParseFieldTypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let input = &self.input;
        match self.kind {
            ParseFieldTypeErrorKind::Unknown => write!(f, "Unknown field type '{input}'"),
            ParseFieldTypeErrorKind::InvalidPrecision => {
                write!(f, "Field type '{input}' has an invalid precision")
            }
            ParseFieldTypeErrorKind::PrecisionOutOfRange => write!(
                f,
                "Field type '{input}' has a precision above {}",
                FieldPrecision::MAX
            ),
            ParseFieldTypeErrorKind::UnexpectedArgument => {
                write!(f, "Field type '{input}' takes no argument")
            }
            ParseFieldTypeErrorKind::MissingLinkTarget => {
                write!(f, "Field type '{input}' names no linked table")
            }
            ParseFieldTypeErrorKind::InvalidEnumOptions => write!(
                f,
                "Field type '{input}' needs at least two different options without commas or parentheses, and `!` only at the end of a final option that is not the first"
            ),
        }
    }
}

impl std::error::Error for ParseFieldTypeError {}

/// Fractional-second digits of a temporal column, 0 to 6 as in PostgreSQL.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct FieldPrecision(u8);

impl FieldPrecision {
    pub const MAX: u8 = 6;
    /// Whole seconds: what a temporal type without a precision has.
    pub const ZERO: Self = Self(0);

    pub const fn new(digits: u8) -> Option<Self> {
        if digits <= Self::MAX {
            Some(Self(digits))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The states of an `enum_ledger` column, in their order. The first is what a
/// row holds while nothing has pushed to it. A state written with `!` at its
/// end is final: a row that reaches it keeps it for good.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
pub struct EnumLedgerOptions {
    names: Vec<String>,
    finals: Vec<String>,
}

impl EnumLedgerOptions {
    /// No options: the type as the column-type catalog names it, like a link
    /// with no table.
    pub const NONE: Self = Self { names: Vec::new(), finals: Vec::new() };

    /// Options as a user wrote them, trimmed. Case is kept. The first one
    /// cannot be final, no row could ever leave it.
    pub fn new<I, S>(options: I) -> Result<Self, ParseFieldTypeErrorKind>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut kept = Vec::<String>::new();
        let mut finals = Vec::new();
        for option in options {
            let written = option.as_ref().trim();
            let marked = written.strip_suffix(FINAL_MARK);
            let option = marked.unwrap_or(written).trim_end();
            if option.is_empty()
                || option.contains([',', '(', ')', FINAL_MARK])
                || option.chars().any(char::is_control)
                || kept.iter().any(|existing| existing == option)
                || marked.is_some() && kept.is_empty()
            {
                return Err(ParseFieldTypeErrorKind::InvalidEnumOptions);
            }
            if marked.is_some() {
                finals.push(option.to_string());
            }
            kept.push(option.to_string());
        }
        if kept.len() < 2 {
            return Err(ParseFieldTypeErrorKind::InvalidEnumOptions);
        }
        Ok(Self { names: kept, finals })
    }

    /// The names of the options, without the mark of a final one.
    pub fn as_slice(&self) -> &[String] {
        &self.names
    }

    /// What the column holds when no row pushes to it.
    pub fn default_option(&self) -> Option<&str> {
        self.names.first().map(String::as_str)
    }

    /// Where `option` stands in the order, if it is one of the options.
    pub fn position(&self, option: &str) -> Option<usize> {
        self.names.iter().position(|known| known == option)
    }

    /// Whether a row that holds `option` keeps it for good.
    pub fn is_final(&self, option: &str) -> bool {
        self.finals.iter().any(|known| known == option)
    }
}

impl fmt::Display for EnumLedgerOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, name) in self.names.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            f.write_str(name)?;
            if self.is_final(name) {
                write!(f, "{FINAL_MARK}")?;
            }
        }
        Ok(())
    }
}

/// Declares the column types one module owns, with their spellings.
macro_rules! module_field_types {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident => $text:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }

            fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

module_field_types! {
    /// Types owned by the accounting module.
    AccountingField {
        /// A user-owned account path, materialized into the ledger hierarchy.
        Account => "account",
        /// Expands into the journal columns of an accounting table.
        Accounting => "accounting",
        /// A grouping key selecting accounts for balance calculations.
        AccountGroup => "account_group",
        /// The debit/credit side of an account-group membership.
        BalanceSide => "account_balance_side",
        /// The financial-statement class of an account: A, P, N or V.
        StatementClass => "account_statement_class",
        AccountCurrency => "account_currency",
        RevaluationMode => "account_revaluation_mode",
        RevaluationAdjustment => "account_revaluation_adjustment",
        RevaluationGain => "account_revaluation_gain",
        RevaluationLoss => "account_revaluation_loss",
        RevaluationPolicy => "account_revaluation_policy",
        RevaluationSource => "account_revaluation_source",
        RevaluationPeriod => "account_revaluation_period",
        PaymentMethod => "accounting_payment_method",
        TableRef => "accounting_table_ref",
        ColumnRef => "accounting_column_ref",
        InventoryAccountRef => "inventory_account_ref",
        InventoryAccountingEffect => "inventory_accounting_effect",
        InventoryRecognitionTrigger => "inventory_recognition_trigger",
        CarryForwardLineKind => "carry_forward_line_kind",
        CarryForwardGroupBy => "carry_forward_group_by",
        CarryForwardTake => "carry_forward_take",
        CarryForwardWhen => "carry_forward_when",
        CarryForwardTargetMode => "carry_forward_target_mode",
        CarryForwardAttribute => "carry_forward_attribute",
        CarryForwardOperator => "carry_forward_operator",
    }
}

module_field_types! {
    /// Types owned by the bank reconciliation module.
    BankReconciliationField {
        Bank => "bank_reconciliation_bank",
        SourceKind => "bank_reconciliation_source_kind",
        Flow => "bank_reconciliation_flow",
        TableRef => "bank_reconciliation_table_ref",
        ColumnRef => "bank_reconciliation_column_ref",
    }
}

module_field_types! {
    /// Types owned by the e-shop module.
    EshopField {
        TableRef => "eshop_table_ref",
        ColumnRef => "eshop_column_ref",
        Conversion => "eshop_conversion",
    }
}

module_field_types! {
    /// Types owned by the exchange rates module.
    ExchangeRatesField {
        ExchangeRate => "exchange_rate",
        Source => "exchange_rate_source",
        Currency => "exchange_rate_currency",
    }
}

module_field_types! {
    /// Types owned by the inventory valuation module.
    InventoryField {
        CostingPolicy => "inventory_costing_policy",
        TemporalPrecision => "inventory_temporal_precision",
        ProvisionalClosure => "inventory_provisional_closure",
        ClosedPeriodTreatment => "inventory_closed_period_treatment",
        PostingTrigger => "inventory_posting_trigger",
        AmountSemantics => "inventory_amount_semantics",
        Ownership => "inventory_ownership",
        BindingEffect => "inventory_binding_effect",
        TableRef => "inventory_table_ref",
        ColumnRef => "inventory_column_ref",
    }
}

module_field_types! {
    /// Types owned by the posting templates module.
    PostingTemplateField {
        TableRef => "posting_template_table_ref",
        ColumnRef => "posting_template_column_ref",
        InputKind => "posting_template_input_kind",
        AmountKind => "posting_template_amount_kind",
        Side => "posting_template_side",
    }
}

module_field_types! {
    /// Types owned by the pricing module.
    PricingField {
        Publication => "pricing_publication",
        SelectionStrategy => "pricing_selection_strategy",
        MissingPolicy => "pricing_missing_policy",
        ManualPolicy => "pricing_manual_policy",
        Rounding => "pricing_rounding",
        Origin => "pricing_origin",
        TableRef => "pricing_table_ref",
        ColumnRef => "pricing_column_ref",
    }
}

module_field_types! {
    /// Types owned by the sales module.
    SalesField {
        DocumentKind => "sales_document_kind",
        TableRef => "sales_table_ref",
        ColumnRef => "sales_column_ref",
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum FieldType {
    Text,
    Boolean,
    Phone,
    PhoneExtension,
    PhoneType,
    PhoneCountry,
    PhoneCallingCode,
    CompanySource,
    EinvoiceStatus,
    Iban,
    IbanCountry,
    IbanBban,
    IbanBankIdentifier,
    IbanBranchIdentifier,
    CreditCard,
    EmailAddress,
    Gtin8,
    Gtin12,
    Gtin13,
    Gtin14,
    Money,
    /// The ISO currency of a row's amounts, generated next to money columns
    /// whose currency differs per row.
    Currency,
    Numeric,
    Int,
    BigInt,
    Date,
    Period,
    Instant(FieldPrecision),
    RawDateTime(FieldPrecision),
    Time(FieldPrecision),
    Duration(FieldPrecision),
    /// The id of a row in another table of the profile, named as the user
    /// typed it. Whether that table exists is checked by the server.
    Link(String),
    /// One of the declared options, set only by scripts of other tables: the
    /// option pushed with the latest date wins, and on the same date the one
    /// declared later.
    EnumLedger(EnumLedgerOptions),
    /// A read-only reverse link the server keeps on a table while another
    /// table holds a LINK to it. The child table and its link column live
    /// in metadata, never in the spelling, so renaming them leaves the
    /// stored type valid.
    ChildReference,
    Accounting(AccountingField),
    BankReconciliation(BankReconciliationField),
    Eshop(EshopField),
    ExchangeRates(ExchangeRatesField),
    Inventory(InventoryField),
    PostingTemplates(PostingTemplateField),
    Pricing(PricingField),
    Sales(SalesField),
}

const LINK: &str = "link";
const ENUM_LEDGER: &str = "enum_ledger";
/// Written after an enum ledger option that is final.
const FINAL_MARK: char = '!';

/// Types spelled by their name alone.
const BARE_TYPES: &[(&str, FieldType)] = &[
    ("text", FieldType::Text),
    ("boolean", FieldType::Boolean),
    ("phone", FieldType::Phone),
    ("phone_extension", FieldType::PhoneExtension),
    ("phone_type", FieldType::PhoneType),
    ("phone_country", FieldType::PhoneCountry),
    ("phone_calling_code", FieldType::PhoneCallingCode),
    ("company_source", FieldType::CompanySource),
    ("einvoice_status", FieldType::EinvoiceStatus),
    ("iban", FieldType::Iban),
    ("iban_country", FieldType::IbanCountry),
    ("iban_bban", FieldType::IbanBban),
    ("iban_bank_identifier", FieldType::IbanBankIdentifier),
    ("iban_branch_identifier", FieldType::IbanBranchIdentifier),
    ("credit_card", FieldType::CreditCard),
    ("email_address", FieldType::EmailAddress),
    ("gtin_8", FieldType::Gtin8),
    ("gtin_12", FieldType::Gtin12),
    ("gtin_13", FieldType::Gtin13),
    ("gtin_14", FieldType::Gtin14),
    ("money", FieldType::Money),
    ("currency", FieldType::Currency),
    ("numeric", FieldType::Numeric),
    ("int", FieldType::Int),
    ("bigint", FieldType::BigInt),
    ("date", FieldType::Date),
    ("period", FieldType::Period),
    ("child_reference", FieldType::ChildReference),
];

/// Types that take an optional precision: `instant`, `instant(3)`.
const PRECISION_TYPES: &[(&str, fn(FieldPrecision) -> FieldType)] = &[
    ("instant", FieldType::Instant),
    ("raw_datetime", FieldType::RawDateTime),
    ("time", FieldType::Time),
    ("duration", FieldType::Duration),
];

impl FieldType {
    /// Reads a spelling such as `money`, `instant(3)`, `link(Customers)` or
    /// `enum_ledger(received, picked, shipped)`. Type names ignore case and
    /// surrounding spaces; a link keeps its table name, and an enum ledger
    /// its options, exactly as written inside the parentheses, trimmed.
    pub fn parse(value: &str) -> Result<Self, ParseFieldTypeError> {
        let error = |kind| ParseFieldTypeError {
            kind,
            input: value.to_string(),
        };
        let trimmed = value.trim();
        let (name, argument) = match trimmed.split_once('(') {
            Some((name, rest)) => {
                let argument = rest
                    .strip_suffix(')')
                    .ok_or_else(|| error(ParseFieldTypeErrorKind::Unknown))?;
                (name.trim().to_ascii_lowercase(), Some(argument))
            }
            None => (trimmed.to_ascii_lowercase(), None),
        };

        if name == LINK {
            let target = argument
                .map(str::trim)
                .filter(|target| !target.is_empty())
                .ok_or_else(|| error(ParseFieldTypeErrorKind::MissingLinkTarget))?;
            if target.contains(['(', ')']) {
                return Err(error(ParseFieldTypeErrorKind::Unknown));
            }
            return Ok(Self::Link(target.to_string()));
        }

        if name == ENUM_LEDGER {
            let options = argument.ok_or_else(|| error(ParseFieldTypeErrorKind::InvalidEnumOptions))?;
            return EnumLedgerOptions::new(options.split(','))
                .map(Self::EnumLedger)
                .map_err(error);
        }

        if let Some((_, build)) = PRECISION_TYPES.iter().find(|(known, _)| *known == name) {
            let precision = match argument {
                None => FieldPrecision::default(),
                Some(digits) => parse_precision(digits).map_err(error)?,
            };
            return Ok(build(precision));
        }

        let kind = BARE_TYPES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, kind)| kind.clone())
            .or_else(|| Self::module_type(&name))
            .ok_or_else(|| error(ParseFieldTypeErrorKind::Unknown))?;
        if argument.is_some() {
            return Err(error(ParseFieldTypeErrorKind::UnexpectedArgument));
        }
        Ok(kind)
    }

    fn module_type(name: &str) -> Option<Self> {
        AccountingField::from_name(name)
            .map(Self::Accounting)
            .or_else(|| BankReconciliationField::from_name(name).map(Self::BankReconciliation))
            .or_else(|| EshopField::from_name(name).map(Self::Eshop))
            .or_else(|| ExchangeRatesField::from_name(name).map(Self::ExchangeRates))
            .or_else(|| InventoryField::from_name(name).map(Self::Inventory))
            .or_else(|| PostingTemplateField::from_name(name).map(Self::PostingTemplates))
            .or_else(|| PricingField::from_name(name).map(Self::Pricing))
            .or_else(|| SalesField::from_name(name).map(Self::Sales))
    }

    /// Every spelling a type is known by, without arguments. A link and the
    /// temporal types appear by their head: `link`, `instant`.
    pub fn names() -> impl Iterator<Item = &'static str> {
        BARE_TYPES
            .iter()
            .map(|(name, _)| *name)
            .chain(PRECISION_TYPES.iter().map(|(name, _)| *name))
            .chain(std::iter::once(LINK))
            .chain(std::iter::once(ENUM_LEDGER))
            .chain(AccountingField::ALL.iter().map(|kind| kind.as_str()))
            .chain(BankReconciliationField::ALL.iter().map(|kind| kind.as_str()))
            .chain(EshopField::ALL.iter().map(|kind| kind.as_str()))
            .chain(ExchangeRatesField::ALL.iter().map(|kind| kind.as_str()))
            .chain(InventoryField::ALL.iter().map(|kind| kind.as_str()))
            .chain(PostingTemplateField::ALL.iter().map(|kind| kind.as_str()))
            .chain(PricingField::ALL.iter().map(|kind| kind.as_str()))
            .chain(SalesField::ALL.iter().map(|kind| kind.as_str()))
    }

    /// The type's name without arguments: `instant` for `instant(3)`,
    /// `link` for `link(Customers)`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Instant(_) => "instant",
            Self::RawDateTime(_) => "raw_datetime",
            Self::Time(_) => "time",
            Self::Duration(_) => "duration",
            Self::Link(_) => LINK,
            Self::EnumLedger(_) => ENUM_LEDGER,
            Self::Accounting(kind) => kind.as_str(),
            Self::BankReconciliation(kind) => kind.as_str(),
            Self::Eshop(kind) => kind.as_str(),
            Self::ExchangeRates(kind) => kind.as_str(),
            Self::Inventory(kind) => kind.as_str(),
            Self::PostingTemplates(kind) => kind.as_str(),
            Self::Pricing(kind) => kind.as_str(),
            Self::Sales(kind) => kind.as_str(),
            bare => BARE_TYPES
                .iter()
                .find(|(_, kind)| kind == bare)
                .map(|(name, _)| *name)
                .expect("every bare field type is listed in BARE_TYPES"),
        }
    }

    /// Whether both are the same type regardless of arguments: `instant(3)`
    /// and `instant`, or links to different tables.
    pub fn same_type(&self, other: &Self) -> bool {
        self.name() == other.name()
    }

    pub fn precision(&self) -> Option<FieldPrecision> {
        match self {
            Self::Instant(precision)
            | Self::RawDateTime(precision)
            | Self::Time(precision)
            | Self::Duration(precision) => Some(*precision),
            _ => None,
        }
    }

    pub fn link_target(&self) -> Option<&str> {
        match self {
            Self::Link(target) => Some(target),
            _ => None,
        }
    }

    pub fn enum_ledger_options(&self) -> Option<&EnumLedgerOptions> {
        match self {
            Self::EnumLedger(options) => Some(options),
            _ => None,
        }
    }

    pub fn is_child_reference(&self) -> bool {
        matches!(self, Self::ChildReference)
    }

    pub fn is_money(&self) -> bool {
        matches!(self, Self::Money)
    }

    pub fn is_currency(&self) -> bool {
        matches!(self, Self::Currency | Self::Accounting(AccountingField::AccountCurrency))
    }

    /// Types holding a number: what arithmetic aggregates and the quantity
    /// ledger accept.
    pub fn is_numeric(&self) -> bool {
        self.is_integer() || self.is_decimal()
    }

    /// Types stored as NUMERIC.
    pub fn is_decimal(&self) -> bool {
        matches!(self, Self::Money | Self::Numeric)
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, Self::Int | Self::BigInt)
    }

    pub fn is_temporal(&self) -> bool {
        matches!(self, Self::Date | Self::Period) || self.precision().is_some()
    }

    /// Companions the server generates next to a `phone` column.
    pub fn is_generated_phone(&self) -> bool {
        matches!(
            self,
            Self::PhoneExtension | Self::PhoneType | Self::PhoneCountry | Self::PhoneCallingCode
        )
    }

    /// Companions the server generates next to an `iban` column.
    pub fn is_generated_iban(&self) -> bool {
        matches!(
            self,
            Self::IbanCountry | Self::IbanBban | Self::IbanBankIdentifier | Self::IbanBranchIdentifier
        )
    }
}

fn parse_precision(digits: &str) -> Result<FieldPrecision, ParseFieldTypeErrorKind> {
    let digits = digits.trim();
    let well_formed = !digits.is_empty()
        && digits.bytes().all(|digit| digit.is_ascii_digit())
        && (digits.len() == 1 || !digits.starts_with('0'));
    if !well_formed {
        return Err(ParseFieldTypeErrorKind::InvalidPrecision);
    }
    digits
        .parse::<u8>()
        .ok()
        .and_then(FieldPrecision::new)
        .ok_or(ParseFieldTypeErrorKind::PrecisionOutOfRange)
}

impl From<AccountingField> for FieldType {
    fn from(kind: AccountingField) -> Self {
        Self::Accounting(kind)
    }
}

impl From<BankReconciliationField> for FieldType {
    fn from(kind: BankReconciliationField) -> Self {
        Self::BankReconciliation(kind)
    }
}

impl From<EshopField> for FieldType {
    fn from(kind: EshopField) -> Self {
        Self::Eshop(kind)
    }
}

impl From<ExchangeRatesField> for FieldType {
    fn from(kind: ExchangeRatesField) -> Self {
        Self::ExchangeRates(kind)
    }
}

impl From<InventoryField> for FieldType {
    fn from(kind: InventoryField) -> Self {
        Self::Inventory(kind)
    }
}

impl From<PostingTemplateField> for FieldType {
    fn from(kind: PostingTemplateField) -> Self {
        Self::PostingTemplates(kind)
    }
}

impl From<PricingField> for FieldType {
    fn from(kind: PricingField) -> Self {
        Self::Pricing(kind)
    }
}

impl From<SalesField> for FieldType {
    fn from(kind: SalesField) -> Self {
        Self::Sales(kind)
    }
}

/// The canonical spelling: lowercase name, a precision only when it is not
/// zero, a link's table name as stored, and enum ledger options joined by `, `
/// with `!` after each final one.
impl fmt::Display for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())?;
        if let Some(target) = self.link_target() {
            write!(f, "({target})")?;
        }
        if let Some(options) = self.enum_ledger_options() {
            write!(f, "({options})")?;
        }
        match self.precision() {
            Some(precision) if precision.get() != 0 => write!(f, "({})", precision.get()),
            _ => Ok(()),
        }
    }
}

impl FromStr for FieldType {
    type Err = ParseFieldTypeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

/// Lets `sqlx` decode a stored type with `#[sqlx(try_from = "String")]`.
impl TryFrom<String> for FieldType {
    type Error = ParseFieldTypeError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl Serialize for FieldType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FieldType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_parses_and_writes_back_unchanged() {
        let mut seen = std::collections::HashSet::new();
        for name in FieldType::names() {
            assert!(seen.insert(name), "`{name}` is listed twice");
            let spelled = if name == LINK {
                "link(Customers)".to_string()
            } else if name == ENUM_LEDGER {
                "enum_ledger(received, shipped)".to_string()
            } else {
                name.to_string()
            };
            let kind = FieldType::parse(&spelled).unwrap();
            assert_eq!(kind.name(), name);
            assert_eq!(kind.to_string(), spelled);
        }
    }

    #[test]
    fn spellings_are_read_case_insensitively_and_written_canonically() {
        for (input, expected) in [
            (" MONEY ", "money"),
            ("TEXT", "text"),
            ("BigInt", "bigint"),
            ("Account_Balance_Side", "account_balance_side"),
            ("time(0)", "time"),
            ("INSTANT(6)", "instant(6)"),
            ("instant ( 3 )", "instant(3)"),
            (" LiNk( Orders ) ", "link(Orders)"),
            ("ENUM_LEDGER( Prijaté ,shipped)", "enum_ledger(Prijaté, shipped)"),
            ("enum_ledger(e, k ,fs !)", "enum_ledger(e, k, fs!)"),
        ] {
            let kind = FieldType::parse(input).unwrap();
            assert_eq!(kind.to_string(), expected);
            assert_eq!(FieldType::parse(expected).unwrap(), kind);
        }
    }

    #[test]
    fn module_types_are_typed_variants() {
        assert_eq!(
            FieldType::parse("account_balance_side").unwrap(),
            FieldType::Accounting(AccountingField::BalanceSide)
        );
        assert_eq!(
            FieldType::parse("pricing_column_ref").unwrap(),
            PricingField::ColumnRef.into()
        );
        assert_eq!(
            FieldType::parse("exchange_rate_currency").unwrap(),
            FieldType::ExchangeRates(ExchangeRatesField::Currency)
        );
    }

    #[test]
    fn link_keeps_the_table_name_as_written() {
        let kind = FieldType::parse("link(Adresár Firiem)").unwrap();
        assert_eq!(kind.link_target(), Some("Adresár Firiem"));
        assert_eq!(kind.to_string(), "link(Adresár Firiem)");
    }

    #[test]
    fn rejects_invalid_spellings_with_their_reason() {
        use ParseFieldTypeErrorKind::*;
        for (input, kind) in [
            ("", Unknown),
            ("not-a-type", Unknown),
            ("user_datetime", Unknown),
            ("integer", Unknown),
            ("money(", Unknown),
            ("link", MissingLinkTarget),
            ("link()", MissingLinkTarget),
            ("link( )", MissingLinkTarget),
            ("link(x", Unknown),
            ("link(x))", Unknown),
            ("enum_ledger", InvalidEnumOptions),
            ("enum_ledger()", InvalidEnumOptions),
            ("enum_ledger(only)", InvalidEnumOptions),
            ("enum_ledger(a, a)", InvalidEnumOptions),
            ("enum_ledger(a, , b)", InvalidEnumOptions),
            ("enum_ledger(a, (b))", InvalidEnumOptions),
            ("enum_ledger(a!, b)", InvalidEnumOptions),
            ("enum_ledger(a, !)", InvalidEnumOptions),
            ("enum_ledger(a, b!!)", InvalidEnumOptions),
            ("enum_ledger(a, b!c)", InvalidEnumOptions),
            ("enum_ledger(a, b, b!)", InvalidEnumOptions),
            ("date(0)", UnexpectedArgument),
            ("period(0)", UnexpectedArgument),
            ("money(2)", UnexpectedArgument),
            ("account(1)", UnexpectedArgument),
            ("instant(7)", PrecisionOutOfRange),
            ("instant(300)", PrecisionOutOfRange),
            ("time(00)", InvalidPrecision),
            ("time(01)", InvalidPrecision),
            ("time()", InvalidPrecision),
            ("time(-1)", InvalidPrecision),
            ("time(x)", InvalidPrecision),
        ] {
            let error = FieldType::parse(input).unwrap_err();
            assert_eq!(error.kind, kind, "`{input}`");
            assert_eq!(error.input, input);
        }
    }

    #[test]
    fn enum_ledger_keeps_its_options_in_order() {
        let kind = FieldType::parse("enum_ledger(expected, received, shipped)").unwrap();
        let options = kind.enum_ledger_options().unwrap();
        assert_eq!(options.default_option(), Some("expected"));
        assert_eq!(options.position("shipped"), Some(2));
        assert_eq!(options.position("Shipped"), None);
        assert!(kind.same_type(&FieldType::EnumLedger(EnumLedgerOptions::NONE)));
    }

    #[test]
    fn an_enum_ledger_option_can_be_final() {
        let kind = FieldType::parse("enum_ledger(e, k, fs!)").unwrap();
        let options = kind.enum_ledger_options().unwrap();
        assert_eq!(options.as_slice(), ["e", "k", "fs"]);
        assert_eq!(options.position("fs"), Some(2));
        assert!(options.is_final("fs"));
        assert!(!options.is_final("k"));
        assert!(!options.is_final("fs!"));
    }

    #[test]
    fn precision_defaults_to_zero() {
        assert_eq!(
            FieldType::parse("instant").unwrap(),
            FieldType::Instant(FieldPrecision::default())
        );
        assert_eq!(FieldType::parse("time(0)").unwrap(), FieldType::parse("time").unwrap());
        assert_eq!(FieldPrecision::new(7), None);
    }

    #[test]
    fn predicates() {
        for kind in [FieldType::Int, FieldType::BigInt, FieldType::Numeric, FieldType::Money] {
            assert!(kind.is_numeric());
        }
        assert!(!FieldType::PhoneCallingCode.is_numeric());
        assert!(!FieldType::Link("orders".into()).is_numeric());
        assert!(FieldType::Money.is_money());
        assert!(FieldType::Money.is_decimal());
        assert!(!FieldType::Int.is_decimal());
        assert!(FieldType::Int.is_integer());
        assert!(FieldType::Date.is_temporal());
        assert!(FieldType::Duration(FieldPrecision::default()).is_temporal());
        assert!(!FieldType::Text.is_temporal());
        assert!(FieldType::PhoneExtension.is_generated_phone());
        assert!(FieldType::IbanBban.is_generated_iban());
        assert!(!FieldType::Iban.is_generated_iban());
    }

    #[test]
    fn company_source_is_a_typed_optional_selector() {
        assert_eq!(FieldType::parse("company_source").unwrap(), FieldType::CompanySource);
        assert_eq!(serde_json::from_str::<FieldType>("\"company_source\"").unwrap(), FieldType::CompanySource);
        assert_eq!(FieldType::CompanySource.to_string(), "company_source");
    }

    #[test]
    fn serde_uses_the_canonical_spelling() {
        let kind: FieldType = serde_json::from_str("\"Instant(3)\"").unwrap();
        assert_eq!(serde_json::to_string(&kind).unwrap(), "\"instant(3)\"");
        assert!(serde_json::from_str::<FieldType>("\"nope\"").is_err());
    }
}
