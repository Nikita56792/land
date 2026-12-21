pub mod acnh_builder;
pub mod byoa;
pub mod catalog;
pub mod decrypt;
pub mod drives;
pub mod mirrors;

#[cfg(feature = "gui")]
mod gui_app {
    use crate::acnh_builder;
    use crate::byoa::{
        self, BuildRequest, BuildResult, ByoaGameInfo, InputInspection, InspectRequest,
    };
    use crate::catalog;
    use crate::drives::{self, DriveInfo};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
    use tokio::sync::{Mutex, OwnedMutexGuard};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum OpKind {
        Byoa,
        Acnh,
        Maintenance,
    }

    struct ActiveOp {
        kind: OpKind,
        cancel: Arc<AtomicBool>,
    }

    struct ActiveOpGuard {
        active_op: Arc<std::sync::Mutex<Option<ActiveOp>>>,
        _lock: OwnedMutexGuard<()>,
    }

    impl Drop for ActiveOpGuard {
        fn drop(&mut self) {
            let mut slot = self.active_op.lock().unwrap_or_else(|e| e.into_inner());
            *slot = None;
        }
    }

    pub struct AppState {
        operation_lock: Arc<Mutex<()>>,
        active_op: Arc<std::sync::Mutex<Option<ActiveOp>>>,
    }

    impl Default for AppState {
        fn default() -> Self {
            Self {
                operation_lock: Arc::new(Mutex::new(())),
                active_op: Arc::new(std::sync::Mutex::new(None)),
            }
        }
    }

    impl AppState {
        fn active_op_kind(&self) -> Option<OpKind> {
            self.active_op
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .map(|op| op.kind)
        }

        fn is_operation_active(&self) -> bool {
            self.active_op
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
        }

        fn try_begin_op(
            &self,
            kind: OpKind,
            busy_message: impl FnOnce(Option<OpKind>) -> String,
        ) -> Result<(ActiveOpGuard, Arc<AtomicBool>), String> {
            let lock = Arc::clone(&self.operation_lock)
                .try_lock_owned()
                .map_err(|_| busy_message(self.active_op_kind()))?;
            let cancel = Arc::new(AtomicBool::new(false));
            {
                let mut slot = self.active_op.lock().unwrap_or_else(|e| e.into_inner());
                *slot = Some(ActiveOp {
                    kind,
                    cancel: Arc::clone(&cancel),
                });
            }
            let guard = ActiveOpGuard {
                active_op: Arc::clone(&self.active_op),
                _lock: lock,
            };
            Ok((guard, cancel))
        }

        fn cancel_op(&self, kind: OpKind) {
            let slot = self.active_op.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(op) = slot.as_ref() {
                if op.kind == kind {
                    op.cancel.store(true, Ordering::SeqCst);
                }
            }
        }
    }

    #[cfg(any(target_os = "windows", test))]
    fn normalize_windows_explorer_path(path: &std::path::Path) -> PathBuf {
        let normalized = path.to_string_lossy().replace('/', "\\");
        if let Some(rest) = normalized.strip_prefix(r"\\?\UNC\") {
            PathBuf::from(format!(r"\\{rest}"))
        } else if let Some(rest) = normalized.strip_prefix(r"\\?\") {
            PathBuf::from(rest)
        } else {
            PathBuf::from(normalized)
        }
    }

    #[tauri::command]
    async fn fetch_catalog() -> Vec<serde_json::Value> {
        catalog::fetch_catalog().await
    }

    #[tauri::command]
    async fn list_drives() -> Result<Vec<DriveInfo>, String> {
        tokio::task::spawn_blocking(drives::list_drives)
            .await
            .map_err(|e| format!("Ошибка сканирования дисков: {e}"))
    }

    #[tauri::command]
    async fn eject_drive(state: State<'_, AppState>, mount_path: String) -> Result<String, String> {
        let (_op_guard, _cancel) = state.try_begin_op(OpKind::Maintenance, |_| {
            "Нельзя безопасно извлечь накопитель во время установки или сборки игры.".to_string()
        })?;
        drives::eject_drive(mount_path).await
    }

    #[tauri::command]
    async fn open_folder(path: String) -> Result<(), String> {
        let target = PathBuf::from(path.trim());
        if !target.exists() {
            return Err(format!("Путь не найден: {path}"));
        }

        let dir_to_open = if target.is_file() {
            target
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| target.clone())
        } else {
            target
        };

        #[cfg(target_os = "macos")]
        {
            tokio::process::Command::new("open")
                .arg(&dir_to_open)
                .spawn()
                .map_err(|e| format!("Не удалось открыть Finder: {e}"))?;
        }

        #[cfg(target_os = "windows")]
        {
            let explorer_dir = normalize_windows_explorer_path(&dir_to_open);
            tokio::process::Command::new("explorer")
                .arg(&explorer_dir)
                .spawn()
                .map_err(|e| format!("Не удалось открыть Проводник: {e}"))?;
        }

        #[cfg(target_os = "linux")]
        {
            tokio::process::Command::new("xdg-open")
                .arg(&dir_to_open)
                .spawn()
                .map_err(|e| format!("Не удалось открыть файловый менеджер: {e}"))?;
        }

        Ok(())
    }

    // =========================================================================
    // Local Copy Builder Commands
    // =========================================================================

    #[tauri::command]
    fn byoa_list_games() -> Vec<ByoaGameInfo> {
        byoa::list_games()
    }

    #[tauri::command]
    async fn byoa_inspect_input(request: InspectRequest) -> Result<InputInspection, String> {
        tokio::task::spawn_blocking(move || byoa::inspect_input(&request))
            .await
            .map_err(|e| format!("Ошибка проверки файла: {e}"))?
            .map_err(|e| format!("{e:#}"))
    }

    #[tauri::command]
    async fn byoa_build_and_install(
        app: AppHandle,
        state: State<'_, AppState>,
        request: BuildRequest,
    ) -> Result<BuildResult, String> {
        let (_op_guard, cancel) = state.try_begin_op(OpKind::Byoa, |active| match active {
            Some(OpKind::Acnh) => {
                "Уже выполняется сборка игры. Дождитесь завершения или отмените её.".to_string()
            }
            _ => "Уже выполняется сборка из локальной копии. Дождитесь завершения или отмените её."
                .to_string(),
        })?;

        tokio::task::spawn_blocking(move || {
            byoa::build_and_install(&request, cancel, &|progress| {
                let _ = app.emit("byoa-progress", &progress);
            })
        })
        .await
        .map_err(|e| format!("Ошибка сборки игры: {e}"))?
        .map_err(|e| format!("{e:#}"))
    }

    #[tauri::command]
    fn byoa_cancel(state: State<'_, AppState>) -> Result<(), String> {
        state.cancel_op(OpKind::Byoa);
        Ok(())
    }

    #[tauri::command]
    async fn byoa_discover_wiiu_keys(
        priority_dirs: Option<Vec<String>>,
    ) -> Result<Vec<String>, String> {
        tokio::task::spawn_blocking(move || {
            let dirs: Vec<PathBuf> = priority_dirs
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            byoa::discover_wiiu_key_candidates(&dirs)
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        })
        .await
        .map_err(|e| format!("Ошибка поиска ключей Wii U: {e}"))
    }

    // =========================================================================
    // Animal Crossing: New Horizons Clean-Room Builder Commands
    // =========================================================================

    #[tauri::command]
    async fn acnh_inspect_source(
        source_path: String,
        prod_keys_path: Option<String>,
    ) -> Result<acnh_builder::SwitchSourceInspection, String> {
        tokio::task::spawn_blocking(move || {
            let src = PathBuf::from(source_path.trim());
            let keys = prod_keys_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from);
            acnh_builder::inspect_switch_source(&src, keys.as_deref())
        })
        .await
        .map_err(|e| format!("Ошибка проверки источника Switch: {e}"))?
    }

    #[tauri::command]
    async fn acnh_discover_prod_keys(source_path: String) -> Option<String> {
        tokio::task::spawn_blocking(move || {
            let src = PathBuf::from(source_path.trim());
            acnh_builder::discover_prod_keys(&src, None)
                .map(|p| p.to_string_lossy().into_owned())
        })
        .await
        .ok()
        .flatten()
    }

    #[tauri::command]
    async fn acnh_discover_otp() -> Result<Vec<String>, String> {
        tokio::task::spawn_blocking(acnh_builder::discover_otp_candidates)
            .await
            .map_err(|e| format!("Ошибка поиска otp.bin: {e}"))
    }

    #[tauri::command]
    async fn acnh_cache_status() -> Result<acnh_builder::AcnhCacheStatus, String> {
        tokio::task::spawn_blocking(acnh_builder::inspect_cache_status)
            .await
            .map_err(|e| format!("Ошибка проверки кэша ACNH: {e}"))
    }

    #[tauri::command]
    async fn acnh_clear_cache(
        state: State<'_, AppState>,
        keep_kit: bool,
    ) -> Result<(), String> {
        let (_op_guard, _cancel) = state.try_begin_op(OpKind::Maintenance, |_| {
            "Невозможно очистить кэш во время активной установки или сборки. Дождитесь завершения или отмените её."
                .to_string()
        })?;

        tokio::task::spawn_blocking(move || acnh_builder::clear_build_cache(keep_kit))
            .await
            .map_err(|e| format!("Ошибка очистки кэша ACNH: {e}"))?
    }

    #[tauri::command]
    async fn acnh_start_build(
        app: AppHandle,
        state: State<'_, AppState>,
        request: acnh_builder::AcnhBuildRequest,
    ) -> Result<acnh_builder::AcnhBuildResult, String> {
        let (_op_guard, cancel) = state.try_begin_op(OpKind::Acnh, |_| {
            "Уже выполняется другая установка или сборка. Дождитесь завершения или отмените её."
                .to_string()
        })?;

        let app_emit = app.clone();
        acnh_builder::run_acnh_build(request, cancel, move |p| {
            let _ = app_emit.emit("acnh-build-progress", p);
        })
        .await
    }

    #[tauri::command]
    fn acnh_cancel_build(state: State<'_, AppState>) -> Result<(), String> {
        state.cancel_op(OpKind::Acnh);
        Ok(())
    }

    pub fn run() {
        let app = tauri::Builder::default()
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_opener::init())
            .manage(AppState::default())
            .on_window_event(|window, event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<AppState>();
                    if state.is_operation_active() {
                        api.prevent_close();
                        let _ = window.app_handle().emit("parhelio-close-blocked", ());
                    }
                }
            })
            .invoke_handler(tauri::generate_handler![
                fetch_catalog,
                list_drives,
                eject_drive,
                open_folder,
                byoa_list_games,
                byoa_inspect_input,
                byoa_build_and_install,
                byoa_cancel,
                byoa_discover_wiiu_keys,
                acnh_inspect_source,
                acnh_discover_prod_keys,
                acnh_discover_otp,
                acnh_cache_status,
                acnh_clear_cache,
                acnh_start_build,
                acnh_cancel_build,
            ])
            .build(tauri::generate_context!())
            .expect("error while building Parhelio Launcher");

        app.run(|app_handle, event| {
            if let RunEvent::ExitRequested { api, .. } = event {
                let state = app_handle.state::<AppState>();
                if state.is_operation_active() {
                    api.prevent_exit();
                    let _ = app_handle.emit("parhelio-close-blocked", ());
                }
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn operation_lock_enforces_exclusivity_and_raii_cleanup() {
            let state = AppState::default();
            assert!(!state.is_operation_active());

            let (guard, cancel_byoa) = state
                .try_begin_op(OpKind::Byoa, |_| "busy".to_string())
                .expect("first op must acquire lock");
            assert!(state.is_operation_active());
            assert_eq!(state.active_op_kind(), Some(OpKind::Byoa));

            // Concurrent operation must fail immediately and report active kind
            let err = state
                .try_begin_op(OpKind::Acnh, |active| format!("busy:{active:?}"))
                .err()
                .expect("second op must fail while first holds lock");
            assert_eq!(err, "busy:Some(Byoa)");

            // Cross-cancelling wrong operation kinds must NOT flip Byoa's token
            state.cancel_op(OpKind::Acnh);
            state.cancel_op(OpKind::Maintenance);
            assert!(!cancel_byoa.load(Ordering::SeqCst));

            // Matching cancel flips Byoa's token
            state.cancel_op(OpKind::Byoa);
            assert!(cancel_byoa.load(Ordering::SeqCst));

            // Dropping guard releases lock and clears active_op
            drop(guard);
            assert!(!state.is_operation_active());
            assert_eq!(state.active_op_kind(), None);

            // Stale cancel while idle must not affect the next job's freshly minted token
            state.cancel_op(OpKind::Acnh);
            let (acnh_guard, cancel_acnh) = state
                .try_begin_op(OpKind::Acnh, |_| "busy".to_string())
                .expect("next op must acquire lock after drop");
            assert!(!cancel_acnh.load(Ordering::SeqCst));
            assert!(!Arc::ptr_eq(&cancel_byoa, &cancel_acnh));

            state.cancel_op(OpKind::Byoa);
            state.cancel_op(OpKind::Maintenance);
            assert!(!cancel_acnh.load(Ordering::SeqCst));
            state.cancel_op(OpKind::Acnh);
            assert!(cancel_acnh.load(Ordering::SeqCst));
            drop(acnh_guard);
            assert!(!state.is_operation_active());

            // Maintenance operation acquires and releases lock cleanly
            let (maint_guard, cancel_maint) = state
                .try_begin_op(OpKind::Maintenance, |_| "busy".to_string())
                .expect("maintenance op must acquire lock when idle");
            assert_eq!(state.active_op_kind(), Some(OpKind::Maintenance));
            state.cancel_op(OpKind::Byoa);
            assert!(!cancel_maint.load(Ordering::SeqCst));
            state.cancel_op(OpKind::Maintenance);
            assert!(cancel_maint.load(Ordering::SeqCst));
            drop(maint_guard);
            assert!(!state.is_operation_active());
        }

        #[test]
        fn windows_explorer_path_strips_verbatim_prefix_and_normalizes_slashes() {
            use std::path::Path;
            assert_eq!(
                normalize_windows_explorer_path(Path::new(r"\\?\C:\Users\Player\Games")),
                PathBuf::from(r"C:\Users\Player\Games")
            );
            assert_eq!(
                normalize_windows_explorer_path(Path::new(r"\\?\UNC\server\share\WiiU")),
                PathBuf::from(r"\\server\share\WiiU")
            );
            assert_eq!(
                normalize_windows_explorer_path(Path::new("D:/install/Minecraft_WiiU")),
                PathBuf::from(r"D:\install\Minecraft_WiiU")
            );
            assert_eq!(
                normalize_windows_explorer_path(Path::new(r"\\?\E:/wiiu/apps")),
                PathBuf::from(r"E:\wiiu\apps")
            );
        }
    }
}

#[cfg(feature = "gui")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    gui_app::run();
}
