use crate::git;
use crate::git::{LineChange, LineChangeType};
use crate::parser::{SymbolCollector, SymbolCollectorType, SymbolType};
use std::collections::HashMap;

// FileChanges is a struct that contains the segmented file changes for a given file.
#[derive(Clone)]
pub struct FileChanges {
    pub file_path: String,
    pub context_file_paths: Vec<String>,
    pub changes: SegmentedLineChanges,
}

// SegmentedLineChanges is a struct that contains the line changes based on
// addition, removal, or modification.
#[derive(Debug, Clone)]
pub struct SegmentedLineChanges {
    pub added_changes: Vec<LineChange>,
    pub removed_changes: Vec<LineChange>,
    pub modified_changes: Vec<(LineChange, LineChange)>,
}

impl SegmentedLineChanges {
    // new creates a new SegmentedLineChanges struct.
    pub fn new() -> Self {
        Self {
            added_changes: Vec::new(),
            removed_changes: Vec::new(),
            modified_changes: Vec::new(),
        }
    }
}

// get_context_file_paths_for_changes analyzes the diff lines to find called symbols
// and returns the set of files that should be included for context.
fn get_context_file_paths_for_changes(
    changes: &[LineChange],
    symbol_to_file: &HashMap<String, String>,
) -> Vec<String> {
    use std::collections::HashSet;

    let mut context_files = HashSet::new();

    for change in changes {
        // Only process added and modified lines as they contain the new code
        match change.change_type {
            LineChangeType::Added => {
                let called_symbols = extract_called_symbols_from_line(&change.content);
                for symbol in called_symbols {
                    if let Some(file_path) = symbol_to_file.get(&symbol) {
                        context_files.insert(file_path.clone());
                    }
                }
            }
            LineChangeType::Removed => {
                // For removed lines, we might want to check if they're removing calls
                // but generally we focus on new code for context
            }
            LineChangeType::Context => {
                // Context lines might contain function calls that are relevant
                let called_symbols = extract_called_symbols_from_line(&change.content);
                for symbol in called_symbols {
                    if let Some(file_path) = symbol_to_file.get(&symbol) {
                        context_files.insert(file_path.clone());
                    }
                }
            }
        }
    }

    context_files.into_iter().collect()
}

// extract_called_symbols_from_line parses a line of code to find potential function calls
// and other symbols that might need context files using the existing parser infrastructure.
fn extract_called_symbols_from_line(line: &str) -> Vec<String> {
    // Try to create a Rust parser to extract called symbols
    if let Ok(collector_type) = SymbolCollectorType::from_extension("rs") {
        if let Ok(mut collector) = collector_type.new_collector() {
            // Parse the single line to extract called symbols
            if let Ok(()) = collector.parse(line) {
                return collector.get_all_symbols(SymbolType::Called);
            }
        }
    }

    // Fallback to simple text-based extraction if parsing fails
    let mut symbols = Vec::new();

    // Simple heuristic: look for function calls with parentheses
    let words: Vec<&str> = line.split_whitespace().collect();

    for word in words {
        let cleaned = word.trim_matches(|c| !char::is_alphanumeric(c) && c != '_');
        if !cleaned.is_empty() && cleaned.len() > 1 {
            // Check if this looks like a function call (followed by parentheses in the original)
            if word.contains('(') && word.contains(cleaned) {
                symbols.push(cleaned.to_string());
            }
            // Also check for method calls with dot notation
            else if word.contains('.') {
                let parts: Vec<&str> = word.split('.').collect();
                if parts.len() > 1 {
                    symbols.push(
                        parts[1]
                            .trim_matches(|c| !char::is_alphanumeric(c) && c != '_')
                            .to_string(),
                    );
                }
            }
        }
    }

    symbols
}

// get_segmented_file_changes segments the line changes by type for better review focus.
// This also makes it so that have structured changes to pass into the LLM later.
pub fn get_segmented_file_changes(
    symbol_to_file: &HashMap<String, String>,
    diff_result: &git::DiffResult,
) -> Vec<FileChanges> {
    let mut file_changes = Vec::<FileChanges>::new();

    for entry in diff_result.entries.iter() {
        let mut segmented_changes = SegmentedLineChanges::new();

        // Group changes by type for better review focus
        let mut added_lines = Vec::new();
        let mut removed_lines = Vec::new();
        let mut modified_lines = Vec::new();

        // Track consecutive removals to identify modifications
        let mut last_removal: Option<&git::LineChange> = None;

        for change in entry.changes.iter() {
            match change.change_type {
                LineChangeType::Added => {
                    if let Some(removal) = last_removal.take() {
                        // If we have a removal followed by an addition, it's likely a modification.
                        // Use this heuristic to determine if a change is a modification.
                        modified_lines.push((removal, change));
                    } else {
                        added_lines.push(change);
                    }
                }
                LineChangeType::Removed => {
                    last_removal = Some(change);
                }
                LineChangeType::Context => {
                    // If we had a pending removal and hit context, it's a pure removal
                    if let Some(removal) = last_removal.take() {
                        removed_lines.push(removal);
                    }
                }
            }
        }

        // Handle any remaining removal
        if let Some(removal) = last_removal {
            removed_lines.push(removal);
        }

        segmented_changes.added_changes = added_lines.iter().map(|&x| x.clone()).collect();
        segmented_changes.removed_changes = removed_lines.iter().map(|&x| x.clone()).collect();
        segmented_changes.modified_changes = modified_lines
            .iter()
            .map(|&(x, y)| (x.clone(), y.clone()))
            .collect();

        // Get context file paths based on the changes
        let context_file_paths = get_context_file_paths_for_changes(&entry.changes, symbol_to_file);

        file_changes.push(FileChanges {
            file_path: entry.file_path.clone(),
            context_file_paths,
            changes: segmented_changes,
        });
    }
    file_changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{Changes, DiffEntry, DiffResult};

    #[test]
    fn test_get_context_file_paths_for_changes() {
        let mut symbol_to_file = HashMap::new();
        symbol_to_file.insert("calculate".to_string(), "src/calculator.rs".to_string());
        symbol_to_file.insert("format".to_string(), "src/utils.rs".to_string());
        symbol_to_file.insert("println".to_string(), "src/logger.rs".to_string());

        let changes = vec![
            LineChange {
                line_number: 1,
                content: "let result = calculate(5) + format!(\"value: {}\", 10);".to_string(),
                change_type: LineChangeType::Added,
            },
            LineChange {
                line_number: 2,
                content: "println!(\"Result: {}\", result);".to_string(),
                change_type: LineChangeType::Added,
            },
        ];

        let context_files = get_context_file_paths_for_changes(&changes, &symbol_to_file);

        // Should find the called symbols: calculate, format, println
        assert_eq!(context_files.len(), 3);
        assert!(context_files.contains(&"src/calculator.rs".to_string()));
        assert!(context_files.contains(&"src/utils.rs".to_string()));
        assert!(context_files.contains(&"src/logger.rs".to_string()));
    }

    #[test]
    fn test_extract_called_symbols_from_line() {
        let line = "let result = calculate(5) + format!(\"value: {}\", 10);";
        let symbols = extract_called_symbols_from_line(line);

        // Should extract function calls: calculate, format
        assert!(symbols.contains(&"calculate".to_string()));
        assert!(symbols.contains(&"format".to_string()));
    }

    #[test]
    fn test_get_segmented_file_changes_with_context() {
        let mut symbol_to_file = HashMap::new();
        symbol_to_file.insert("calculate".to_string(), "src/calculator.rs".to_string());
        symbol_to_file.insert("format".to_string(), "src/utils.rs".to_string());

        let changes = vec![LineChange {
            line_number: 1,
            content: "let result = calculate(5);".to_string(),
            change_type: LineChangeType::Added,
        }];

        let entry = DiffEntry {
            file_path: "src/main.rs".to_string(),
            old_line_start: 0,
            old_line_count: 0,
            new_line_start: 1,
            new_line_count: 1,
            changes,
        };

        let diff_result = DiffResult {
            entries: vec![entry],
            change_type: Changes::Staged,
        };

        let file_changes = get_segmented_file_changes(&symbol_to_file, &diff_result);

        assert_eq!(file_changes.len(), 1);
        let file_change = &file_changes[0];
        assert_eq!(file_change.file_path, "src/main.rs");
        assert_eq!(file_change.context_file_paths.len(), 1);
        assert!(
            file_change
                .context_file_paths
                .contains(&"src/calculator.rs".to_string())
        );
    }
}
