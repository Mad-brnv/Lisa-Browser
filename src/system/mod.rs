//! Установка в систему и браузер по умолчанию.
//!
//! Windows: копия exe в профиль, ярлык в «Пуске» и регистрация в HKCU — права
//! администратора не нужны. Сделать браузер основным Windows разрешает только
//! пользователю, поэтому открываем нужную страницу параметров.

pub mod clipboard;
pub mod dialog;
pub mod gpu;
pub mod handoff;
pub mod leftover;
pub mod memory;
pub mod mixer;
mod refresh;
pub mod webview2;
mod windows;

pub use windows::strip_web_mark;

pub fn set_app_user_model_id() {
    windows::set_app_user_model_id();
}

use std::path::PathBuf;

use serde::Serialize;

/// Этот процесс стал главным окном профиля: отмечаем версию в профиле
/// и в фоне подтягиваем устаревшую установленную копию (Windows).
/// Возвращает прежнюю версию, если Lisa с неё обновился.
pub fn started(paths: &crate::storage::Paths) -> Option<crate::update::Version> {
    let before = handoff::record(paths);
    refresh::spawn();
    before
}

/// Что интерфейс показывает в разделе «Система» и на экране приветствия.
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub platform: &'static str,
    pub installed: bool,
    pub default_browser: bool,
    /// Браузеры, из которых можно перенести закладки и историю.
    pub browsers: Vec<crate::storage::import::Found>,
    /// Можно ли установить из самого приложения.
    pub can_install: bool,
    pub version: &'static str,
    /// Что увидят сайты с каждым пресетом User-Agent (`default` — строка движка).
    pub agents: Vec<(crate::tabs::identity::Agent, String)>,
}

pub fn status() -> Status {
    Status {
        platform: "windows",
        installed: is_installed(),
        default_browser: is_default_browser(),
        browsers: crate::storage::import::detect(),
        can_install: true,
        version: crate::update::current_string(),
        agents: crate::tabs::identity::presets(),
    }
}

/// `%LOCALAPPDATA%\Programs\LisaBrowser\lisa.exe`
pub fn install_path() -> Option<PathBuf> {
    let base = directories::BaseDirs::new()?;
    Some(
        base.data_local_dir()
            .join("Programs")
            .join("LisaBrowser")
            .join("lisa.exe"),
    )
}

pub fn is_installed() -> bool {
    let (Ok(current), Some(target)) = (std::env::current_exe(), install_path()) else {
        return false;
    };
    same_file(&current, &target)
}

fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

pub use self::windows::{install, is_default_browser, uninstall};

/// Делает Lisa браузером по умолчанию. `Ok(true)` — готово сразу,
/// `Ok(false)` — открыты системные параметры, выбор за пользователем.
pub fn make_default() -> anyhow::Result<bool> {
    self::windows::open_default_apps()?;
    Ok(false)
}
