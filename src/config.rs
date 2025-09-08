use crate::git::Changes;
use clap::Parser;
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Config {
    /// What changes to review: staged, unstaged, or all. Staged changes are those that have been 'git add'ed,
    /// unstaged are working directory changes, and all includes both.
    #[arg(short='c', long="changes", value_enum, default_value_t = Changes::All)]
    pub changes: Changes,
    /// The file filter to use for changed files review. Accepts glob patterns like "*.rs" or "src/**/*.rs"
    /// to filter which changed files are included in the review.
    #[arg(short = 'f', long = "file-filter", default_value = "*")]
    pub file_filter: String,
    /// Path to the file or directory (absolute or relative) to review. Defaults to current directory.
    /// Can be used to limit review to a specific file or subdirectory.
    #[arg(short = 'p', long = "path", default_value = "./")]
    pub path: PathBuf,
    /// The directory to save the review results to. Review results are saved as JSON files
    /// with timestamps in this directory.
    #[arg(short = 'o', long = "output", default_value = "./outputs")]
    pub output_dir: PathBuf,
    /// Path to a file containing the commit message template. Uses placeholders: {type}, {scope}, {description}, {files}
    /// If not provided or empty, uses the default template.
    #[arg(short = 't', long = "commit-template-file")]
    pub commit_template_file: Option<PathBuf>,
    /// Enable verbose output with detailed timing, indexing information, and debug details.
    #[arg(short = 'v', long = "verbose", default_value_t = false)]
    pub verbose: bool,
}

impl Config {
    pub fn new() -> Self {
        Config::parse()
    }

    /// get_commit_template reads the commit template from file or returns the default
    pub fn get_commit_template(&self) -> Result<String, String> {
        match &self.commit_template_file {
            Some(file_path) => {
                // Validate path to prevent directory traversal attacks
                let canonical_path = file_path
                    .canonicalize()
                    .map_err(|e| format!("Invalid commit template file path: {}", e))?;

                // Ensure the file is within the current directory or subdirectories
                let current_dir = std::env::current_dir()
                    .map_err(|e| format!("Failed to get current directory: {}", e))?;
                let current_dir_canonical = current_dir
                    .canonicalize()
                    .map_err(|e| format!("Failed to canonicalize current directory: {}", e))?;

                if !canonical_path.starts_with(&current_dir_canonical) {
                    return Err(format!(
                        "Commit template file must be within the current directory: {}",
                        file_path.display()
                    ));
                }

                if file_path.exists() {
                    fs::read_to_string(file_path)
                        .map_err(|e| format!("Failed to read commit template file: {}", e))
                } else {
                    Err(format!(
                        "Commit template file does not exist: {}. Please check the file path or provide a different template file.",
                        file_path.display()
                    ))
                }
            }
            None => {
                println!("Using default commit template: {}", DEFAULT_COMMIT_TEMPLATE);
                Ok(DEFAULT_COMMIT_TEMPLATE.to_string())
            }
        }
    }
}

// Default commit message template
const DEFAULT_COMMIT_TEMPLATE: &str = "feat({scope}): {description}\n\n{files}";
