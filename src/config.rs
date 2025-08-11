use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Config {
    /// Path to the file or directory (absolute or relative)
    #[arg(short='p', long="path", default_value = "./")]
    pub path: PathBuf,
}

impl Config {
    pub fn new() -> Self {
        Config::parse()
    }
}
