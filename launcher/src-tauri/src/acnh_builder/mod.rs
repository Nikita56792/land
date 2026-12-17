pub mod kit;
pub mod runner;
pub mod switch_ingest;
pub mod wup_pack;

pub use kit::{
    current_platform_key, default_workspace_root, ensure_clean_room_kit, fetch_kit_manifest,
    is_ascii_safe_path, KitArtifact, KitManifest, ResolvedKit, DEFAULT_KIT_MANIFEST_FILE,
};
pub use runner::{
    clear_build_cache, clear_build_cache_at, inspect_cache_status, inspect_cache_status_at,
    run_acnh_build, AcnhBuildProgress, AcnhBuildRequest, AcnhBuildResult, AcnhCacheStatus,
};
pub use switch_ingest::{
    discover_prod_keys, extract_switch_source, inspect_switch_source, ExtractedSwitchDump,
    SwitchSourceInspection, EXPECTED_MAIN_SHA256, EXPECTED_SDK_SHA256,
};
pub use wup_pack::{
    copy_dir_verified, discover_otp_candidates, load_common_key, pack_title_to_wup,
    verify_wup_dir, WupPackResult,
};
