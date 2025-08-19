use code_reviewer::parser;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing Rust Tree Parser...\n");

    // Run the demo parser
    parser::demo_parser()?;

    println!("\n✅ Parser test completed successfully!");
    Ok(())
}
