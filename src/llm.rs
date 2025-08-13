use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;

/**
 * LLM (Trait)
 */
// LLM is a trait that defines the interface for an LLM.
#[async_trait]
pub trait LLM {
    async fn complete(&self, prompt: &str) -> Result<String, String>;
}

/**
 * OpenAI
 */
const OPENAI_KEY_ENV_VAR: &str = "OPENAI_API_KEY";
const DEFAULT_MAX_TOKENS: u32 = 1000;

// OpenAIMessage is a struct that represents a message to the OpenAI API.
#[derive(Serialize, Deserialize)]
struct OpenAIMessage {
    role: String,
    content: String,
}

// OpenAIRequest is a struct that represents a request to the OpenAI API.
#[derive(Serialize)]
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    max_tokens: u32,
}

// OpenAIChoice is a struct that represents a choice from the OpenAI API.
#[derive(Deserialize)]
struct OpenAIChoice {
    message: OpenAIMessage,
}

// OpenAIResponse is a struct that represents a response from the OpenAI API.
#[derive(Deserialize)]
struct OpenAIResponse {
    choices: Vec<OpenAIChoice>,
}

// OpenAIClient is a struct that represents a client for the OpenAI API.
#[derive(Debug, Clone)]
pub struct OpenAIClient {
    api_key: String,
    client: Client,
    model: String,
    max_tokens: u32,
}

impl Default for OpenAIClient {
    // default creates a new OpenAIClient struct with the default parameters.
    fn default() -> Self {
        Self::new("gpt-4o-mini".into(), DEFAULT_MAX_TOKENS).unwrap()
    }
}

// new creates a new OpenAIClient struct.
impl OpenAIClient {
    pub fn new(model: String, max_tokens: u32) -> Result<Self, String> {
        let api_key = env::var(OPENAI_KEY_ENV_VAR)
            .map_err(|_| format!("{} environment variable not set", OPENAI_KEY_ENV_VAR))?;

        Ok(Self {
            client: Client::new(),
            api_key,
            model,
            max_tokens,
        })
    }

    // with_model sets the model for the OpenAIClient.
    pub fn with_model(mut self, model: String) -> Self {
        self.model = model;
        self
    }
}

// LLM implementation for the OpenAIClient struct.
#[async_trait]
impl LLM for OpenAIClient {
    // complete sends a request to the OpenAI API and returns the response.
    async fn complete(&self, prompt: &str) -> Result<String, String> {
        let request = OpenAIRequest {
            model: self.model.clone(),
            messages: vec![OpenAIMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens: self.max_tokens,
        };

        let response = self
            .client
            .post("https://api.openai.com/v1/chat/completions")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Failed to send request: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(format!("OpenAI API error {}: {}", status, text));
        }

        let openai_response: OpenAIResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse response: {}", e))?;

        openai_response
            .choices
            .first()
            .map(|choice| choice.message.content.clone())
            .ok_or_else(|| "No response from OpenAI".to_string())
    }
}
