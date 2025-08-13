use code_reviewer::{config, git, llm, reviewer, segmenter};

// print_line_entries pretty prints the diff result.
fn print_line_entries(diff_result: &git::DiffResult) {
    let file_changes = segmenter::get_segmented_file_changes(diff_result);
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

    println!(
        "=== Code Review Changes ({:?}) ===",
        diff_result.change_type
    );

    if diff_result.entries.is_empty() {
        println!("No changes to review.");
        return Ok(());
    }

    // Print the changes locally
    print_line_entries(&diff_result);

    // Get structured changes for LLM
    let file_changes = segmenter::get_segmented_file_changes(&diff_result);

    // Send to LLM for review
    println!("\n=== Sending to LLM for Review ===");

    let llm = llm::OpenAIClient::default();
    let reviewer = reviewer::Reviewer::new(Box::new(llm));
    let review = reviewer.review(&file_changes).await?;
    println!("\n=== LLM Code Review ===");
    println!("{}", review);

    Ok(())
}
