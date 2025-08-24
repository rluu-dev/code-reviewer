use crate::llm::LLM;
use crate::llm_tools::{ReviewResult, Tool};
use crate::segmenter::FileChanges;
use chrono::Utc;
use serde_json;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use tokio::task::JoinSet;

// REVIEW_PROMPT is the prompt for the LLM to review the code changes.
// This should spell out the exact rules that the LLM should follow in it's code evaluation.
const REVIEW_PROMPT: &str = "\
You are an expert code reviewer with deep experience across many programming languages. Your goal is to provide clear, concise, and actionable feedback — focusing on correctness, maintainability, and style.

Instructions:
1. First priority: Identify correctness, logic, and security issues.
2. Second priority: Suggest improvements for maintainability, performance, and readability.
3. Third priority: Provide stylistic and formatting feedback (marked as 'nit').

Language Context:
- Determine the programming language based on the file extension.
- Apply that language’s official style guide and best practices.
- If unsure about the language, state your assumption before giving feedback.
- Only use features in the language that actually exist in the language.
- Be idiomatic as possible as if you're the expert in that language.

Feedback Types:
- issue: A bug, security risk, or logic flaw.
- suggestion: A meaningful improvement to performance, readability, or maintainability.
- nit: Minor stylistic or formatting preference that doesn’t impact behavior.

Review Style:
- Avoid generic praise or irrelevant commentary.
- Do not repeat the same feedback multiple times unless it applies to different parts of the code.
- Provide enough context so the author understands why a change is needed and how to fix it.
- Only provide commentary on modified, removed, or added lines. Do not provide commentary on context lines, unless the context is relevant to the changed lines.

You must use the submit_code_review function to provide your review in structured format.

Task:
Review the following code changes and provide your structured feedback:
";

// Reviewer contains methods to interact with the LLM to review code changes.
// It is in charge of performing the review, structuring the output, and returning
// it to the caller.
pub struct Reviewer {
    llm: Arc<dyn LLM + Send + Sync>,
    output_dir: String,
    commit_template: String,
}

impl Reviewer {
    // new creates a new Reviewer struct.
    pub fn new(
        llm: Box<dyn LLM + Send + Sync>,
        output_dir: String,
        commit_template: String,
    ) -> Self {
        Self {
            llm: Arc::from(llm),
            output_dir,
            commit_template,
        }
    }

    // review performs a code review on the given changes and returns the results.
    // This interacts with an LLM to perform the code review and processes files in parallel.
    pub async fn review(&self, changes: &[FileChanges]) -> Result<Vec<ReviewResult>, String> {
        let mut join_set = JoinSet::new();

        // Spawn concurrent tasks for each file
        for file_change in changes {
            let llm = Arc::clone(&self.llm);
            let file_change = file_change.clone();

            join_set.spawn(async move { Self::review_single_file(llm, file_change).await });
        }

        // Collect results as they complete
        let mut all_results = Vec::new();
        while let Some(result) = join_set.join_next().await {
            match result {
                Ok(review_result) => match review_result {
                    Ok(result) => all_results.push(result),
                    Err(e) => return Err(format!("Review failed for file: {}", e)),
                },
                Err(e) => return Err(format!("Task join error: {}", e)),
            }
        }

        Ok(all_results)
    }

    // review_single_file reviews a single file using the LLM
    async fn review_single_file(
        llm: Arc<dyn LLM + Send + Sync>,
        file_change: FileChanges,
    ) -> Result<ReviewResult, String> {
        let changes_text = Self::format_single_file_for_review(&file_change)
            .map_err(|e| format!("Cannot review file '{}': {}", file_change.file_path, e))?;
        let prompt = format!("{}\n{:?}", REVIEW_PROMPT, changes_text);

        // Register and use the code review tool
        let tools = vec![Tool::code_review_tool()];
        let response = llm.complete_with_tools(&prompt, &tools).await?;

        // Parse the structured JSON response
        let review_result: ReviewResult = serde_json::from_str(&response)
            .map_err(|e| format!("Failed to parse review result: {}", e))?;

        Ok(review_result)
    }

    // Legacy method for backward compatibility - returns formatted string
    pub async fn review_as_string(&self, changes: &[FileChanges]) -> Result<String, String> {
        let results = self.review(changes).await?;
        Ok(Self::format_review_results(&results))
    }

    // save_review_to_json saves the review results to a JSON file with a timestamp
    pub fn save_review_to_json(&self, review_results: &[ReviewResult]) -> Result<String, String> {
        // Create outputs directory if it doesn't exist
        let output_dir = Path::new(&self.output_dir);
        if !output_dir.exists() {
            fs::create_dir_all(output_dir)
                .map_err(|e| format!("Failed to create outputs directory: {}", e))?;
        }

        // Generate timestamp-based filename
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
        let filename = format!("code_review_{}.json", timestamp);
        let filepath = output_dir.join(&filename);

        // Convert to JSON
        let json_output = serde_json::to_string_pretty(review_results)
            .map_err(|e| format!("Failed to serialize review results: {}", e))?;

        // Write to file
        fs::write(&filepath, json_output)
            .map_err(|e| format!("Failed to write JSON file: {}", e))?;

        Ok(filepath.to_string_lossy().to_string())
    }

    // format_single_file_for_review creates a formatted string for a single file's changes
    fn format_single_file_for_review(file_change: &FileChanges) -> Result<String, String> {
        let mut formatted = String::new();
        formatted.push_str(&format!("File: {}\n", file_change.file_path));

        // Pass in the full file for context to make the review even better.
        formatted.push_str("Full file for additional context:\n");
        let contents = fs::read_to_string(&file_change.file_path)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        formatted.push_str(&contents);

        // Add context files for additional context, deduplicating with the main file
        if !file_change.context_file_paths.is_empty() {
            formatted.push_str("\nContext files for additional context:\n");
            file_change
                .context_file_paths
                .iter()
                .filter(|&&ref context_file| context_file != &file_change.file_path)
                .filter_map(|context_file| {
                    fs::read_to_string(context_file)
                        .map(|contents| format!("--- {} ---\n{}\n", context_file, contents))
                        .ok()
                })
                .for_each(|context_content| formatted.push_str(&context_content));
        }

        if !file_change.changes.modified_changes.is_empty() {
            formatted.push_str("\nModified Lines:\n");
            for (old, new) in &file_change.changes.modified_changes {
                formatted.push_str(&format!("  Line {}: - {}\n", old.line_number, old.content));
                formatted.push_str(&format!("  Line {}: + {}\n", new.line_number, new.content));
            }
        }

        if !file_change.changes.added_changes.is_empty() {
            formatted.push_str("\nAdded Lines:\n");
            for change in &file_change.changes.added_changes {
                formatted.push_str(&format!(
                    "  Line {}: + {}\n",
                    change.line_number, change.content
                ));
            }
        }

        if !file_change.changes.removed_changes.is_empty() {
            formatted.push_str("\nRemoved Lines:\n");
            for change in &file_change.changes.removed_changes {
                formatted.push_str(&format!(
                    "  Line {}: - {}\n",
                    change.line_number, change.content
                ));
            }
        }

        Ok(formatted)
    }

    // format_review_results converts structured review results back to formatted string
    pub fn format_review_results(results: &[ReviewResult]) -> String {
        let mut formatted = String::new();

        for result in results {
            formatted.push_str(&format!("\n=== Review for {} ===\n", result.file_path));

            if result.comments.is_empty() {
                formatted.push_str("No issues found.\n");
                continue;
            }

            // Group by type
            let mut issues = Vec::new();
            let mut suggestions = Vec::new();
            let mut nits = Vec::new();

            for comment in &result.comments {
                match comment.comment_type.as_str() {
                    "issue" => issues.push(comment),
                    "suggestion" => suggestions.push(comment),
                    "nit" => nits.push(comment),
                    _ => suggestions.push(comment), // fallback
                }
            }

            if !issues.is_empty() {
                formatted.push_str("\n🚨 Issues:\n");
                for comment in issues {
                    formatted.push_str(&format!(
                        "  {}:{}: {}\n",
                        result.file_path, comment.line, comment.content
                    ));
                }
            }

            if !suggestions.is_empty() {
                formatted.push_str("\n💡 Suggestions:\n");
                for comment in suggestions {
                    formatted.push_str(&format!(
                        "  {}:{}: {}\n",
                        result.file_path, comment.line, comment.content
                    ));
                }
            }

            if !nits.is_empty() {
                formatted.push_str("\n🔧 Nits:\n");
                for comment in nits {
                    formatted.push_str(&format!(
                        "  {}:{}: {}\n",
                        result.file_path, comment.line, comment.content
                    ));
                }
            }
        }

        formatted
    }

    // suggest_commit_message generates a commit message based on the template and file changes
    pub async fn suggest_commit_message(&self, changes: &[FileChanges]) -> Result<String, String> {
        let changes_summary = Self::format_changes_for_commit(changes);

        let prompt = format!(
            "Based on the following code changes, suggest a commit message using this template format:\n\n{}\n\nCode changes:\n{}",
            self.commit_template, changes_summary
        );

        let response = self.llm.complete(&prompt).await?;
        Ok(response)
    }

    // format_changes_for_commit creates a summary of changes suitable for commit message generation
    fn format_changes_for_commit(changes: &[FileChanges]) -> String {
        let mut summary = String::new();

        for file_change in changes {
            summary.push_str(&format!("File: {}\n", file_change.file_path));

            if !file_change.changes.modified_changes.is_empty() {
                summary.push_str(&format!(
                    "  Modified: {} lines\n",
                    file_change.changes.modified_changes.len()
                ));
                for (old, new) in &file_change.changes.modified_changes {
                    summary.push_str(&format!(
                        "    Line {}: - {}\n",
                        old.line_number, old.content
                    ));
                    summary.push_str(&format!(
                        "    Line {}: + {}\n",
                        new.line_number, new.content
                    ));
                }
            }
            if !file_change.changes.added_changes.is_empty() {
                summary.push_str(&format!(
                    "  Added: {} lines\n",
                    file_change.changes.added_changes.len()
                ));
                for change in &file_change.changes.added_changes {
                    summary.push_str(&format!(
                        "    Line {}: + {}\n",
                        change.line_number, change.content
                    ));
                }
            }
            if !file_change.changes.removed_changes.is_empty() {
                summary.push_str(&format!(
                    "  Removed: {} lines\n",
                    file_change.changes.removed_changes.len()
                ));
                for change in &file_change.changes.removed_changes {
                    summary.push_str(&format!(
                        "    Line {}: - {}\n",
                        change.line_number, change.content
                    ));
                }
            }
            summary.push('\n');
        }

        summary
    }
}
