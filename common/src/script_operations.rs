use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregateOperation {
    Sum,
    Min,
    Max,
    Count,
    CountDistinct,
    Any,
    All,
    CountRows,
    Exists,
}

impl AggregateOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sum => "sum",
            Self::Min => "min",
            Self::Max => "max",
            Self::Count => "count",
            Self::CountDistinct => "count_distinct",
            Self::Any => "any",
            Self::All => "all",
            Self::CountRows => "count_rows",
            Self::Exists => "exists",
        }
    }
}

impl std::str::FromStr for AggregateOperation {
    type Err = serde::de::value::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::deserialize(serde::de::value::StrDeserializer::new(value))
    }
}

impl std::fmt::Display for AggregateOperation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerEffectOperation {
    Add,
    #[serde(rename = "sub")]
    Subtract,
    Boolean,
    Enum,
}

impl LedgerEffectOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "sub",
            Self::Boolean => "boolean",
            Self::Enum => "enum",
        }
    }
}

impl std::fmt::Display for LedgerEffectOperation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<AggregateOperation> for crate::proto::kompress::table_script::AggregateOperation {
    fn from(operation: AggregateOperation) -> Self {
        match operation {
            AggregateOperation::Sum => Self::Sum,
            AggregateOperation::Min => Self::Min,
            AggregateOperation::Max => Self::Max,
            AggregateOperation::Count => Self::Count,
            AggregateOperation::CountDistinct => Self::CountDistinct,
            AggregateOperation::Any => Self::Any,
            AggregateOperation::All => Self::All,
            AggregateOperation::CountRows => Self::CountRows,
            AggregateOperation::Exists => Self::Exists,
        }
    }
}

impl TryFrom<i32> for AggregateOperation {
    type Error = serde::de::value::Error;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        use crate::proto::kompress::table_script::AggregateOperation as ProtoOperation;
        match ProtoOperation::try_from(value) {
            Ok(ProtoOperation::Sum) => Ok(Self::Sum),
            Ok(ProtoOperation::Min) => Ok(Self::Min),
            Ok(ProtoOperation::Max) => Ok(Self::Max),
            Ok(ProtoOperation::Count) => Ok(Self::Count),
            Ok(ProtoOperation::CountDistinct) => Ok(Self::CountDistinct),
            Ok(ProtoOperation::Any) => Ok(Self::Any),
            Ok(ProtoOperation::All) => Ok(Self::All),
            Ok(ProtoOperation::CountRows) => Ok(Self::CountRows),
            Ok(ProtoOperation::Exists) => Ok(Self::Exists),
            _ => Err(serde::de::Error::custom(format!(
                "Invalid AggregateOperation: {value}"
            ))),
        }
    }
}

impl From<LedgerEffectOperation> for crate::proto::kompress::table_script::LedgerEffectOperation {
    fn from(operation: LedgerEffectOperation) -> Self {
        match operation {
            LedgerEffectOperation::Add => Self::Add,
            LedgerEffectOperation::Subtract => Self::Subtract,
            LedgerEffectOperation::Boolean => Self::Boolean,
            LedgerEffectOperation::Enum => Self::Enum,
        }
    }
}

impl TryFrom<i32> for LedgerEffectOperation {
    type Error = serde::de::value::Error;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        use crate::proto::kompress::table_script::LedgerEffectOperation as ProtoOperation;
        match ProtoOperation::try_from(value) {
            Ok(ProtoOperation::Add) => Ok(Self::Add),
            Ok(ProtoOperation::Subtract) => Ok(Self::Subtract),
            Ok(ProtoOperation::Boolean) => Ok(Self::Boolean),
            Ok(ProtoOperation::Enum) => Ok(Self::Enum),
            _ => Err(serde::de::Error::custom(format!(
                "Invalid LedgerEffectOperation: {value}"
            ))),
        }
    }
}
