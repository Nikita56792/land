pub mod byoa;
pub mod catalog;
pub mod decrypt;
#[cfg(feature = "gui")]
pub mod downloader;
pub mod drives;
#[cfg(feature = "gui")]
pub mod installer;
pub mod mirrors;

#[cfg(feature = "gui")]
mod gui_app {
    use crate::byoa::{
        self, BuildRequest, BuildResult, ByoaGameInfo, InputInspection, InspectRequest,
    };
    use crate::catalog;
    use crate::drives::{self, DriveInfo};
    use crate::installer::{self, InstallRequest, InstallResult};
    use crate::mirrors::{self, MirrorStatus};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tauri::{AppHandle, Emitter, State};
    use tokio::sync::Mutex;

    pub struct AppState {
        pub cancel_flag: Arc<AtomicBool>,
        pub install_lock: Arc<Mutex<()>>,
        pub byoa_cancel_flag: Arc<AtomicBool>,
        pub byoa_lock: Arc<Mutex<()>>,
    }

    impl Default for AppState {
        fn default() -> Self {
            Self {
                cancel_flag: Arc::new(AtomicBool::new(false)),
                install_lock: Arc::new(Mutex::new(())),
                byoa_cancel_flag: Arc::new(AtomicBool::new(false)),
                byoa_lock: Arc::new(Mutex::new(())),
            }
        }
    }

    #[tauri::command]
    async fn fetch_catalog() -> Vec<serde_json::Value> {
        catalog::fetch_catalog().await
    }

    #[tauri::command]
    async fn probe_mirrors() -> Result<Vec<MirrorStatus>, String> {
        Ok(mirrors::probe_all_mirrors().await)
    }

    #[tauri::command]
    async fn list_drives() -> Result<Vec<DriveInfo>, String> {
        tokio::task::spawn_blocking(drives::list_drives)
            .await
            .map_err(|e| format!("Ошибка сканирования дисков: {e}"))
    }

    #[tauri::command]
    async fn eject_drive(mount_path: String) -> Result<String, String> {
        drives::eject_drive(mount_path).await
    }

    #[tauri::command]
    async fn install_package(
        app: AppHandle,
        state: State<'_, AppState>,
        request: InstallRequest,
    ) -> Result<InstallResult, String> {
        let _guard = state.install_lock.try_lock().map_err(|_| {
            "Уже выполняется другая установка. Дождитесь завершения или отмените её.".to_string()
        })?;

        installer::install_package(app, request, Arc::clone(&state.cancel_flag)).await
    }

    #[tauri::command]
    fn cancel_install(state: State<'_, AppState>) -> Result<(), String> {
        state.cancel_flag.store(true, Ordering::SeqCst);
        Ok(())
    }

    #[tauri::command]
    async fn check_installed(
        target_path: String,
        target_mode: String,
    ) -> Result<Vec<String>, String> {
        let path = PathBuf::from(target_path);
        tokio::task::spawn_blocking(move || installer::scan_installed_packages(&path, &target_mode))
            .await
            .map_err(|e| format!("Ошибка проверки установленных игр: {e}"))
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
            tokio::process::Command::new("explorer")
                .arg(&dir_to_open)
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
    // Parhelio BYOA (Bring Your Own Copy) Commands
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
        let _guard = state.byoa_lock.try_lock().map_err(|_| {
            "Уже выполняется сборка BYOA. Дождитесь завершения или отмените её.".to_string()
        })?;

        let cancel = Arc::clone(&state.byoa_cancel_flag);
        tokio::task::spawn_blocking(move || {
            byoa::build_and_install(&request, cancel, &|progress| {
                let _ = app.emit("byoa-progress", &progress);
            })
        })
        .await
        .map_err(|e| format!("Ошибка сборки BYOA: {e}"))?
        .map_err(|e| format!("{e:#}"))
    }

    #[tauri::command]
    fn byoa_cancel(state: State<'_, AppState>) -> Result<(), String> {
        state.byoa_cancel_flag.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn run() {
        tauri::Builder::default()
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_opener::init())
            .manage(AppState::default())
            .invoke_handler(tauri::generate_handler![
                fetch_catalog,
                probe_mirrors,
                list_drives,
                eject_drive,
                install_package,
                cancel_install,
                check_installed,
                open_folder,
                byoa_list_games,
                byoa_inspect_input,
                byoa_build_and_install,
                byoa_cancel,
            ])
            .run(tauri::generate_context!())
            .expect("error while running Parhelio Launcher");
    }
}

#[cfg(feature = "gui")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    gui_app::run();
}
