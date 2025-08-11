use code_reviewer::{config, git};

fn main() -> Result<(), String> {
    let config = config::Config::new();
    println!("config: {:?}", config);
    let git = git::Git::new(config.changes);
    let diff = git.get_diff()?;
    println!("diff: {:?}", diff);
    Ok(())
}
