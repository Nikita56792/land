//! Standalone zero-dependency Parhelio Minecraft: Wii U Edition DualScreen BYOA Builder.

#[path = "parhelio-byoa-cli.rs"]
#[allow(dead_code)]
mod cli;

fn main() {
    cli::run_standalone_cli(
        Some("minecraft-wiiu"),
        "Minecraft: Wii U Edition DualScreen — Parhelio BYOA Builder",
    );
}
