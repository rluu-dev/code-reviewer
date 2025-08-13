use crate::git;
use crate::git::{LineChange, LineChangeType};

// FileChanges is a struct that contains the segmented file changes for a given file.
#[derive(Clone)]
pub struct FileChanges {
    pub file_path: String,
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

// get_segmented_file_changes segments the line changes by type for better review focus.
// This also makes it so that have structured changes to pass into the LLM later.
pub fn get_segmented_file_changes(diff_result: &git::DiffResult) -> Vec<FileChanges> {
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

        file_changes.push(FileChanges {
            file_path: entry.file_path.clone(),
            changes: segmented_changes,
        });
    }
    file_changes
}
