pub mod buckshot;
pub mod minecraft;
pub mod slime_rancher;

use super::ByoaBuilder;
use std::sync::Arc;

/// Returns all built-in BYOA game builders.
/// External games (e.g. ACNH) can register via `crate::byoa::register_external_builder(...)`
/// without editing this file.
pub fn builtin_builders() -> Vec<Arc<dyn ByoaBuilder>> {
    vec![
        Arc::new(minecraft::MinecraftBuilder::new()),
        Arc::new(buckshot::BuckshotBuilder::new()),
        Arc::new(slime_rancher::SlimeRancherBuilder::new()),
    ]
}
