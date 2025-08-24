use tree_sitter::{Node, Parser};
use tree_sitter_rust;

// SymbolType
pub enum SymbolType {
    All,
    Defined,
    Called,
}

// SymbolCollector trait since we need to support multiple languages,
// that should all have the same behavior.
// We want to keep this interface slim and let each SymbolCollector implement
// the helpers each need. So we only handle the case of constructing a new
// symbol collector, parsing the input, and then returning all symbols.
pub trait SymbolCollector: Sized {
    fn new() -> Result<Self, String>;
    fn parse(&mut self, code: &str) -> Result<(), String>;
    fn get_all_symbols(&self, symbol_type: SymbolType) -> Vec<String>;
}

// SymbolCollectorType is a type that represents the type of symbol collector
// we want to use.
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub enum SymbolCollectorType {
    Rust,
    Python,
    Typescript,
    Golang,
}

// Extension constants.
const RUST_EXTENSION: &str = "rs";
const PYTHON_EXTENSION: &str = "py";
const TYPESCRIPT_EXTENSION: &str = "ts";
const GOLANG_EXTENSION: &str = "go";

impl SymbolCollectorType {
    pub fn from_extension(extension: &str) -> Result<SymbolCollectorType, String> {
        match extension {
            RUST_EXTENSION => Ok(SymbolCollectorType::Rust),
            PYTHON_EXTENSION => Ok(SymbolCollectorType::Python),
            TYPESCRIPT_EXTENSION => Ok(SymbolCollectorType::Typescript),
            GOLANG_EXTENSION => Ok(SymbolCollectorType::Golang),
            _ => Err(format!("Unsupported extension: {}", extension)),
        }
    }

    pub fn new_collector(self) -> Result<RustSymbolCollector, String> {
        match self {
            SymbolCollectorType::Rust => RustSymbolCollector::new(),
            _ => Err(format!("Unsupported collector type: {:?}", self)),
        }
    }
}

/// Simple visitor to collect symbols from Rust code
pub struct RustSymbolCollector {
    parser: Parser,
    structs: Vec<String>,
    enums: Vec<String>,
    traits: Vec<String>,
    functions_with_params: Vec<(String, Vec<(String, String)>)>, // (function_name, [(param_name, param_type)])
    explicit_types: Vec<String>, // Types used in explicit type annotations like `let x: Type = ...`
    called_function_names: Vec<String>, // Names of functions that are called in the code
    macro_calls: Vec<String>,    // Names of macros that are called like println!, format!, etc.
    modules: Vec<String>,        // Module names
}

// Custom implementation hiding the parser
impl std::fmt::Debug for RustSymbolCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustSymbolCollector")
            .field("structs", &self.structs)
            .field("enums", &self.enums)
            .field("traits", &self.traits)
            .field("functions_with_params", &self.functions_with_params)
            .field("explicit_types", &self.explicit_types)
            .field("called_function_names", &self.called_function_names)
            .field("macro_calls", &self.macro_calls)
            .field("modules", &self.modules)
            .finish()
    }
}

impl SymbolCollector for RustSymbolCollector {
    fn new() -> Result<Self, String> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .map_err(|e| format!("Failed to set language: {}", e))?;
        Ok(Self {
            parser,
            structs: Vec::new(),
            enums: Vec::new(),
            traits: Vec::new(),
            functions_with_params: Vec::new(),
            explicit_types: Vec::new(),
            called_function_names: Vec::new(),
            macro_calls: Vec::new(),
            modules: Vec::new(),
        })
    }

    fn get_all_symbols(&self, symbol_type: SymbolType) -> Vec<String> {
        let mut all = Vec::new();
        match symbol_type {
            SymbolType::All => {
                all.extend(
                    self.functions_with_params
                        .iter()
                        .map(|(name, _)| name.clone()),
                );
                all.extend(self.structs.iter().cloned());
                all.extend(self.enums.iter().cloned());
                all.extend(self.traits.iter().cloned());
                all.extend(self.explicit_types.iter().cloned());
                all.extend(self.called_function_names.iter().cloned());
                all.extend(self.macro_calls.iter().cloned());
            }
            SymbolType::Defined => {
                all.extend(
                    self.functions_with_params
                        .iter()
                        .map(|(name, _)| name.clone()),
                );
                all.extend(self.structs.iter().cloned());
                all.extend(self.enums.iter().cloned());
                all.extend(self.traits.iter().cloned());
            }
            SymbolType::Called => {
                all.extend(self.called_function_names.iter().cloned());
                all.extend(self.macro_calls.iter().cloned());
            }
        }
        all
    }

    fn parse(&mut self, code: &str) -> Result<(), String> {
        let tree = self
            .parser
            .parse(code, None)
            .ok_or("Failed to parse code")?;
        let root_node = tree.root_node();

        self.collect_symbols(root_node, code, &tree);
        Ok(())
    }
}

impl RustSymbolCollector {
    // collect_symbols is a helper to get all the symbols relevant to Rust.
    fn collect_symbols(&mut self, node: Node, source: &str, tree: &tree_sitter::Tree) {
        self.collect_symbols_with_context(node, source, tree, &mut Vec::new());
    }

    // collect_symbols_with_context tracks the context hierarchy while collecting symbols
    fn collect_symbols_with_context(
        &mut self,
        node: Node,
        source: &str,
        tree: &tree_sitter::Tree,
        context_stack: &mut Vec<String>,
    ) {
        let current_context = if context_stack.is_empty() {
            "".to_string()
        } else {
            context_stack.join("::")
        };

        match node.kind() {
            "mod_item" => {
                if let Some(ident) = self.find_identifier_in_node(node, source, tree) {
                    self.modules.push(ident.clone());
                    context_stack.push(ident);
                    // Recursively visit children with updated context
                    for child in node.children(&mut tree.walk()) {
                        self.collect_symbols_with_context(child, source, tree, context_stack);
                    }
                    context_stack.pop();
                    return;
                }
            }
            "impl_item" => {
                // Handle impl blocks - could be impl Type or impl Trait for Type
                let impl_context = self.extract_impl_context(node, source, tree);
                context_stack.push(impl_context);

                // Recursively visit children with updated context
                for child in node.children(&mut tree.walk()) {
                    self.collect_symbols_with_context(child, source, tree, context_stack);
                }
                context_stack.pop();
                return;
            }
            "function_item" => {
                // Find the identifier (function name) in the function
                if let Some(ident) = self.find_identifier_in_node(node, source, tree) {
                    // Collect function parameters
                    let params = self.collect_function_parameters(node, source, tree);

                    // Create the full context path for the function
                    let full_function_name = if current_context.is_empty() {
                        ident
                    } else {
                        format!("{}::{}", current_context, ident)
                    };

                    self.functions_with_params
                        .push((full_function_name, params));
                }
            }
            "struct_item" => {
                // Find the identifier (struct name) in the struct
                if let Some(ident) = self.find_identifier_in_node(node, source, tree) {
                    self.structs.push(ident);
                }
            }
            "enum_item" => {
                // Find the identifier (enum name) in the enum
                if let Some(ident) = self.find_identifier_in_node(node, source, tree) {
                    self.enums.push(ident);
                }
            }
            "trait_item" => {
                // Find the identifier (trait name) in the trait
                if let Some(ident) = self.find_identifier_in_node(node, source, tree) {
                    self.traits.push(ident);
                }
            }
            "let_declaration" => {
                // Capture explicit type annotations like `let x: Type = ...`
                if let Some(typ) = self.find_explicit_type_in_let(node, source, tree) {
                    self.explicit_types.push(typ);
                }
            }
            "call_expression" => {
                // Capture function calls like `sqrt()`, `powi(2)`, etc.
                if let Some(func_name) = self.find_called_function_name(node, source, tree) {
                    self.called_function_names.push(func_name);
                }
            }
            "macro_invocation" => {
                // Capture macro calls like `println!`, `format!`, etc.
                if let Some(macro_name) = self.find_macro_name(node, source, tree) {
                    self.macro_calls.push(macro_name);
                }
            }
            _ => {}
        }

        // Recursively visit all children
        for child in node.children(&mut tree.walk()) {
            self.collect_symbols_with_context(child, source, tree, context_stack);
        }
    }

    // extract_impl_context extracts the context from an impl block
    fn extract_impl_context(&self, node: Node, source: &str, tree: &tree_sitter::Tree) -> String {
        let mut context_parts = Vec::new();

        for child in node.children(&mut tree.walk()) {
            match child.kind() {
                "trait_bounds" => {
                    // This is an impl Trait for Type
                    if let Some(trait_name) = self.find_identifier_in_node(child, source, tree) {
                        context_parts.push(trait_name);
                    }
                }
                "type_identifier" => {
                    // This is the type being implemented
                    let type_name = child.utf8_text(source.as_bytes()).unwrap();
                    context_parts.push(type_name.to_string());
                }
                _ => {}
            }
        }

        if context_parts.is_empty() {
            "impl".to_string()
        } else {
            context_parts.join("::")
        }
    }

    // find_identifier_in_node is a helper to find the identifier in a node.
    fn find_identifier_in_node(
        &self,
        node: Node,
        source: &str,
        tree: &tree_sitter::Tree,
    ) -> Option<String> {
        // Search recursively for the first identifier in this node
        if node.kind() == "identifier" || node.kind() == "type_identifier" {
            return Some(node.utf8_text(source.as_bytes()).unwrap().to_string());
        }

        for child in node.children(&mut tree.walk()) {
            if let Some(ident) = self.find_identifier_in_node(child, source, tree) {
                return Some(ident);
            }
        }

        None
    }

    // collect_function_parameters is a helper to collect function parameters and their types.
    fn collect_function_parameters(
        &self,
        node: Node,
        source: &str,
        tree: &tree_sitter::Tree,
    ) -> Vec<(String, String)> {
        let mut params = Vec::new();

        // Look for parameters node
        for child in node.children(&mut tree.walk()) {
            if child.kind() == "parameters" {
                // Look for parameter nodes within parameters
                for param in child.children(&mut tree.walk()) {
                    if param.kind() == "parameter" {
                        let mut param_name = None;
                        let mut param_type = None;

                        // Extract parameter name and type
                        for param_child in param.children(&mut tree.walk()) {
                            match param_child.kind() {
                                "identifier" => {
                                    param_name = Some(
                                        param_child
                                            .utf8_text(source.as_bytes())
                                            .unwrap()
                                            .to_string(),
                                    );
                                }
                                "type_identifier" | "primitive_type" | "reference_type" => {
                                    param_type = Some(
                                        param_child
                                            .utf8_text(source.as_bytes())
                                            .unwrap()
                                            .to_string(),
                                    );
                                }
                                _ => {}
                            }
                        }

                        // If we found both name and type, add to params
                        if let (Some(name), Some(typ)) = (param_name, param_type) {
                            params.push((name, typ));
                        }
                    }
                }
                break;
            }
        }

        params
    }

    // find_explicit_type_in_let is a helper to find explicit type annotations in let declarations.
    fn find_explicit_type_in_let(
        &self,
        node: Node,
        source: &str,
        tree: &tree_sitter::Tree,
    ) -> Option<String> {
        // Look for type annotation in let declaration
        for child in node.children(&mut tree.walk()) {
            if child.kind() == "type_identifier"
                || child.kind() == "primitive_type"
                || child.kind() == "reference_type"
            {
                return Some(child.utf8_text(source.as_bytes()).unwrap().to_string());
            }
            // For reference types like &Point, we need to look deeper
            if child.kind() == "reference_type" {
                for ref_child in child.children(&mut tree.walk()) {
                    if ref_child.kind() == "type_identifier" {
                        return Some(format!(
                            "&{}",
                            ref_child.utf8_text(source.as_bytes()).unwrap()
                        ));
                    }
                }
            }
        }
        None
    }

    // find_called_function_name is a helper to find the name of a called function.
    fn find_called_function_name(
        &self,
        node: Node,
        source: &str,
        tree: &tree_sitter::Tree,
    ) -> Option<String> {
        // Look for the function identifier in the call expression
        for child in node.children(&mut tree.walk()) {
            if child.kind() == "identifier" {
                return Some(child.utf8_text(source.as_bytes()).unwrap().to_string());
            }
            // For method calls like `x.sqrt()`, look for the method name
            if child.kind() == "field_expression" {
                for field_child in child.children(&mut tree.walk()) {
                    if field_child.kind() == "field_identifier" {
                        return Some(
                            field_child
                                .utf8_text(source.as_bytes())
                                .unwrap()
                                .to_string(),
                        );
                    }
                }
            }
        }
        None
    }

    // find_macro_name is a helper to find the name of a macro being called.
    fn find_macro_name(
        &self,
        node: Node,
        source: &str,
        tree: &tree_sitter::Tree,
    ) -> Option<String> {
        // Look for the macro identifier in the macro invocation
        for child in node.children(&mut tree.walk()) {
            if child.kind() == "identifier" {
                return Some(child.utf8_text(source.as_bytes()).unwrap().to_string());
            }
        }
        None
    }
}

/// Simple function to demonstrate the parser
pub fn demo_parser() -> Result<(), String> {
    let sample_code = r#"
        pub trait Display {
            fn display(&self) -> String;
        }

        pub enum Status {
            Active,
            Inactive,
        }

        pub struct User {
            name: String,
            age: u32,
        }

        pub fn create_user(name: String, age: u32) -> User {
            User { name, age }
        }

        pub fn get_user_age(user: &User) -> u32 {
            user.age
        }

        impl Display for User {
            fn display(&self) -> String {
                format!("User: {} ({})", self.name, self.age)
            }
        }
    "#;

    let collector_type = SymbolCollectorType::from_extension("rs")?;
    let mut collector = collector_type.new_collector()?;
    collector.parse(sample_code)?;
    let symbols = collector;

    println!("Found symbols:");
    println!("Functions with params: {:?}", symbols.functions_with_params);
    println!("Structs: {:?}", symbols.structs);
    println!("Enums: {:?}", symbols.enums);
    println!("Traits: {:?}", symbols.traits);
    println!("Explicit types: {:?}", symbols.explicit_types);
    println!("Called function names: {:?}", symbols.called_function_names);
    println!("Macro calls: {:?}", symbols.macro_calls);
    println!(
        "All symbols: {:?}",
        symbols.get_all_symbols(SymbolType::All)
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rust_code() {
        let sample_code = r#"
            pub trait Geometry {
                fn area(&self) -> f64;
                fn perimeter(&self) -> f64;
            }

            pub enum Status {
                Active,
                Inactive,
            }

            pub struct Point {
                x: f64,
                y: f64,
            }

            pub fn distance(p1: &Point, p2: &Point) -> f64 {
                let p3: &Point = &Point { x: 1.0, y: 2.0 };
                println!("p3: {:?}", p3);
                ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2)).sqrt()
            }
        "#;

        println!("Sample code: {}", sample_code);

        let collector_type = SymbolCollectorType::from_extension("rs").unwrap();
        let mut collector = collector_type.new_collector().unwrap();
        collector.parse(sample_code).unwrap();

        println!("Symbols: {:?}", collector);
        assert_eq!(collector.structs, vec!["Point"]);
        assert_eq!(collector.functions_with_params.len(), 1);
        assert_eq!(collector.functions_with_params[0].0, "distance");
        assert_eq!(collector.enums, vec!["Status"]);
        assert_eq!(collector.traits, vec!["Geometry"]);
        assert!(collector.explicit_types.contains(&"&Point".to_string()));
        assert!(
            collector
                .called_function_names
                .contains(&"sqrt".to_string())
        );
        assert!(
            collector
                .called_function_names
                .contains(&"powi".to_string())
        );
        assert!(collector.macro_calls.contains(&"println".to_string()));
    }

    #[test]
    fn test_parse_rust_code_with_context() {
        let sample_code = r#"
            mod geometry {
                pub trait Shape {
                    fn area(&self) -> f64;
                }

                pub struct Circle {
                    radius: f64,
                }

                impl Shape for Circle {
                    fn area(&self) -> f64 {
                        std::f64::consts::PI * self.radius * self.radius
                    }
                }

                impl Circle {
                    pub fn new(radius: f64) -> Self {
                        Circle { radius }
                    }
                }
            }

            mod utils {
                pub fn calculate_distance(p1: (f64, f64), p2: (f64, f64)) -> f64 {
                    let dx = p2.0 - p1.0;
                    let dy = p2.1 - p1.1;
                    (dx * dx + dy * dy).sqrt()
                }
            }
        "#;

        let collector_type = SymbolCollectorType::from_extension("rs").unwrap();
        let mut collector = collector_type.new_collector().unwrap();
        collector.parse(sample_code).unwrap();

        println!("Enhanced context test - Symbols: {:?}", collector);

        // Test basic symbols
        assert_eq!(collector.traits, vec!["Shape"]);
        assert_eq!(collector.structs, vec!["Circle"]);
        assert_eq!(collector.functions_with_params.len(), 3); // area, new, calculate_distance

        // Test context paths in function names
        let function_names: Vec<&str> = collector
            .functions_with_params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert!(function_names.contains(&"geometry::Shape::Circle::area"));
        assert!(function_names.contains(&"geometry::Circle::new"));
        assert!(function_names.contains(&"utils::calculate_distance"));

        // Test called functions
        assert!(
            collector
                .called_function_names
                .contains(&"sqrt".to_string())
        );
    }

    #[test]
    fn test_empty_code() {
        let collector_type = SymbolCollectorType::from_extension("rs").unwrap();
        let mut collector = collector_type.new_collector().unwrap();
        collector.parse("").unwrap();

        assert_eq!(collector.functions_with_params.len(), 0);
        assert_eq!(collector.structs.len(), 0);
        assert_eq!(collector.enums.len(), 0);
        assert_eq!(collector.traits.len(), 0);
    }
}
