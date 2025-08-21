// Sample Rust file for testing the indexer
// This file contains various Rust constructs to test symbol collection

use std::collections::HashMap;
use std::fmt::Display;

// Trait definition
pub trait DataProcessor: Display {
    fn process(&self, data: &str) -> String;
    fn validate(&self) -> bool;
}

// Struct definition
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
}

// Enum definition
pub enum Status {
    Active,
    Inactive,
    Pending,
}

// Implementation for User struct
impl User {
    pub fn new(id: u64, name: String, email: String) -> Self {
        Self { id, name, email }
    }

    pub fn get_display_name(&self) -> String {
        format!("{} ({})", self.name, self.email)
    }
}

// Implementation for Status enum
impl Status {
    pub fn is_active(&self) -> bool {
        matches!(self, Status::Active)
    }
}

// Implementation of DataProcessor trait for User
impl DataProcessor for User {
    fn process(&self, data: &str) -> String {
        format!("User {} processed: {}", self.name, data)
    }

    fn validate(&self) -> bool {
        !self.name.is_empty() && !self.email.is_empty()
    }
}

impl Display for User {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "User({}, {})", self.id, self.name)
    }
}

// Generic function
pub fn create_user_map<T: DataProcessor>(users: Vec<T>) -> HashMap<String, T> {
    let mut map = HashMap::new();
    for user in users {
        map.insert(user.to_string(), user);
    }
    map
}

// Function with parameters
pub fn calculate_score(user: &User, multiplier: f64) -> f64 {
    let base_score = user.id as f64;
    base_score * multiplier
}

// Main function
pub fn main() {
    let user = User::new(1, "Alice".to_string(), "alice@example.com".to_string());
    
    // Function calls
    let display_name = user.get_display_name();
    let processed = user.process("test data");
    let is_valid = user.validate();
    
    // Macro calls
    println!("User: {}", user);
    println!("Display name: {}", display_name);
    println!("Processed: {}", processed);
    println!("Valid: {}", is_valid);
    
    // Variable with explicit type
    let status: Status = Status::Active;
    let score: f64 = calculate_score(&user, 1.5);
    
    println!("Status active: {}", status.is_active());
    println!("Score: {}", score);
}
