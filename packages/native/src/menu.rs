//! Native macOS menu bar with a "Config…" entry.
use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    accelerator::{Accelerator, Code, Modifiers},
};

const CONFIG_ID: &str = "open-config";

pub fn install() {
    let menu = Menu::new();
    let config = MenuItem::with_id(
        CONFIG_ID,
        "Config…",
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::Comma)),
    );
    let app = Submenu::with_items(
        "GitHub Dashboard",
        true,
        &[
            &PredefinedMenuItem::about(None, None),
            &PredefinedMenuItem::separator(),
            &config,
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(None),
        ],
    )
    .expect("app menu");
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ],
    )
    .expect("edit menu");
    let window = Submenu::with_items(
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::fullscreen(None),
        ],
    )
    .expect("window menu");
    menu.append_items(&[&app, &edit, &window])
        .expect("menu bar");
    menu.init_for_nsapp();
    // The menu must outlive the app.
    std::mem::forget(menu);
}

/// Handle pending menu clicks. `report` receives user-facing errors.
pub fn poll(mut report: impl FnMut(String)) {
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        if event.id().as_ref() == CONFIG_ID {
            let result = open_config();
            if let Err(error) = result {
                report(error);
            }
        }
    }
}

/// Open `config.yml` in the default text editor.
pub fn open_config() -> Result<(), String> {
    let path = crate::engine::config_path().map_err(|e| e.to_string())?;
    let status = std::process::Command::new("open")
        .arg("-t")
        .arg(&path)
        .status()
        .map_err(|e| e.to_string())?;
    status
        .success()
        .then_some(())
        .ok_or(format!("Cannot open {}", path.display()))
}
