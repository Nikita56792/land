fn main() {
    #[cfg(feature = "gui")]
    {
        // Re-embed the window and executable icons even when only artwork changes.
        println!("cargo:rerun-if-changed=icons");
        tauri_build::build();
    }
}
