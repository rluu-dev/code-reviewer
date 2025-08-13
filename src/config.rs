use crate::git::Changes;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Config {
    /// Path to the file or directory (absolute or relative)
    #[arg(short = 'p', long = "path", default_value = "./")]
    pub path: PathBuf,
    /// What changes to review: staged, unstaged, or all
    #[arg(short='c', long="changes", value_enum, default_value_t = Changes::All)]
    pub changes: Changes,
    /// The directory to save the review results to
    #[arg(short = 'o', long = "output", default_value = "./outputs")]
    pub output_dir: PathBuf,
}

impl Config {
    pub fn new() -> Self {
        Config::parse()
    }
}
