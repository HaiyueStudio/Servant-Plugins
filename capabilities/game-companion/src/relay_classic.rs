#![windows_subsystem = "console"]
#[allow(dead_code)]
mod coach;
#[allow(dead_code)]
mod protocol;
mod relay;
mod service;
fn main() -> anyhow::Result<()> {
    relay::serve(1)
}
