// Simple logger module for testing

use std::collections::VecDeque;

const DEFAULT_MAX_LOGS: usize = 100;

pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warning,
    Error,
}

pub struct Logger {
    logs: VecDeque<String>,
    max_logs: usize,
}

impl Logger {
    pub fn new(max_logs: usize) -> Self {
        Self {
            logs: VecDeque::new(),
            max_logs,
        }
    }

    pub fn log(&mut self, level: LogLevel, message: &str) {
        let log_entry = format!("[{:?}] {}", level, message);
        
        if self.logs.len() >= self.max_logs {
            self.logs.pop_front();
        }
        
        self.logs.push_back(log_entry);
    }

    pub fn get_logs(&self) -> Vec<String> {
        self.logs.iter().cloned().collect()
    }

    pub fn clear(&mut self) {
        self.logs.clear();
    }

    pub fn count(&self) -> usize {
        self.logs.len()
    }
}

pub fn create_default_logger() -> Logger {
    Logger::new(DEFAULT_MAX_LOGS)
}
