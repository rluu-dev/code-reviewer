use std::process::{Command};
use clap::ValueEnum;
const DEFAULT_GIT_DIFF_COMMAND: &str = "git";

#[derive(Debug, Clone, ValueEnum)]
pub enum Changes {
    All, 
    Staged,
    Unstaged,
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
}

impl Git {
    pub fn new(changes: Changes) -> Self {
        Self {
            command_name: DEFAULT_GIT_DIFF_COMMAND.to_string(),
            changes:changes,
        }
    }

    pub fn get_diff(&self) -> Result<String, String> {
        let mut command = Command::new(&self.command_name);
        command.arg("diff");
        let mut result = String::new();
        match self.changes {
            Changes::All => {
                // Get unstaged changes
                let unstaged = command.output()
                    .map_err(|e| format!("failed to run git diff: {}", e))?;
                result.push_str("=== Unstaged Changes ===\n");
                result.push_str(&String::from_utf8(unstaged.stdout)
                    .map_err(|e| format!("failed to convert git diff output to string: {}", e))?);
                
                // Get staged changes
                let mut staged_command = Command::new(&self.command_name);
                staged_command.arg("diff").arg("--staged");
                let staged = staged_command.output()
                    .map_err(|e| format!("failed to run git diff --staged: {}", e))?;
                result.push_str("\n=== Staged Changes ===\n");
                result.push_str(&String::from_utf8(staged.stdout)
                    .map_err(|e| format!("failed to convert git diff output to string: {}", e))?);
            },
            Changes::Staged => {
                command.arg("--staged");
                let output = command.output()
                    .map_err(|e| format!("failed to run git diff --staged: {}", e))?;
                result = String::from_utf8(output.stdout)
                    .map_err(|e| format!("failed to convert git diff output to string: {}", e))?;
            },
            Changes::Unstaged => {
                let output = command.output()
                    .map_err(|e| format!("failed to run git diff: {}", e))?;
                result = String::from_utf8(output.stdout)
                    .map_err(|e| format!("failed to convert git diff output to string: {}", e))?;
            },
        };
        Ok(result)
    }
}
