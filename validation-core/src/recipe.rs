use crate::{ValidationConfig, ValidationSettings};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PackageId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecipeId(pub String);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationRecipe {
    pub id: RecipeId,
    pub name: String,
    pub description: Option<String>,
    pub settings: ValidationSettings,
}

impl ValidationRecipe {
    pub fn resolve(&self) -> ValidationConfig {
        self.settings.resolve()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationPackage {
    pub id: PackageId,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub recipes: Vec<ValidationRecipe>,
    pub dependencies: Vec<PackageRequirement>,
}

impl ValidationPackage {
    pub fn recipe(&self, id: &RecipeId) -> Option<&ValidationRecipe> {
        self.recipes.iter().find(|recipe| &recipe.id == id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageRequirement {
    pub package_id: PackageId,
    pub version_requirement: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeReference {
    pub package_id: PackageId,
    pub recipe_id: RecipeId,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppliedValidation {
    pub source: Option<RecipeReference>,
    pub settings: ValidationSettings,
}

impl AppliedValidation {
    pub fn resolve(&self) -> ValidationConfig {
        self.settings.resolve()
    }
}
