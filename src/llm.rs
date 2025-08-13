use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;
use crate::llm_tools::Tool;

/**
 * LLM (Trait)
 */
// LLM is a trait that defines the interface for an LLM.
// We want to use LLM in a thread-safe way, so we implement Send + Sync.
#[async_trait]
pub trait LLM: Send + Sync {
    async fn complete(&self, prompt: &str) -> Result<String, String>;
    async fn complete_with_tools(&self, prompt: &str, tools: &[Tool]) -> Result<String, String>;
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

// OpenAIToolCall represents a tool call in the response
#[derive(Serialize, Deserialize)]
struct OpenAIToolCall {
    id: String,
    #[serde(rename = "type")]
    tool_type: String,
    function: OpenAIFunctionCall,
}

#[derive(Serialize, Deserialize)]
struct OpenAIFunctionCall {
    name: String,
    arguments: String,
}

// OpenAIRequest is a struct that represents a request to the OpenAI API.
#[derive(Serialize)]
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Tool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<String>,
}

// OpenAIChoice is a struct that represents a choice from the OpenAI API.
#[derive(Deserialize)]
struct OpenAIChoice {
    message: OpenAIResponseMessage,
}

#[derive(Deserialize)]
struct OpenAIResponseMessage {
    content: Option<String>,
    tool_calls: Option<Vec<OpenAIToolCall>>,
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
            tools: None,
            tool_choice: None,
        };

        self.send_request(request).await
    }

    // complete_with_tools sends a request with function tools to get structured output
    async fn complete_with_tools(&self, prompt: &str, tools: &[Tool]) -> Result<String, String> {
        let request = OpenAIRequest {
            model: self.model.clone(),
            messages: vec![OpenAIMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens: self.max_tokens,
            tools: Some(tools.to_vec()),
            tool_choice: Some("auto".to_string()),
        };

        self.send_request_with_tools(request).await
    }
}

impl OpenAIClient {
    async fn send_request(&self, request: OpenAIRequest) -> Result<String, String> {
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
            .and_then(|choice| choice.message.content.as_ref())
            .map(|content| content.clone())
            .ok_or_else(|| "No response from OpenAI".to_string())
    }

    async fn send_request_with_tools(&self, request: OpenAIRequest) -> Result<String, String> {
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

        let choice = openai_response
            .choices
            .first()
            .ok_or_else(|| "No response from OpenAI".to_string())?;

        // Check if we have tool calls
        if let Some(tool_calls) = &choice.message.tool_calls {
            if let Some(tool_call) = tool_calls.first() {
                // Return the structured JSON from the function call
                return Ok(tool_call.function.arguments.clone());
            }
        }

        // Fallback to regular content if no tool calls
        choice
            .message
            .content
            .as_ref()
            .map(|content| content.clone())
            .ok_or_else(|| "No response from OpenAI".to_string())
    }
}
