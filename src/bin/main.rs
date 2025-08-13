use code_reviewer::{config, git};
use git::LineChangeType;

struct FileChanges {
    file_path: String,
    changes: SegmentedLineChanges
}

#[derive(Debug, Clone)]
struct SegmentedLineChanges {
    added_changes: Vec<git::LineChange>,
    removed_changes: Vec<git::LineChange>,
    modified_changes: Vec<(git::LineChange, git::LineChange)>,
}

impl SegmentedLineChanges {
    fn new() -> Self {
        Self { added_changes: Vec::new(), removed_changes: Vec::new(), modified_changes: Vec::new() }
    }
}

// get_segmented_file_changes segments the line changes by type for better review focus.
// This also makes it so that have structured changes to pass into the LLM later.
fn get_segmented_file_changes(diff_result: &git::DiffResult) -> Vec<FileChanges> {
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
                },
                LineChangeType::Removed => {
                    last_removal = Some(change);
                },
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
        segmented_changes.modified_changes = modified_lines.iter().map(|&(x, y)| (x.clone(), y.clone())).collect();

        file_changes.push(FileChanges {
            file_path: entry.file_path.clone(),
            changes: segmented_changes,
        });
    }
    file_changes
}

// print_line_entries pretty prints the diff result.
fn print_line_entries(diff_result: &git::DiffResult) {
    let file_changes = get_segmented_file_changes(diff_result);
    for file_change in file_changes {
        println!("\nFile: {}", file_change.file_path);

        // Display reviewable changes
        if !file_change.changes.modified_changes.is_empty() {
            println!("\n  Modified Lines (potential refactoring opportunities):");
            for (old, new) in file_change.changes.modified_changes {
                println!("    Line {}: Removed: {}", old.line_number, old.content);
                println!("    Line {}: Added  : {}", new.line_number, new.content);
            }
        }

        if !file_change.changes.added_changes.is_empty() {
            println!("\n  Added Lines (review for implementation correctness):");
            for change in file_change.changes.added_changes {
                println!("    Line {}: {}", change.line_number, change.content);
            }
        }

        if !file_change.changes.removed_changes.is_empty() {
            println!("\n  Removed Lines (check for potential regressions):");
            for change in file_change.changes.removed_changes {
                println!("    Line {}: {}", change.line_number, change.content);
            }
        }
    }
}

fn main() -> Result<(), String> {
    let config = config::Config::new();
    
    let git = git::Git::new(config.changes);
    let diff_result = git.get_diff()?;
    
    println!("=== Code Review Changes ({:?}) ===", diff_result.change_type);
    
    if diff_result.entries.is_empty() {
        println!("No changes to review.");
    } else {
        print_line_entries(&diff_result);
    }
    
    Ok(())
}
