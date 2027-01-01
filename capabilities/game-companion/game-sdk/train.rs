#[path = "../src/package_files.rs"]
mod package_files;
#[path = "../src/policy_lab.rs"]
mod policy_lab;
fn main() -> anyhow::Result<()> {
    let file = std::env::args_os()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("expected a game.policy/v2 JSON file"))?;
    policy_lab::run_file(std::path::Path::new(&file))
}
