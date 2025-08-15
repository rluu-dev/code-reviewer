use serde::{Deserialize, Serialize};
use serde_json::json;

/**
 * Tool Definitions for Function Calling
 */
#[derive(Serialize, Clone)]
pub struct Tool {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub function: Function,
}

#[derive(Serialize, Clone)]
pub struct Function {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
pub struct ReviewComment {
    pub line: u32,
    pub content: String,
    #[serde(rename = "type")]
    pub comment_type: String, // "suggestion", "issue", "nit"
}

#[derive(Serialize, Deserialize)]
pub struct ReviewResult {
    pub file_path: String,
    pub comments: Vec<ReviewComment>,
}

impl Tool {
    pub fn code_review_tool() -> Self {
        Tool {
            tool_type: "function".to_string(),
            function: Function {
                name: "submit_code_review".to_string(),
                description: "Submit a structured code review with comments for specific lines"
                    .to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "file_path": {
                            "type": "string",
                            "description": "Path to the file being reviewed"
                        },
                        "comments": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "line": {
                                        "type": "integer",
                                        "description": "Line number the comment refers to"
                                    },
                                    "content": {
                                        "type": "string",
                                        "description": "The review comment content"
                                    },
                                    "type": {
                                        "type": "string",
                                        "enum": ["suggestion", "issue", "nit"],
                                        "description": "Type of comment: suggestion, issue, or nit"
                                    }
                                },
                                "required": ["line", "content", "type"]
                            }
                        }
                    },
                    "required": ["file_path", "comments"]
                }),
            },
        }
    }
}
