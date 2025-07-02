// src/syntax_parser.rs

use regex::Regex;

pub struct SyntaxParser {
    math_operators: Vec<(Regex, &'static str)>,
    number_literal_re: Regex,
}

impl SyntaxParser {
    pub fn new() -> Self {
        let math_operators = vec![
            (Regex::new(r"\(\s*\+\s+").unwrap(), "(decimal-add "),
            (Regex::new(r"\(\s*-\s+").unwrap(), "(decimal-sub "),
            (Regex::new(r"\(\s*\*\s+").unwrap(), "(decimal-mul "),
            (Regex::new(r"\(\s*/\s+").unwrap(), "(decimal-div "),
            (Regex::new(r"\(\s*\^\s+").unwrap(), "(decimal-pow "),
            (Regex::new(r"\(\s*\*\*\s+").unwrap(), "(decimal-pow "),
            (Regex::new(r"\(\s*pow\s+").unwrap(), "(decimal-pow "),
            (Regex::new(r"\(\s*sqrt\s+").unwrap(), "(decimal-sqrt "),
            (Regex::new(r"\(\s*ln\s+").unwrap(), "(decimal-ln "),
            (Regex::new(r"\(\s*log\s+").unwrap(), "(decimal-ln "),
            (Regex::new(r"\(\s*log10\s+").unwrap(), "(decimal-log10 "),
            (Regex::new(r"\(\s*exp\s+").unwrap(), "(decimal-exp "),
            (Regex::new(r"\(\s*sin\s+").unwrap(), "(decimal-sin "),
            (Regex::new(r"\(\s*cos\s+").unwrap(), "(decimal-cos "),
            (Regex::new(r"\(\s*tan\s+").unwrap(), "(decimal-tan "),
            (Regex::new(r"\(\s*>\s+").unwrap(), "(decimal-gt "),
            (Regex::new(r"\(\s*<\s+").unwrap(), "(decimal-lt "),
            (Regex::new(r"\(\s*=\s+").unwrap(), "(decimal-eq "),
            (Regex::new(r"\(\s*>=\s+").unwrap(), "(decimal-gte "),
            (Regex::new(r"\(\s*<=\s+").unwrap(), "(decimal-lte "),
            (Regex::new(r"\(\s*abs\s+").unwrap(), "(decimal-abs "),
            (Regex::new(r"\(\s*min\s+").unwrap(), "(decimal-min "),
            (Regex::new(r"\(\s*max\s+").unwrap(), "(decimal-max "),
            (Regex::new(r"\(\s*round\s+").unwrap(), "(decimal-round "),
        ];

        SyntaxParser {
            number_literal_re: Regex::new(r#"(?<!")(-?\d+\.?\d*(?:[eE][+-]?\d+)?)(?!")"#).unwrap(),
            math_operators,
        }
    }

    pub fn parse(&self, script: &str, _current_table: &str) -> String {
        let mut transformed = script.to_string();

        transformed = self.convert_numbers_to_strings(&transformed);
        transformed = self.replace_math_functions(&transformed);
        transformed = self.replace_variable_references(&transformed);

        transformed
    }

    fn convert_numbers_to_strings(&self, script: &str) -> String {
        self.number_literal_re.replace_all(script, |caps: &regex::Captures| {
            format!("\"{}\"", &caps[1])
        }).to_string()
    }

    fn replace_math_functions(&self, script: &str) -> String {
        let mut result = script.to_string();

        for (pattern, replacement) in &self.math_operators {
            result = pattern.replace_all(&result, *replacement).to_string();
        }

        result
    }

    fn replace_variable_references(&self, script: &str) -> String {
        let var_re = Regex::new(r"\$(\w+)").unwrap();
        var_re.replace_all(script, |caps: &regex::Captures| {
            format!("(get-var \"{}\")", &caps[1])
        }).to_string()
    }
}

impl Default for SyntaxParser {
    fn default() -> Self {
        Self::new()
    }
}
