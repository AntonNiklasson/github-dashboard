//! Dev-only command palette (⌘K). Compiled into debug builds only.
use eframe::egui::{self, RichText};

#[derive(Clone, Copy)]
pub enum Action {
    Playground,
    Refresh,
    ToggleTheme,
    #[cfg(target_os = "macos")]
    OpenConfig,
}

const ACTIONS: &[(&str, Action)] = &[
    ("Open card playground", Action::Playground),
    ("Refresh", Action::Refresh),
    ("Toggle theme", Action::ToggleTheme),
    #[cfg(target_os = "macos")]
    ("Open config", Action::OpenConfig),
];

#[derive(Default)]
pub struct Palette {
    query: String,
    selected: usize,
}

/// Draw the palette. Returns `Some(None)` to close, `Some(Some(a))` to run `a`.
pub fn show(ctx: &egui::Context, palette: &mut Palette) -> Option<Option<Action>> {
    let query = palette.query.to_lowercase();
    let matches: Vec<&(&str, Action)> = ACTIONS
        .iter()
        .filter(|(name, _)| name.to_lowercase().contains(&query))
        .collect();
    palette.selected = palette.selected.min(matches.len().saturating_sub(1));
    let (up, down, enter, escape) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if escape {
        return Some(None);
    }
    if up {
        palette.selected = palette.selected.saturating_sub(1);
    }
    if down {
        palette.selected = (palette.selected + 1).min(matches.len().saturating_sub(1));
    }
    if enter && let Some((_, action)) = matches.get(palette.selected) {
        return Some(Some(*action));
    }
    let mut result = None;
    egui::Window::new("command-palette")
        .title_bar(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0))
        .fixed_size(egui::vec2(360.0, 0.0))
        .show(ctx, |ui| {
            let input = ui.add(
                egui::TextEdit::singleline(&mut palette.query)
                    .hint_text("Dev command…")
                    .desired_width(f32::INFINITY),
            );
            input.request_focus();
            ui.separator();
            for (index, (name, action)) in matches.iter().enumerate() {
                let label = ui.selectable_label(index == palette.selected, *name);
                if label.clicked() {
                    result = Some(Some(*action));
                }
            }
            if matches.is_empty() {
                ui.label(RichText::new("No match").weak());
            }
            ui.label(RichText::new("dev build only").small().weak());
        });
    result
}

/// Launch the playground as a separate process from the current binary.
pub fn spawn_playground() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .arg("--playground")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
