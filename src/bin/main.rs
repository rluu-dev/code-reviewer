use code_reviewer::{config, git};

fn main() {
    let config = config::Config::new();
    println!("config: {:?}", config);

    let git = git::Git::new();
    println!("git: {:?}", git.get_diff());
}
