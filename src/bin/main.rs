use code_reviewer::{config, git, llm, reviewer, segmenter};
use llm::OpenAIClient;
use reviewer::Reviewer;
use segmenter::get_segmented_file_changes;

// print_line_entries pretty prints the diff result.
fn print_line_entries(diff_result: &git::DiffResult) {
    let file_changes = get_segmented_file_changes(diff_result);
    for file_change in file_changes {
        println!("\nFile: {}", file_change.file_path);

        // Display reviewable changes
        if !file_change.changes.modified_changes.is_empty() {
            println!("\n  Modified Lines (potential refactoring opportunities):");
            for (old, new) in file_change.changes.modified_changes {
                println!("    Line {}: Removed: {}", old.line_number, old.content);
                println!("    Line {}: Added  : {}", new.line_number, new.content);
            }
        }

        if !file_change.changes.added_changes.is_empty() {
            println!("\n  Added Lines (review for implementation correctness):");
            for change in file_change.changes.added_changes {
                println!("    Line {}: {}", change.line_number, change.content);
            }
        }

        if !file_change.changes.removed_changes.is_empty() {
            println!("\n  Removed Lines (check for potential regressions):");
            for change in file_change.changes.removed_changes {
                println!("    Line {}: {}", change.line_number, change.content);
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let config = config::Config::new();
    
    let git = git::Git::new(config.changes);
    let diff_result = git.get_diff()?;
    
    println!("=== Code Review Changes ({:?}) ===", diff_result.change_type);
    
    if diff_result.entries.is_empty() {
        println!("No changes to review.");
        return Ok(());
    }

    // Print the changes locally
    print_line_entries(&diff_result);

    // Get structured changes for LLM review
    let file_changes = get_segmented_file_changes(&diff_result);
    
    // Send to LLM for structured review
    println!("\n=== Sending to LLM for Structured Review ===");
    
    let llm_client = OpenAIClient::default();
    let reviewer = Reviewer::new(Box::new(llm_client), config.output_dir.to_string_lossy().to_string());
    
    match reviewer.review(&file_changes).await {
        Ok(review_results) => {
            println!("\n=== LLM Code Review (Structured) ===");
            
            // Print structured results
            for result in &review_results {
                println!("\n📁 File: {}", result.file_path);
                
                if result.comments.is_empty() {
                    println!("✅ No issues found!");
                    continue;
                }

                // Group comments by type
                let issues: Vec<_> = result.comments.iter().filter(|c| c.comment_type == "issue").collect();
                let suggestions: Vec<_> = result.comments.iter().filter(|c| c.comment_type == "suggestion").collect();
                let nits: Vec<_> = result.comments.iter().filter(|c| c.comment_type == "nit").collect();

                if !issues.is_empty() {
                    println!("\n🚨 Issues:");
                    for comment in issues {
                        println!("  Line {}: {}", comment.line, comment.content);
                    }
                }

                if !suggestions.is_empty() {
                    println!("\n💡 Suggestions:");
                    for comment in suggestions {
                        println!("  Line {}: {}", comment.line, comment.content);
                    }
                }

                if !nits.is_empty() {
                    println!("\n🔧 Nits:");
                    for comment in nits {
                        println!("  Line {}: {}", comment.line, comment.content);
                    }
                }
            }

            // Save to JSON file using reviewer's method
            match reviewer.save_review_to_json(&review_results) {
                Ok(filepath) => {
                    println!("\n💾 Review results saved to: {}", filepath);
                }
                Err(e) => {
                    eprintln!("❌ Failed to save JSON file: {}", e);
                }
            }

            // Also show as formatted string for comparison
            println!("\n=== Formatted Review ===");
            match reviewer.review_as_string(&file_changes).await {
                Ok(formatted_review) => println!("{}", formatted_review),
                Err(e) => eprintln!("Error formatting review: {}", e),
            }
        }
        Err(e) => {
            eprintln!("Error getting LLM review: {}", e);
        }
    }
    
    Ok(())
}
