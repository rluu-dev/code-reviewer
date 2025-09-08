use code_reviewer::{config, git, indexer, llm, reviewer, segmenter};
use llm::OpenAIClient;
use reviewer::Reviewer;
use segmenter::get_segmented_file_changes;
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

// Helper function to conditionally print verbose messages
fn verbose_println(verbose: bool, message: &str) {
    if verbose {
        println!("{}", message);
    }
}

// Helper function to print verbose messages with timing
fn verbose_println_with_timing(verbose: bool, message: &str, duration: std::time::Duration) {
    if verbose {
        println!("{} - {:?}", message, duration);
    }
}

// print_line_entries pretty prints the diff result.
fn print_line_entries(diff_result: &git::DiffResult, symbol_to_file: &HashMap<String, String>) {
    let file_changes = get_segmented_file_changes(symbol_to_file, diff_result);
    for file_change in file_changes {
        println!("\nFile: {}", file_change.file_path);

        // Display context files
        if !file_change.context_file_paths.is_empty() {
            println!(
                "  Context files: {}",
                file_change.context_file_paths.join(", ")
            );
        }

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
    let total_start = Instant::now();

    // Configuration and Git Diff Phase
    let config_start = Instant::now();
    let config = config::Config::new();

    // Extract values before moving config
    let changes = config.changes.clone();
    let file_filter = config.file_filter.clone();
    let output_dir = config.output_dir.clone();
    let repo_path = config.path.clone();
    let verbose = config.verbose;

    let git = if repo_path != Path::new("./") {
        git::Git::new_with_path(
            changes,
            file_filter,
            repo_path.to_string_lossy().to_string(),
        )
    } else {
        git::Git::new(changes, file_filter)
    };
    let diff_result = git.get_diff()?;
    let config_duration = config_start.elapsed();

    verbose_println_with_timing(
        verbose,
        &format!(
            "=== Configuring Code Reviewer ({:?}) ===",
            diff_result.change_type
        ),
        config_duration,
    );

    verbose_println(verbose, "=== Indexing Symbols ===");
    let indexing_start = Instant::now();
    let mut indexer = indexer::Indexer::new();
    indexer.index_files(&Path::new("./src"))?;
    let indexing_duration = indexing_start.elapsed();
    if verbose {
        println!("Symbols indexed: {:?}", indexer.file_to_symbols);
    }
    verbose_println_with_timing(
        verbose,
        "=== Indexing Symbols Complete ===",
        indexing_duration,
    );

    if diff_result.entries.is_empty() {
        if verbose {
            println!("No changes to review.");
        } else {
            println!("✅ No changes to review.");
        }
        return Ok(());
    }

    // Local Display Phase
    let display_start = Instant::now();
    if verbose {
        print_line_entries(&diff_result, &indexer.symbol_to_file);
    }
    let display_duration = display_start.elapsed();
    verbose_println_with_timing(
        verbose,
        "\n=== Local Display Complete ===",
        display_duration,
    );

    // Segmentation Phase
    let segment_start = Instant::now();
    let file_changes = get_segmented_file_changes(&indexer.symbol_to_file, &diff_result);
    let segment_duration = segment_start.elapsed();

    // LLM Review Phase
    let review_start = Instant::now();
    if verbose {
        println!(
            "\n=== Sending to LLM for Structured Review (Segmentation: {:?}) ===",
            segment_duration
        );
    } else {
        println!("\n🔍 Reviewing {} file(s)...", file_changes.len());
    }

    let llm_client = OpenAIClient::default();
    let commit_template = config.get_commit_template().unwrap_or_else(|e| {
        eprintln!("Warning: Using default commit template 'feat({{scope}}): {{description}}\\n\\n{{files}}' due to error: {}", e);
        "feat({scope}): {description}\n\n{files}".to_string()
    });

    let reviewer = Reviewer::new(
        Box::new(llm_client),
        output_dir.to_string_lossy().to_string(),
        commit_template,
    );

    match reviewer.review(&file_changes).await {
        Ok(review_results) => {
            let review_duration = review_start.elapsed();
            verbose_println_with_timing(
                verbose,
                "\n=== LLM Code Review (Structured) ===",
                review_duration,
            );

            // Display Results Phase
            let display_results_start = Instant::now();

            // Print structured results
            for result in &review_results {
                println!("\n📁 File: {}", result.file_path);

                if result.comments.is_empty() {
                    println!("✅ No issues found!");
                    continue;
                }

                // Group comments by type
                let issues: Vec<_> = result
                    .comments
                    .iter()
                    .filter(|c| c.comment_type == "issue")
                    .collect();
                let suggestions: Vec<_> = result
                    .comments
                    .iter()
                    .filter(|c| c.comment_type == "suggestion")
                    .collect();
                let nits: Vec<_> = result
                    .comments
                    .iter()
                    .filter(|c| c.comment_type == "nit")
                    .collect();

                if !issues.is_empty() {
                    println!("\n🚨 Issues:");
                    for comment in issues {
                        println!(
                            "  {}:{}: {}",
                            result.file_path, comment.line, comment.content
                        );
                    }
                }

                if !suggestions.is_empty() {
                    println!("\n💡 Suggestions:");
                    for comment in suggestions {
                        println!(
                            "  {}:{}: {}",
                            result.file_path, comment.line, comment.content
                        );
                    }
                }

                if !nits.is_empty() {
                    println!("\n🔧 Nits:");
                    for comment in nits {
                        println!(
                            "  {}:{}: {}",
                            result.file_path, comment.line, comment.content
                        );
                    }
                }
            }
            let display_results_duration = display_results_start.elapsed();

            // Formatted Review Phase
            let format_start = Instant::now();
            verbose_println_with_timing(
                verbose,
                "\n=== Formatted Review (Display) ===",
                display_results_duration,
            );
            let formatted_review = Reviewer::format_review_results(&review_results);
            let format_duration = format_start.elapsed();
            println!("{}", formatted_review);
            verbose_println_with_timing(
                verbose,
                "\n=== Formatted Review Complete ===",
                format_duration,
            );

            // JSON Save Phase
            let save_start = Instant::now();
            match reviewer.save_review_to_json(&review_results) {
                Ok(filepath) => {
                    let save_duration = save_start.elapsed();
                    if verbose {
                        println!(
                            "\n💾 Review results saved to: {} - {:?}",
                            filepath, save_duration
                        );
                    } else {
                        println!("\n💾 Review saved to: {}", filepath);
                    }
                }
                Err(e) => {
                    eprintln!("❌ Failed to save JSON file: {}", e);
                }
            }

            // Commit Message Suggestion Phase
            let commit_start = Instant::now();
            verbose_println(verbose, "\n=== Generating Commit Message Suggestion ===");
            match reviewer.suggest_commit_message(&file_changes).await {
                Ok(commit_message) => {
                    let commit_duration = commit_start.elapsed();
                    if verbose {
                        println!("\n📝 Suggested Commit Message ({:?}):", commit_duration);
                    } else {
                        println!("\n📝 Suggested Commit Message:");
                    }
                    println!("{}", commit_message);
                }
                Err(e) => {
                    eprintln!("❌ Failed to generate commit message: {}", e);
                }
            }
        }
        Err(e) => {
            eprintln!("Error getting LLM review: {}", e);
        }
    }

    let total_duration = total_start.elapsed();
    if verbose {
        println!("\n🎯 Total Review Time: {:?}", total_duration);
    } else {
        println!("\n✅ Review completed in {:?}", total_duration);
    }

    Ok(())
}
