// src/registry.rs
use steel::steel_vm::engine::Engine;
use steel::steel_vm::register_fn::RegisterFn;
use crate::functions::*;
use std::collections::HashMap;

pub struct FunctionRegistry;

impl FunctionRegistry {
    /// Register all decimal math functions with the Steel VM
    pub fn register_all(vm: &mut Engine) {
        Self::register_basic_arithmetic(vm);
        Self::register_advanced_math(vm);
        Self::register_trigonometric(vm);
        Self::register_comparison(vm);
        Self::register_utility(vm);
        Self::register_constants(vm);
        Self::register_financial(vm);
        Self::register_conversion(vm);
    }

    /// Register basic arithmetic functions
    pub fn register_basic_arithmetic(vm: &mut Engine) {
        vm.register_fn("decimal-add", decimal_add);
        vm.register_fn("decimal-sub", decimal_sub);
        vm.register_fn("decimal-mul", decimal_mul);
        vm.register_fn("decimal-div", decimal_div);
    }

    /// Register advanced mathematical functions
    pub fn register_advanced_math(vm: &mut Engine) {
        vm.register_fn("decimal-pow", decimal_pow);
        vm.register_fn("decimal-sqrt", decimal_sqrt);
        vm.register_fn("decimal-ln", decimal_ln);
        vm.register_fn("decimal-log10", decimal_log10);
        vm.register_fn("decimal-exp", decimal_exp);
    }

    /// Register trigonometric functions
    pub fn register_trigonometric(vm: &mut Engine) {
        vm.register_fn("decimal-sin", decimal_sin);
        vm.register_fn("decimal-cos", decimal_cos);
        vm.register_fn("decimal-tan", decimal_tan);
    }

    /// Register comparison functions
    pub fn register_comparison(vm: &mut Engine) {
        vm.register_fn("decimal-gt", decimal_gt);
        vm.register_fn("decimal-gte", decimal_gte);
        vm.register_fn("decimal-lt", decimal_lt);
        vm.register_fn("decimal-lte", decimal_lte);
        vm.register_fn("decimal-eq", decimal_eq);
    }

    /// Register utility functions
    pub fn register_utility(vm: &mut Engine) {
        vm.register_fn("decimal-abs", decimal_abs);
        vm.register_fn("decimal-round", decimal_round);
        vm.register_fn("decimal-min", decimal_min);
        vm.register_fn("decimal-max", decimal_max);
    }

    /// Register mathematical constants
    pub fn register_constants(vm: &mut Engine) {
        vm.register_fn("decimal-zero", decimal_zero);
        vm.register_fn("decimal-one", decimal_one);
        vm.register_fn("decimal-pi", decimal_pi);
        vm.register_fn("decimal-e", decimal_e);
    }

    /// Register financial functions
    pub fn register_financial(vm: &mut Engine) {
        vm.register_fn("decimal-percentage", decimal_percentage);
        vm.register_fn("decimal-compound", decimal_compound);
    }

    /// Register type conversion functions
    pub fn register_conversion(vm: &mut Engine) {
        vm.register_fn("to-decimal", to_decimal);
    }

    /// Register variable access functions
    pub fn register_variables(vm: &mut Engine, variables: HashMap<String, String>) {
        let variables_for_get = variables.clone();
        let variables_for_has = variables;

        vm.register_fn("get-var", move |var_name: String| -> Result<String, String> {
            variables_for_get.get(&var_name)
                .cloned()
                .ok_or_else(|| format!("Variable '{}' not found", var_name))
        });

        vm.register_fn("has-var?", move |var_name: String| -> bool {
            variables_for_has.contains_key(&var_name)
        });
    }

    /// Get a list of all registered function names
    pub fn get_function_names() -> Vec<&'static str> {
        vec![
            // Basic arithmetic
            "decimal-add", "decimal-sub", "decimal-mul", "decimal-div",
            // Advanced math
            "decimal-pow", "decimal-sqrt", "decimal-ln", "decimal-log10", "decimal-exp",
            // Trigonometric
            "decimal-sin", "decimal-cos", "decimal-tan",
            // Comparison
            "decimal-gt", "decimal-gte", "decimal-lt", "decimal-lte", "decimal-eq",
            // Utility
            "decimal-abs", "decimal-round", "decimal-min", "decimal-max",
            // Constants
            "decimal-zero", "decimal-one", "decimal-pi", "decimal-e",
            // Financial
            "decimal-percentage", "decimal-compound",
            // Conversion
            "to-decimal",
            // Variables
            "get-var", "has-var?",
        ]
    }
}

/// Builder pattern for selective function registration
pub struct FunctionRegistryBuilder {
    include_basic: bool,
    include_advanced: bool,
    include_trigonometric: bool,
    include_comparison: bool,
    include_utility: bool,
    include_constants: bool,
    include_financial: bool,
    include_conversion: bool,
    variables: Option<HashMap<String, String>>,
}

impl FunctionRegistryBuilder {
    pub fn new() -> Self {
        Self {
            include_basic: true,
            include_advanced: true,
            include_trigonometric: true,
            include_comparison: true,
            include_utility: true,
            include_constants: true,
            include_financial: true,
            include_conversion: true,
            variables: None,
        }
    }

    pub fn basic_arithmetic(mut self, include: bool) -> Self {
        self.include_basic = include;
        self
    }

    pub fn advanced_math(mut self, include: bool) -> Self {
        self.include_advanced = include;
        self
    }

    pub fn trigonometric(mut self, include: bool) -> Self {
        self.include_trigonometric = include;
        self
    }

    pub fn comparison(mut self, include: bool) -> Self {
        self.include_comparison = include;
        self
    }

    pub fn utility(mut self, include: bool) -> Self {
        self.include_utility = include;
        self
    }

    pub fn constants(mut self, include: bool) -> Self {
        self.include_constants = include;
        self
    }

    pub fn financial(mut self, include: bool) -> Self {
        self.include_financial = include;
        self
    }

    pub fn conversion(mut self, include: bool) -> Self {
        self.include_conversion = include;
        self
    }

    pub fn with_variables(mut self, variables: HashMap<String, String>) -> Self {
        self.variables = Some(variables);
        self
    }

    pub fn register(self, vm: &mut Engine) {
        if self.include_basic {
            FunctionRegistry::register_basic_arithmetic(vm);
        }
        if self.include_advanced {
            FunctionRegistry::register_advanced_math(vm);
        }
        if self.include_trigonometric {
            FunctionRegistry::register_trigonometric(vm);
        }
        if self.include_comparison {
            FunctionRegistry::register_comparison(vm);
        }
        if self.include_utility {
            FunctionRegistry::register_utility(vm);
        }
        if self.include_constants {
            FunctionRegistry::register_constants(vm);
        }
        if self.include_financial {
            FunctionRegistry::register_financial(vm);
        }
        if self.include_conversion {
            FunctionRegistry::register_conversion(vm);
        }
        if let Some(variables) = self.variables {
            FunctionRegistry::register_variables(vm, variables);
        }
    }
}

impl Default for FunctionRegistryBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_function_registration() {
        let mut vm = Engine::new();
        FunctionRegistry::register_all(&mut vm);
        
        // Test that functions are registered by running a simple script
        let script = r#"(decimal-add "1.5" "2.3")"#;
        let result = vm.compile_and_run_raw_program(script.to_string());
        
        assert!(result.is_ok());
    }

    #[test]
    fn test_selective_registration() {
        let mut vm = Engine::new();
        
        FunctionRegistryBuilder::new()
            .basic_arithmetic(true)
            .advanced_math(false)
            .trigonometric(false)
            .register(&mut vm);
        
        // Test that basic functions work
        let script = r#"(decimal-add "1.5" "2.3")"#;
        let result = vm.compile_and_run_raw_program(script.to_string());
        assert!(result.is_ok());
    }

    #[test]
    fn test_variable_registration() {
        let mut vm = Engine::new();
        let mut variables = HashMap::new();
        variables.insert("x".to_string(), "10.5".to_string());
        variables.insert("y".to_string(), "20.3".to_string());
        
        FunctionRegistryBuilder::new()
            .with_variables(variables)
            .register(&mut vm);
        
        // Test variable access
        let script = r#"(get-var "x")"#;
        let result = vm.compile_and_run_raw_program(script.to_string());
        assert!(result.is_ok());
    }
}
