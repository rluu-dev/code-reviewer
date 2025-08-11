use std::process::{Command};

const DEFAULT_GIT_DIFF_COMMAND: &str = "git";

pub struct Git {
    command_name: String,
}

impl Git {
    pub fn new() -> Self {
        Self {
            command_name: DEFAULT_GIT_DIFF_COMMAND.to_string(),
        }
    }

    pub fn get_diff(&self) -> String {
        let mut command = Command::new(&self.command_name);
        let output = command.arg("diff").output().expect("failed to run git diff");
        String::from_utf8(output.stdout).expect("failed to convert git diff output to string")
    }
}
