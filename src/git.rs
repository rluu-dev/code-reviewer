use clap::ValueEnum;
use std::fmt;
use std::fmt::Display;
use std::process::Command;

const DEFAULT_GIT_DIFF_COMMAND: &str = "git";
const LINE_NUMBER_MARKER: &str = "@@";
const ADDED_MARKER: char = '+';
const REMOVED_MARKER: char = '-';
const CONTEXT_MARKER: char = ' ';

#[derive(Debug, Clone, ValueEnum)]
pub enum Changes {
    All,
    Staged,
    Unstaged,
}

#[derive(Debug, Clone)]
pub enum LineChangeType {
    Added,
    Removed,
    Context,
}

#[derive(Debug, Clone)]
pub struct LineChange {
    pub line_number: u32,
    pub content: String,
    pub change_type: LineChangeType,
}

#[derive(Debug, Clone)]
pub struct DiffEntry {
    pub file_path: String,
    pub old_line_start: u32,
    pub old_line_count: u32,
    pub new_line_start: u32,
    pub new_line_count: u32,
    pub changes: Vec<LineChange>,
}

impl Display for LineChangeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[derive(Debug, Clone)]
pub struct DiffResult {
    pub entries: Vec<DiffEntry>,
    pub change_type: Changes,
}

impl ToString for Changes {
    fn to_string(&self) -> String {
        match self {
            Changes::All => "all".to_string(),
            Changes::Staged => "staged".to_string(),
            Changes::Unstaged => "unstaged".to_string(),
        }
    }
}

pub struct Git {
    command_name: String,
    changes: Changes,
    file_path_filter: String,
    repo_path: Option<String>,
}

impl Git {
    pub fn new(changes: Changes, file_filter: String) -> Self {
        Self {
            command_name: DEFAULT_GIT_DIFF_COMMAND.to_string(),
            changes: changes,
            file_path_filter: file_filter,
            repo_path: None,
        }
    }

    pub fn new_with_path(changes: Changes, file_filter: String, repo_path: String) -> Self {
        Self {
            command_name: DEFAULT_GIT_DIFF_COMMAND.to_string(),
            changes: changes,
            file_path_filter: file_filter,
            repo_path: Some(repo_path),
        }
    }

    pub fn get_diff(&self) -> Result<DiffResult, String> {
        match self.changes {
            Changes::All => {
                let mut all_entries = Vec::new();

                // Get unstaged changes
                let unstaged_diff = self.get_raw_diff(false)?;
                let unstaged_entries = self.parse_diff(&unstaged_diff)?;
                all_entries.extend(unstaged_entries);

                // Get staged changes
                let staged_diff = self.get_raw_diff(true)?;
                let staged_entries = self.parse_diff(&staged_diff)?;
                all_entries.extend(staged_entries);

                Ok(DiffResult {
                    entries: all_entries,
                    change_type: Changes::All,
                })
            }
            Changes::Staged => {
                let raw_diff = self.get_raw_diff(true)?;
                let entries = self.parse_diff(&raw_diff)?;
                Ok(DiffResult {
                    entries,
                    change_type: Changes::Staged,
                })
            }
            Changes::Unstaged => {
                let raw_diff = self.get_raw_diff(false)?;
                let entries = self.parse_diff(&raw_diff)?;
                Ok(DiffResult {
                    entries,
                    change_type: Changes::Unstaged,
                })
            }
        }
    }

    fn get_raw_diff(&self, staged: bool) -> Result<String, String> {
        let mut command = Command::new(&self.command_name);

        // Add -C flag if repo_path is specified
        if let Some(ref repo_path) = self.repo_path {
            command.arg("-C");
            command.arg(repo_path);
        }

        command.arg("diff");
        command.arg("--unified=3"); // Add more context lines
        if staged {
            command.arg("--staged");
        }

        // These need to be separate args, otherwise the "--" and
        // file filter won't be parsed and executed correctly.
        command.arg("--");
        command.arg(&self.file_path_filter);

        let output = command
            .output()
            .map_err(|e| format!("failed to run git diff: {}", e))?;

        let diff_output = String::from_utf8(output.stdout)
            .map_err(|e| format!("failed to convert git diff output to string: {}", e))?;

        Ok(diff_output)
    }

    fn parse_diff(&self, diff_text: &str) -> Result<Vec<DiffEntry>, String> {
        let mut entries = Vec::new();
        let lines: Vec<&str> = diff_text.lines().collect();
        let mut i = 0;

        while i < lines.len() {
            if lines[i].starts_with("diff --git") {
                // Extract file path from "diff --git a/file b/file"
                let mut file_path = if let Some(parts) = lines[i].split_whitespace().nth(3) {
                    parts.strip_prefix("b/").unwrap_or(parts).to_string()
                } else {
                    "unknown".to_string()
                };

                // If we have a repo_path, prepend it to make the file path absolute
                // Only if the file_path is not already absolute
                if let Some(ref repo_path) = self.repo_path {
                    use std::path::Path;
                    let path_obj = Path::new(&file_path);
                    if !path_obj.is_absolute() {
                        let path = Path::new(repo_path).join(&file_path);
                        file_path = path.to_string_lossy().to_string();
                    }
                }

                // Collect all hunks for this file
                let mut all_line_changes = Vec::new();
                i += 1;

                // Process all hunks for this file
                while i < lines.len() && !lines[i].starts_with("diff --git") {
                    if lines[i].starts_with(LINE_NUMBER_MARKER) {
                        // Parse @@ -old_start,old_count +new_start,new_count @@
                        let hunk_header = lines[i];
                        let (old_line_start, _, new_line_start, _) =
                            self.parse_hunk_header(hunk_header)?;

                        // Collect the diff content for this hunk with line numbers
                        i += 1;
                        let mut current_old_line = old_line_start;
                        let mut current_new_line = new_line_start;

                        while i < lines.len()
                            && !lines[i].starts_with("diff --git")
                            && !lines[i].starts_with(LINE_NUMBER_MARKER)
                        {
                            let line = lines[i];
                            if let Some(first_char) = line.chars().next() {
                                match first_char {
                                    ADDED_MARKER => {
                                        all_line_changes.push(LineChange {
                                            line_number: current_new_line,
                                            content: line[1..].to_string(),
                                            change_type: LineChangeType::Added,
                                        });
                                        current_new_line += 1;
                                    }
                                    REMOVED_MARKER => {
                                        all_line_changes.push(LineChange {
                                            line_number: current_old_line,
                                            content: line[1..].to_string(),
                                            change_type: LineChangeType::Removed,
                                        });
                                        current_old_line += 1;
                                    }
                                    CONTEXT_MARKER => {
                                        all_line_changes.push(LineChange {
                                            line_number: current_new_line,
                                            content: line[1..].to_string(),
                                            change_type: LineChangeType::Context,
                                        });
                                        current_old_line += 1;
                                        current_new_line += 1;
                                    }
                                    _ => {}
                                }
                            }
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
                // Create a single entry for the entire file with all hunks combined
                if !all_line_changes.is_empty() {
                    entries.push(DiffEntry {
                        file_path: file_path.clone(),
                        old_line_start: 0, // Not meaningful when combining hunks
                        old_line_count: 0,
                        new_line_start: 0,
                        new_line_count: 0,
                        changes: all_line_changes,
                    });
                }

                continue;
            }
            i += 1;
        }
        Ok(entries)
    }

    fn parse_hunk_header(&self, header: &str) -> Result<(u32, u32, u32, u32), String> {
        // Parse "@@ -old_start,old_count +new_start,new_count @@"
        let parts: Vec<&str> = header.split_whitespace().collect();
        if parts.len() < 3 {
            return Err("Invalid hunk header format".to_string());
        }

        let old_part = parts[1]
            .strip_prefix('-')
            .ok_or("Invalid old line format")?;
        let new_part = parts[2]
            .strip_prefix('+')
            .ok_or("Invalid new line format")?;

        let (old_start, old_count) = if old_part.contains(',') {
            let mut split = old_part.split(',');
            let start = split
                .next()
                .unwrap()
                .parse::<u32>()
                .map_err(|_| "Invalid old line start")?;
            let count = split
                .next()
                .unwrap()
                .parse::<u32>()
                .map_err(|_| "Invalid old line count")?;
            (start, count)
        } else {
            (
                old_part
                    .parse::<u32>()
                    .map_err(|_| "Invalid old line start")?,
                1,
            )
        };

        let (new_start, new_count) = if new_part.contains(',') {
            let mut split = new_part.split(',');
            let start = split
                .next()
                .unwrap()
                .parse::<u32>()
                .map_err(|_| "Invalid new line start")?;
            let count = split
                .next()
                .unwrap()
                .parse::<u32>()
                .map_err(|_| "Invalid new line count")?;
            (start, count)
        } else {
            (
                new_part
                    .parse::<u32>()
                    .map_err(|_| "Invalid new line start")?,
                1,
            )
        };

        Ok((old_start, old_count, new_start, new_count))
    }
}
