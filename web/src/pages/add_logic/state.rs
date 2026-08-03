use crate::definitions::table_script::PostTableScriptRequest;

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
    pub(crate) fn into_request(self) -> Result<PostTableScriptRequest, String> {
        if self.table_definition_id <= 0 {
            return Err("Select a target table.".to_string());
        }
        let target_column = self.target_column.trim().to_string();
        if target_column.is_empty() {
            return Err("Enter the target column.".to_string());
        }
        let script = self.script.trim().to_string();
        if script.is_empty() {
            return Err("Enter a Steel expression.".to_string());
        }
        if !script.starts_with('(') {
            return Err("The Steel expression must start with `(`.".to_string());
        }
        Ok(PostTableScriptRequest {
            table_definition_id: self.table_definition_id,
            target_column,
            script,
            description: self.description.trim().to_string(),
        })
    }
}
