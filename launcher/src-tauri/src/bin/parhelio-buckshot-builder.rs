//! Standalone zero-dependency Parhelio Buckshot Roulette Wii U BYOA Builder.

#[path = "parhelio-byoa-cli.rs"]
#[allow(dead_code)]
mod cli;

fn main() {
    cli::run_standalone_cli(
        Some("buckshot-roulette"),
        "Buckshot Roulette Wii U — Parhelio BYOA Builder",
    );
}
