# Code Reviewer

An AI-powered code review tool that automatically analyzes Git changes and provides intelligent feedback using OpenAI's language models. Designed to catch bugs, suggest improvements, and maintain code quality before commits.

## Features

- **AI-Powered Analysis**: Uses OpenAI's GPT models for intelligent code review
- **Git Integration**: Automatically detects and reviews staged, unstaged, or all changes
- **Context-Aware**: Analyzes related files and symbols for comprehensive understanding
- **Commit Message Generation**: Suggests commit messages based on code changes
- **File Filtering**: Review specific file types using glob patterns
- **JSON Export**: Save detailed review results for analysis and integration
- **Parallel Processing**: Efficient handling of multiple files
- **Debug Mode**: Detailed output for troubleshooting and development

## Quick Start

### Prerequisites

- Rust 1.70+ (with 2024 edition support)
- Git
- Git repository
- OpenAI API key

### Installation

1. Clone the repository:
   ```bash
   git clone <repository-url>
   cd code-reviewer
   ```

2. Build the project:
   ```bash
   cargo build --release
   ```

3. Set up your OpenAI API key:
   ```bash
   export OPENAI_API_KEY="your-api-key-here"
   ```

### Basic Usage

Review all changes in your repository:
```bash
cargo run --bin main
```

Review only staged changes:
```bash
cargo run --bin main -- --changes staged
```

Review specific file types:
```bash
cargo run --bin main -- --file-filter "*.rs"
```

Review with verbose output:
```bash
cargo run --bin main -- --verbose
```

## Usage

### Command Line Options

| Option | Short | Description | Default |
|--------|-------|-------------|---------|
| `--changes` | `-c` | What changes to review: `staged`, `unstaged`, or `all` | `all` |
| `--file-filter` | `-f` | Glob pattern to filter files (e.g., `*.rs`, `src/**/*.py`) | `*` |
| `--path` | `-p` | Path to review (file or directory) | `./` |
| `--output` | `-o` | Directory to save JSON results | `./outputs` |
| `--commit-template-file` | `-t` | Custom commit message template file | None |
| `--verbose` | `-v` | Enable detailed debug output | `false` |

### Examples

Review only Rust files in staged changes:
```bash
cargo run --bin main -- --changes staged --file-filter "*.rs"
```

Review a specific directory:
```bash
cargo run --bin main -- --path ./src --file-filter "*.rs"
```

Use a custom commit template:
```bash
cargo run --bin main -- --commit-template-file ./templates/commit-template.txt
```

Save results to a custom directory:
```bash
cargo run --bin main -- --output ./reviews
```

Debug mode with full details:
```bash
cargo run --bin main -- --verbose
```

## Configuration

### Environment Variables

- `OPENAI_API_KEY`: Your OpenAI API key (required)

### Commit Message Templates

The tool supports custom commit message templates with placeholders:

- `{scope}`: The scope of changes (e.g., "auth", "api")
- `{description}`: Description of the changes
- `{files}`: List of modified files

Default template:
```
feat({scope}): {description}

{files}
```

Custom template example:
```
<package or files>: <short description>
<High level description>

<Key features introduced>

<Resolves>: <Ticket>
<Release Note (if applicable)>
```

## Output Format

### Console Output

The tool provides categorized feedback:

```
Reviewing 2 file(s)...

File: src/main.rs

Issues:
  src/main.rs:42: Potential null pointer dereference in this function

Suggestions:
  src/main.rs:15: Consider using const for this value to improve performance
  src/main.rs:28: This function could be extracted for better reusability

Nits:
  src/main.rs:35: Consider adding a space after the comma for consistency

Review saved to: ./outputs/code_review_20250108_123456.json

Suggested Commit Message:
feat(auth): Add user authentication system

- Implemented login/logout functionality
- Added password validation
- Created user session management

Resolves: #123
```

### JSON Output

Detailed results are saved as timestamped JSON files in the output directory:

```json
[
  {
    "file_path": "src/main.rs",
    "comments": [
      {
        "line": 42,
        "content": "Potential null pointer dereference in this function",
        "type": "issue"
      },
      {
        "line": 15,
        "content": "Consider using const for this value to improve performance",
        "type": "suggestion"
      }
    ]
  }
]
```

## Architecture

The tool consists of several key components:

- **Git Integration**: Analyzes Git diffs and changes
- **Symbol Indexer**: Builds a map of code symbols and their relationships
- **Context Segmenter**: Identifies related files and code context
- **LLM Interface**: Communicates with OpenAI's API
- **Review Engine**: Orchestrates the review process
- **Output Formatter**: Formats results for display and export

## Development

### Building from Source

```bash
# Debug build
cargo build

# Release build
cargo build --release

# Run tests
cargo test

# Run with verbose output
cargo run --bin main -- --verbose
```

### Project Structure

```
src/
├── bin/
│   ├── main.rs           # Main CLI application
│   └── test_parser.rs    # Parser testing utility
├── config.rs             # Configuration and CLI parsing
├── git.rs                # Git integration
├── indexer.rs            # Symbol indexing
├── llm.rs                # LLM interface (OpenAI)
├── llm_tools.rs          # LLM tool definitions
├── parser.rs             # Code parsing (Rust support)
├── reviewer.rs           # Review orchestration
├── segmenter.rs          # Context segmentation
└── lib.rs                # Library exports
```

## Security

- **Path Validation**: Commit template files are validated to prevent directory traversal attacks
- **API Key Security**: API keys are read from environment variables only
- **Safe File Access**: All file operations are restricted to the current directory tree

## License

This project is licensed under the MIT License - see the LICENSE file for details.

## Troubleshooting

### Common Issues

**"No changes to review"**
- Make sure you have uncommitted changes in your Git repository
- Check that your file filter matches your changed files

**"Failed to read commit template file"**
- Ensure the template file exists and is within the current directory
- Check file permissions

**"OpenAI API error"**
- Verify your `OPENAI_API_KEY` environment variable is set correctly
- Check your API key has sufficient credits
- Ensure you have internet connectivity

**"Invalid file path"**
- Use relative paths from the current directory
- Avoid using `../` to access parent directories

### Getting Help

- Check the verbose output (`--verbose`) for detailed debugging information
- Review the JSON output files for structured error details
- Open an issue on GitHub with your error message and configuration
