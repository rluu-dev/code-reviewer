use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::parser::{RustSymbolCollector, SymbolCollector, SymbolCollectorType, SymbolType};

// Indexer uses a specific language parser to index all defined symbols mapped
// to their respective files and can also be used to find which symbols all files
// contain.
pub struct Indexer {
    pub symbol_to_file: HashMap<String, String>,
    pub file_to_symbols: HashMap<String, Vec<String>>,
    collectors: HashMap<SymbolCollectorType, RustSymbolCollector>,
}

impl Indexer {
    pub fn new() -> Self {
        Self {
            symbol_to_file: HashMap::new(),
            file_to_symbols: HashMap::new(),
            collectors: HashMap::new(),
        }
    }

    pub fn add_collector(
        &mut self,
        collector_type: SymbolCollectorType,
        collector: RustSymbolCollector,
    ) {
        self.collectors.insert(collector_type, collector);
    }

    pub fn index_files(&mut self, root_dir: &Path) -> Result<(), String> {
        if !root_dir.is_dir() {
            return Err("Root directory is not a directory".to_string());
        }

        for entry_result in fs::read_dir(root_dir).map_err(|e| e.to_string())? {
            let entry = entry_result.map_err(|e| e.to_string())?;
            let entry_path = entry.path();

            if entry_path.is_dir() {
                println!("Directory: {}", entry_path.display());
                self.index_files(&entry_path)?; // Recursive call for subdirectories
            } else {
                println!("File: {}", entry_path.display());
                // Only process files with supported extensions
                if let Some(file_path_str) = entry_path.to_str() {
                    if let Err(e) = self.index_file(file_path_str) {
                        eprintln!("Failed to index file {}: {}", entry_path.display(), e);
                    }
                }
            }
        }

        Ok(())
    }

    pub fn index_file(&mut self, file_path: &str) -> Result<(), String> {
        let file_content = std::fs::read_to_string(file_path)
            .map_err(|e| format!("Failed to read file {}: {}", file_path, e))?;
        let extension =
            get_extension_from_path(file_path).ok_or("Failed to get extension from path")?;

        let collector_type = SymbolCollectorType::from_extension(&extension)?;

        // Create a new collector for each file to avoid symbol pollution
        let mut collector = collector_type.new_collector()?;
        collector.parse(&file_content)?;

        for symbol in collector.get_all_symbols(SymbolType::Defined) {
            self.symbol_to_file
                .insert(symbol.clone(), file_path.to_string());
            self.file_to_symbols
                .entry(file_path.to_string())
                .or_insert(Vec::new())
                .push(symbol.clone());
        }

        Ok(())
    }
}

fn get_extension_from_path(file_path: &str) -> Option<String> {
    Path::new(file_path)
        .extension()
        .and_then(|ext| ext.to_str().map(|s| s.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_index_file_with_valid_rust() -> Result<(), String> {
        let mut indexer = Indexer::new();
        let test_file = "testdata/rust/sample_rust.rs";

        // Verify test file exists
        assert!(Path::new(test_file).exists(), "Test file should exist");

        // Index the test file
        indexer.index_file(test_file)?;

        // Verify symbols were indexed
        assert!(
            !indexer.symbol_to_file.is_empty(),
            "Should have indexed symbols"
        );
        assert!(
            !indexer.file_to_symbols.is_empty(),
            "Should have file to symbols mapping"
        );

        // Check specific symbols that should be in our test file
        let expected_symbols = [
            "DataProcessor",
            "User",
            "Status",
            "create_user_map",
            "calculate_score",
            "main",
        ];

        for symbol in &expected_symbols {
            assert!(
                indexer.symbol_to_file.contains_key(*symbol),
                "Symbol '{}' should be indexed",
                symbol
            );

            let file_path = indexer
                .symbol_to_file
                .get(*symbol)
                .expect("Symbol should have associated file");
            assert_eq!(file_path, test_file, "Symbol should map to test file");
        }

        // Verify file to symbols mapping
        let file_symbols = indexer
            .file_to_symbols
            .get(test_file)
            .expect("Test file should have symbols");
        assert!(
            !file_symbols.is_empty(),
            "File should have associated symbols"
        );

        // Verify all expected symbols are in the file's symbol list
        for symbol in expected_symbols {
            assert!(
                file_symbols.contains(&symbol.to_string()),
                "File symbols should contain '{}'",
                symbol
            );
        }

        println!("File to symbols: {:?}", indexer.file_to_symbols);
        println!("Symbol to file: {:?}", indexer.symbol_to_file);

        Ok(())
    }

    #[test]
    fn test_index_file_with_nonexistent_file() {
        let mut indexer = Indexer::new();
        let result = indexer.index_file("nonexistent_file.rs");
        assert!(result.is_err(), "Should fail when file doesn't exist");
    }

    #[test]
    fn test_index_file_with_unsupported_extension() {
        let mut indexer = Indexer::new();

        // Create a temporary file with unsupported extension
        let temp_file = "testdata/rust/temp.txt";
        std::fs::write(temp_file, "some content").unwrap();

        let result = indexer.index_file(temp_file);
        assert!(result.is_err(), "Should fail with unsupported extension");

        // Clean up
        std::fs::remove_file(temp_file).unwrap();
    }

    #[test]
    fn test_add_collector() {
        let mut indexer = Indexer::new();
        let collector = RustSymbolCollector::new().unwrap();

        indexer.add_collector(SymbolCollectorType::Rust, collector);

        assert!(
            indexer.collectors.contains_key(&SymbolCollectorType::Rust),
            "Should have Rust collector after adding it"
        );
    }

    #[test]
    fn test_new_indexer() {
        let indexer = Indexer::new();

        assert!(
            indexer.symbol_to_file.is_empty(),
            "New indexer should have empty symbol_to_file"
        );
        assert!(
            indexer.file_to_symbols.is_empty(),
            "New indexer should have empty file_to_symbols"
        );
        assert!(
            indexer.collectors.is_empty(),
            "New indexer should have empty collectors"
        );
    }

    #[test]
    fn test_index_files() -> Result<(), String> {
        let mut indexer = Indexer::new();
        let test_dir = Path::new("testdata");

        // Verify test directory exists
        assert!(test_dir.is_dir(), "Test directory should exist");

        // Index all files in the test directory
        indexer.index_files(test_dir)?;

        // Should have indexed at least the sample_rust.rs file
        assert!(
            !indexer.symbol_to_file.is_empty(),
            "Should have indexed symbols from test files"
        );
        assert!(
            !indexer.file_to_symbols.is_empty(),
            "Should have file to symbols mapping"
        );

        // Check that our test files were indexed
        let expected_files = [
            "testdata/rust/sample_rust.rs",
            "testdata/rust/calculator.rs",
            "testdata/rust/logger.rs",
            "testdata/rust/utils.rs",
        ];

        for test_file in &expected_files {
            assert!(
                indexer.file_to_symbols.contains_key(*test_file),
                "Test file {} should be in the file_to_symbols mapping",
                test_file
            );
        }

        // Print out the relevant maps for inspection
        println!("\n=== INDEXER RESULTS ===");
        println!("\nSymbol to File mapping:");
        for (symbol, file) in &indexer.symbol_to_file {
            println!("  {} -> {}", symbol, file);
        }

        println!("\nFile to Symbols mapping:");
        for (file, symbols) in &indexer.file_to_symbols {
            println!("  {} -> {:?}", file, symbols);
        }

        println!("\nTotal symbols indexed: {}", indexer.symbol_to_file.len());
        println!("Total files indexed: {}", indexer.file_to_symbols.len());

        Ok(())
    }

    #[test]
    fn test_index_files_with_nonexistent_dir() {
        let mut indexer = Indexer::new();
        let result = indexer.index_files(Path::new("nonexistent_dir"));
        assert!(result.is_err(), "Should fail when directory doesn't exist");
    }

    #[test]
    fn test_different_files_have_different_symbols() -> Result<(), String> {
        let mut indexer = Indexer::new();

        // Index two different files
        indexer.index_file("testdata/rust/different_symbols1.rs")?;
        indexer.index_file("testdata/rust/different_symbols2.rs")?;

        // Get symbols from each file
        let different_symbols1_symbols = indexer
            .file_to_symbols
            .get("testdata/rust/different_symbols1.rs")
            .expect("Different symbols 1 file should have symbols");
        let different_symbols2_symbols = indexer
            .file_to_symbols
            .get("testdata/rust/different_symbols2.rs")
            .expect("Different symbols 2 file should have symbols");

        // Verify they have different symbols
        assert_ne!(
            different_symbols1_symbols, different_symbols2_symbols,
            "Different files should have different symbols"
        );

        // Verify no symbol overlap (they should be completely different)
        let different_symbols1_set: std::collections::HashSet<_> =
            different_symbols1_symbols.iter().collect();
        let different_symbols2_set: std::collections::HashSet<_> =
            different_symbols2_symbols.iter().collect();
        let intersection: std::collections::HashSet<_> = different_symbols1_set
            .intersection(&different_symbols2_set)
            .collect();

        assert!(
            intersection.is_empty(),
            "Different files should not share symbols: {:?}",
            intersection
        );

        println!(
            "Different symbols 1 file symbols: {:?}",
            different_symbols1_symbols
        );
        println!(
            "Different symbols 2 file symbols: {:?}",
            different_symbols2_symbols
        );

        Ok(())
    }
}
