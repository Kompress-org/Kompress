use crate::definitions::table_validation::{
    AllowedValues, ApplyValidationSetRequest, CharacterConstraint, CharacterLimits, DisplayMask,
    FieldValidation, PatternPosition, PatternRule, PatternRules, UpdateFieldValidationRequest,
    UpsertValidationRuleRequest, UpsertValidationSetRequest, ValidationRuleDefinition,
    ValidationSetDefinition, ValidationSetRuleItem, validation_set_rule_item,
};
use crate::{i18n::Locale, tr};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ValidationForm {
    #[serde(default)]
    pub profile_name: String,
    #[serde(default)]
    pub table_name: String,
    #[serde(default)]
    pub data_key: String,
    #[serde(default)]
    pub rule_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub minimum: String,
    #[serde(default)]
    pub maximum: String,
    #[serde(default)]
    pub warn_at: String,
    #[serde(default)]
    pub count_mode: String,
    #[serde(default)]
    pub allowed_values: String,
    #[serde(default)]
    pub allow_empty: bool,
    #[serde(default)]
    pub case_insensitive: bool,
    #[serde(default)]
    pub mask_pattern: String,
    #[serde(default)]
    pub mask_input_char: String,
    #[serde(default)]
    pub mask_template_char: String,
    #[serde(default)]
    pub external_validation_enabled: bool,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub locked: bool,

    #[serde(default)]
    pub pattern_rules: String,
    #[serde(default)]
    pub pattern_description: String,
    #[serde(default)]
    pub validation_set_name: String,
}
pub(crate) struct ValidationPageState {
    pub nav: crate::ui::Nav,
    pub profiles: Vec<String>,
    pub tables: Vec<String>,
    pub form: ValidationForm,
    pub reusable_rule: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ValidationSetForm {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub global_rules: String,
}

impl ValidationSetForm {
    pub(crate) fn request(&self, locale: Locale) -> Result<UpsertValidationSetRequest, String> {
        let name = required(locale, &self.name, "label-set-name")?;
        let rules = comma_separated(&self.global_rules);
        if rules.is_empty() {
            return Err(tr!(locale, "validation-err-at-least-one-rule"));
        }
        let rule_items = rules
            .into_iter()
            .enumerate()
            .map(|(position, rule_name)| ValidationSetRuleItem {
                position: position as i32,
                name: Some(rule_name.clone()),
                description: None,
                source: Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)),
            })
            .collect();
        Ok(UpsertValidationSetRequest {
            profile_name: String::new(),
            set: Some(ValidationSetDefinition {
                name,
                description: nonempty(&self.description),
                rule_items,
                resolved_validation: None,
            }),
        })
    }
}

impl ValidationForm {
    pub(crate) fn field_request(
        &self,
        locale: Locale,
    ) -> Result<UpdateFieldValidationRequest, String> {
        let profile_name = required(locale, &self.profile_name, "label-profile")?;
        let table_name = required(locale, &self.table_name, "label-table")?;
        let data_key = required(locale, &self.data_key, "label-column")?;
        Ok(UpdateFieldValidationRequest {
            profile_name,
            table_name,
            data_key: data_key.clone(),
            validation: Some(self.validation(locale, data_key)?),
            update_mask: Some(prost_types::FieldMask {
                paths: [
                    "limits",
                    "pattern",
                    "allowed_values",
                    "external_validation_enabled",
                    "mask",
                    "required",
                    "locked",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
            }),
        })
    }

    pub(crate) fn rule_request(
        &self,
        locale: Locale,
    ) -> Result<UpsertValidationRuleRequest, String> {
        let name = required(locale, &self.rule_name, "label-rule-name")?;
        Ok(UpsertValidationRuleRequest {
            profile_name: String::new(),
            rule: Some(ValidationRuleDefinition {
                id: None,
                name,
                description: nonempty(&self.description),
                validation: Some(self.validation(locale, String::new())?),
            }),
        })
    }

    pub(crate) fn apply_set_request(
        &self,
        locale: Locale,
    ) -> Result<ApplyValidationSetRequest, String> {
        Ok(ApplyValidationSetRequest {
            profile_name: required(locale, &self.profile_name, "label-profile")?,
            table_name: required(locale, &self.table_name, "label-table")?,
            data_key: required(locale, &self.data_key, "label-column")?,
            set_name: required(
                locale,
                &self.validation_set_name,
                "label-validation-set-name",
            )?,
        })
    }

    fn validation(&self, locale: Locale, data_key: String) -> Result<FieldValidation, String> {
        let minimum = parse_u32(locale, &self.minimum, "label-minimum")?.unwrap_or(0);
        let maximum = parse_u32(locale, &self.maximum, "label-maximum")?.unwrap_or(0);
        if maximum > 0 && minimum > maximum {
            return Err(tr!(locale, "validation-err-min-max"));
        }
        let warn_at = parse_u32(locale, &self.warn_at, "label-warning-threshold")?;
        let count_mode = match self.count_mode.as_str() {
            "bytes" => 2,
            "display-width" => 3,
            _ => 1,
        };
        let limits = (minimum > 0 || maximum > 0 || warn_at.is_some()).then_some(CharacterLimits {
            min: minimum,
            max: maximum,
            warn_at,
            count_mode,
        });
        let allowed = comma_separated(&self.allowed_values);
        let allowed_values = (!allowed.is_empty()).then_some(AllowedValues {
            values: allowed,
            allow_empty: self.allow_empty,
            case_insensitive: self.case_insensitive,
        });
        let mask_pattern = self.mask_pattern.trim();
        let mask = (!mask_pattern.is_empty()).then_some(DisplayMask {
            pattern: mask_pattern.to_string(),
            input_char: if self.mask_input_char.is_empty() {
                "#".to_string()
            } else {
                self.mask_input_char.clone()
            },
            template_char: nonempty(&self.mask_template_char),
            storage_mode: None,
        });
        let pattern = parse_pattern_rules(locale, &self.pattern_rules, &self.pattern_description)?;
        Ok(FieldValidation {
            data_key,
            limits,
            pattern,
            allowed_values,
            external_validation_enabled: self.external_validation_enabled,
            mask,
            required: self.required,
            locked: self.locked,
        })
    }
}

fn required(locale: Locale, value: &str, label_key: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        Err(tr!(
            locale,
            "validation-err-enter",
            "label" => tr!(locale, label_key),
        ))
    } else {
        Ok(value.to_string())
    }
}

fn parse_u32(locale: Locale, value: &str, label_key: &str) -> Result<Option<u32>, String> {
    let value = value.trim();
    if value.is_empty() {
        Ok(None)
    } else {
        value.parse().map(Some).map_err(|_| {
            tr!(
                locale,
                "validation-err-non-negative",
                "label" => tr!(locale, label_key),
            )
        })
    }
}

fn comma_separated(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

fn nonempty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn parse_pattern_rules(
    locale: Locale,
    value: &str,
    description: &str,
) -> Result<Option<PatternRules>, String> {
    let mut rules = Vec::new();
    for (index, line) in value.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((position, constraint)) = line.split_once('|') else {
            return Err(tr!(
                locale,
                "validation-err-pattern-line",
                "line" => (index + 1) as i64,
            ));
        };
        rules.push(PatternRule {
            position: Some(parse_position(locale, position.trim())?),
            constraint: Some(parse_constraint(locale, constraint.trim())?),
        });
    }
    Ok((!rules.is_empty()).then_some(PatternRules {
        rules,
        description: nonempty(description),
    }))
}

fn parse_position(locale: Locale, value: &str) -> Result<PatternPosition, String> {
    if let Some(start) = value.strip_suffix('+') {
        return Ok(PatternPosition {
            kind: 3,
            start: parse_position_number(locale, start)?,
            ..Default::default()
        });
    }
    if value.contains(',') {
        let positions = value
            .split(',')
            .map(|position| parse_position_number(locale, position))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(PatternPosition {
            kind: 4,
            positions,
            ..Default::default()
        });
    }
    if let Some((start, end)) = value.split_once('-') {
        let start = parse_position_number(locale, start)?;
        let end = parse_position_number(locale, end)?;
        if start > end {
            return Err(tr!(locale, "validation-err-range-start"));
        }
        return Ok(PatternPosition {
            kind: 2,
            start,
            end,
            ..Default::default()
        });
    }
    Ok(PatternPosition {
        kind: 1,
        single: parse_position_number(locale, value)?,
        ..Default::default()
    })
}

fn parse_position_number(locale: Locale, value: &str) -> Result<u32, String> {
    value.trim().parse().map_err(|_| {
        tr!(
            locale,
            "validation-err-bad-position",
            "value" => value.trim().to_string(),
        )
    })
}

fn parse_constraint(locale: Locale, value: &str) -> Result<CharacterConstraint, String> {
    let normalized = value.to_ascii_lowercase();
    match normalized.as_str() {
        "alphabetic" => Ok(CharacterConstraint {
            kind: 1,
            ..Default::default()
        }),
        "numeric" => Ok(CharacterConstraint {
            kind: 2,
            ..Default::default()
        }),
        "alphanumeric" => Ok(CharacterConstraint {
            kind: 3,
            ..Default::default()
        }),
        _ if normalized.starts_with("exact=") => Ok(CharacterConstraint {
            kind: 4,
            exact: Some(value[6..].to_string()),
            ..Default::default()
        }),
        _ if normalized.starts_with("one-of=") => Ok(CharacterConstraint {
            kind: 5,
            one_of: value[7..]
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect(),
            ..Default::default()
        }),
        _ if normalized.starts_with("regex=") => Ok(CharacterConstraint {
            kind: 6,
            regex: Some(value[6..].to_string()),
            ..Default::default()
        }),
        _ => Err(tr!(
            locale,
            "validation-err-bad-constraint",
            "value" => value.to_string(),
        )),
    }
}

#[cfg(test)]
mod pattern_tests {
    use super::*;

    #[test]
    fn parses_position_and_constraint_rules() {
        let rules = parse_pattern_rules(
            Locale::default(),
            "0-3 | alphabetic\n4,5 | one-of=-,+\n6+ | regex=[0-9]",
            "code",
        )
        .unwrap()
        .unwrap();
        assert_eq!(rules.rules.len(), 3);
        assert_eq!(rules.rules[0].position.as_ref().unwrap().kind, 2);
        assert_eq!(rules.rules[1].constraint.as_ref().unwrap().kind, 5);
        assert_eq!(rules.rules[2].position.as_ref().unwrap().kind, 3);
    }
}
