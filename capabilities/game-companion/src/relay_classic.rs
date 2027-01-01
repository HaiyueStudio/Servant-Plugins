#![windows_subsystem = "console"]
#[allow(dead_code)]
mod coach;
#[allow(dead_code)]
mod protocol;
#[path = "../../../games/orbital-relay/src/relay.rs"]
mod relay;
mod service;
fn main() -> anyhow::Result<()> {
    relay::serve(1)
}
