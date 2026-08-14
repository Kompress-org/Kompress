use crate::definitions::table_script::PostTableScriptRequest;
use crate::{i18n::Locale, tr};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct CreateLogicForm {
    #[serde(default)]
    pub table_definition_id: i64,
    #[serde(default)]
    pub logic_name: String,
    #[serde(default)]
    pub target_column: String,
    #[serde(default)]
    pub script: String,
    #[serde(default)]
    pub description: String,
}

pub(crate) struct AddLogicPageState {
    pub nav: crate::ui::Nav,
    pub tables: Vec<TableOption>,
    pub form: CreateLogicForm,
    pub error: Option<String>,
}

pub(crate) struct TableOption {
    pub id: i64,
    pub profile_name: String,
    pub table_name: String,
}

impl CreateLogicForm {
    pub(crate) fn into_request(self, locale: Locale) -> Result<PostTableScriptRequest, String> {
        if self.table_definition_id <= 0 {
            return Err(tr!(locale, "add-logic-err-select-table"));
        }
        let target_column = self.target_column.trim().to_string();
        if target_column.is_empty() {
            return Err(tr!(locale, "add-logic-err-target-column"));
        }
        let script = self.script.trim().to_string();
        if script.is_empty() {
            return Err(tr!(locale, "add-logic-err-script"));
        }
        if !script.starts_with('(') {
            return Err(tr!(locale, "add-logic-err-script-paren"));
        }
        Ok(PostTableScriptRequest {
            table_definition_id: self.table_definition_id,
            target_column,
            script,
            description: self.description.trim().to_string(),
        })
    }
}
