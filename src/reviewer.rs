use crate::llm::LLM;
use crate::segmenter::FileChanges;

// REVIEW_PROMPT is the prompt for the LLM to review the code changes.
// This should spell out the exact rules that the LLM should follow in it's code evaluation.
const REVIEW_PROMPT: &str = "\
Give this a code review and make sure to specify which lines your comment is on:

Here are some key criteria:
- Refer to best practices for the language the code is written in, looking at the file extension.
- Be helpful but do not be redundant or extra nit-picky.
- Keep a keen eye out for potential edge cases and evaluate where bugs could show up.
- Make sure to also give a stylistic review
- For anything that is a nit or stylistic, prefix with `nit: `

Output Format:

{
  \"file_path\": \"<path>\",
  \"comments\": [
    {
      \"line\": <number>,
      \"content\": \"<comment>\",
      \"type\": \"<comment_type>\"  // \"suggestion\", \"issue\", \"nit\"
    },
    // Additional comments...
  ]
}
";

// Reviewer contains methods to interact with the LLM to review code changes.
// It is in charge of performing the review, structuring the output, and returning
// it to the caller. 
pub struct Reviewer {
    llm: Box<dyn LLM>,
}

impl Reviewer {
    // new creates a new Reviewer struct.
    pub fn new(llm: Box<dyn LLM>) -> Self {
        Self { llm }
    }

    // review performs a code review on the given changes and returns the results.
    // This interacts with an LLM to perform the code review and then get the result as the string result.
    pub async fn review(&self, changes: &[FileChanges]) -> Result<String, String> {
        let changes_text = Self::format_changes_for_review(&changes);
        let prompt = format!("{}\n{}", REVIEW_PROMPT, changes_text);
        self.llm.complete(&prompt).await
    }

    // format_changes_for_review creates a formatted string of changes for LLM review.
    fn format_changes_for_review(file_changes: &[FileChanges]) -> String {
        let mut formatted = String::new();

        for file_change in file_changes {
            formatted.push_str(&format!("\nFile: {}\n", file_change.file_path));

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
        }

        formatted
    }
}
