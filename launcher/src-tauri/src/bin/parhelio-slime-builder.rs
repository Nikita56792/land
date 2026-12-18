//! Standalone zero-dependency Parhelio Slime Rancher Wii U BYOA Builder.

#[path = "parhelio-byoa-cli.rs"]
#[allow(dead_code)]
mod cli;

fn main() {
    cli::run_standalone_cli(
        Some("slime-rancher"),
        "Slime Rancher Wii U — Parhelio BYOA Builder",
    );
}
