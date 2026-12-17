//! Buckshot Roulette Wii U BYOA Builder (placeholder stub — owned by Flagship #3).

use crate::byoa::{
    BuildContext, BuiltArtifact, ByoaBuilder, ByoaGameInfo, InputInspection, InspectContext,
    OutputFormat,
};
use crate::byoa::inputs::VirtualSource;
use anyhow::{bail, Result};
use std::sync::Arc;

pub struct BuckshotBuilder;

impl BuckshotBuilder {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BuckshotBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ByoaBuilder for BuckshotBuilder {
    fn info(&self) -> ByoaGameInfo {
        ByoaGameInfo {
            id: "buckshot-roulette".to_string(),
            slug: "buckshot".to_string(),
            title: "Buckshot Roulette".to_string(),
            subtitle: "Native C++20/GX2 · Local 1v1 · 1080p CAS".to_string(),
            port_version: "Build 127 v55".to_string(),
            title_id: "000500001337B001".to_string(),
            accent_hex: "#F87171".to_string(),
            supported_outputs: vec![OutputFormat::Wuhb, OutputFormat::Wup, OutputFormat::Decrypted],
            build_available: true,
            legal_source_hint: "Your legal PC copy of Buckshot Roulette (Steam / itch.io)".to_string(),
            accepted_formats_hint: "Steam/itch.io folder, .pck, .exe, .app, .zip".to_string(),
            needs_secondary_input: false,
            secondary_input_hint: None,
            default_wuhb_filename: Some("BuckshotRoulette.wuhb".to_string()),
            default_wup_folder_name: Some("BuckshotRoulette_WiiU".to_string()),
            default_decrypted_folder_name: Some("BuckshotRoulette_WiiU-Decrypted".to_string()),
            legal_blockers: vec![],
        }
    }

    fn inspect(
        &self,
        _source: Arc<dyn VirtualSource>,
        _ctx: &InspectContext<'_>,
    ) -> Result<Option<InputInspection>> {
        Ok(None)
    }

    fn build(
        &self,
        _source: Arc<dyn VirtualSource>,
        _format: OutputFormat,
        _ctx: &BuildContext<'_>,
    ) -> Result<BuiltArtifact> {
        bail!("Buckshot Roulette BYOA builder implementation pending from Flagship #3")
    }
}

