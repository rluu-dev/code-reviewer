use crate::git::Changes;
use clap::Parser;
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
    #[arg(short='f', long="file-filter", default_value = "*")]
    pub file_filter: String,
    /// Path to the file or directory (absolute or relative) to review. Defaults to current directory.
    /// Can be used to limit review to a specific file or subdirectory.
    #[arg(short = 'p', long = "path", default_value = "./")]
    pub path: PathBuf,
    /// The directory to save the review results to. Review results are saved as JSON files
    /// with timestamps in this directory.
    #[arg(short = 'o', long = "output", default_value = "./outputs")]
    pub output_dir: PathBuf,
}

impl Config {
    pub fn new() -> Self {
        Config::parse()
    }
}
