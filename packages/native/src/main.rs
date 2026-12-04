mod engine;
mod ui;
use eframe::egui::{self, Color32, RichText};
use engine::{Board, Engine, Item};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{sync::mpsc, time::Duration};

enum Command {
    Refresh,
    Details(Item),
    Action(Item, String, Option<Value>),
    Restore,
}
enum Event {
    Board(Board),
    Details(String, engine::Result<Value>),
    Message(String),
}
fn worker(rx: mpsc::Receiver<Command>, tx: mpsc::Sender<Event>, demo: bool) {
    if demo {
        let _ = tx.send(Event::Board(demo_board()));
        while let Ok(command) = rx.recv() {
            match command {
                Command::Details(item) => {
                    let _=tx.send(Event::Details(item.key(),Ok(json!({"comments":[{"user":{"login":"reviewer"},"body":"Looks good. Please add a regression test."}],"reviews":[],"files":[{"filename":"src/dashboard.rs","status":"modified","additions":2,"deletions":1,"patch":"@@ -1,2 +1,3 @@\n-old dashboard\n+native dashboard\n+offline cache"}]}))));
                }
                Command::Refresh => {
                    let _ = tx.send(Event::Board(demo_board()));
                }
                _ => {
                    let _ = tx.send(Event::Message(
                        "Demo mode: no changes sent to GitHub".into(),
                    ));
                }
            }
        }
        return;
    }
    let mut engine = match Engine::open(Engine::default_path()) {
        Ok(e) => e,
        Err(e) => {
            let _ = tx.send(Event::Message(e));
            return;
        }
    };
    if let Ok(config) = engine::config() {
        let _ = tx.send(Event::Board(engine.cached(&config)));
    }
    let refresh = |engine: &mut Engine| match engine::config() {
        Ok(c) => {
            let _ = tx.send(Event::Board(engine.cycle(&c)));
        }
        Err(e) => {
            let _ = tx.send(Event::Message(e));
        }
    };
    refresh(&mut engine);
    loop {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(Command::Refresh) | Err(mpsc::RecvTimeoutError::Timeout) => refresh(&mut engine),
            Err(_) => break,
            Ok(Command::Restore) => match engine.restore() {
                Ok(()) => refresh(&mut engine),
                Err(e) => {
                    let _ = tx.send(Event::Message(e));
                }
            },
            Ok(Command::Details(item)) => {
                let result = engine::config()
                    .and_then(|c| {
                        c.instances
                            .into_iter()
                            .find(|i| i.host() == item.instance)
                            .ok_or("Instance removed from configuration".into())
                    })
                    .and_then(|i| engine.details(&i, &item));
                let _ = tx.send(Event::Details(item.key(), result));
            }
            Ok(Command::Action(item, action, body)) => {
                let result = engine::config()
                    .and_then(|c| {
                        c.instances
                            .into_iter()
                            .find(|i| i.host() == item.instance)
                            .ok_or("Instance removed from configuration".into())
                    })
                    .and_then(|i| engine.action(&i, &item, &action, body));
                match result {
                    Ok(()) => {
                        let _ = tx.send(Event::Message("Action completed".into()));
                        refresh(&mut engine);
                    }
                    Err(e) => {
                        let _ = tx.send(Event::Message(e));
                    }
                }
            }
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    instance: String,
    filter: String,
    sort: usize,
    light: bool,
    zoom: f32,
}
struct Dashboard {
    board: Board,
    rx: mpsc::Receiver<Event>,
    tx: mpsc::Sender<Command>,
    settings: Settings,
    selected: Option<Item>,
    details: Option<engine::Result<Value>>,
    tab: usize,
    message: String,
    busy: bool,
    help: bool,
    confirm: Option<(Item, String)>,
    focus: (usize, usize),
    comment: String,
    file: String,
    line: u32,
    left: bool,
}
impl Dashboard {
    fn send(&mut self, command: Command) {
        if self.tx.send(command).is_ok() {
            self.busy = true;
        } else {
            self.message = "Background worker stopped; restart the app".into();
        }
    }
    fn select(&mut self, item: Item) {
        self.details = None;
        self.tab = 0;
        if item.kind != 2 {
            self.send(Command::Details(item.clone()));
        }
        self.selected = Some(item);
    }
    fn visible(&self, kind: usize) -> Vec<Item> {
        let filter = self.settings.filter.to_lowercase();
        let mut items: Vec<_> = self
            .board
            .items
            .iter()
            .filter(|i| {
                i.kind == kind
                    && (self.settings.instance.is_empty() || i.instance == self.settings.instance)
                    && format!("{} {} {}", i.title(), i.repo(), i.label)
                        .to_lowercase()
                        .contains(&filter)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| match self.settings.sort {
            1 => a.repo().cmp(b.repo()).then(a.title().cmp(b.title())),
            2 => a.title().cmp(b.title()),
            3 => a.text("createdAt").cmp(b.text("createdAt")),
            4 => {
                let rank = |item: &Item| {
                    match item.data["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"]
                        .as_str()
                        .unwrap_or("")
                    {
                        "FAILURE" | "ERROR" => 0,
                        "PENDING" | "EXPECTED" => 1,
                        "SUCCESS" => 2,
                        _ => 3,
                    }
                };
                rank(a).cmp(&rank(b))
            }
            _ => b
                .text(if kind == 2 { "updated_at" } else { "updatedAt" })
                .cmp(a.text(if kind == 2 { "updated_at" } else { "updatedAt" })),
        });
        items
    }
    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.confirm.is_some() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.selected = None;
            self.help = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::R)) {
            self.send(Command::Refresh);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::H) || i.key_pressed(egui::Key::ArrowLeft)) {
            self.focus.0 = self.focus.0.saturating_sub(1);
            self.focus.1 = 0;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::L) || i.key_pressed(egui::Key::ArrowRight)) {
            self.focus.0 = (self.focus.0 + 1).min(2);
            self.focus.1 = 0;
        }
        if self.selected.is_some() {
            for (key, tab) in [
                (egui::Key::Num1, 0),
                (egui::Key::Num2, 1),
                (egui::Key::Num3, 2),
            ] {
                if ctx.input(|i| i.key_pressed(key)) {
                    self.tab = tab;
                }
            }
        }
        let items = self.visible(self.focus.0);
        if ctx.input(|i| i.key_pressed(egui::Key::J) || i.key_pressed(egui::Key::ArrowDown)) {
            self.focus.1 = (self.focus.1 + 1).min(items.len().saturating_sub(1));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::K) || i.key_pressed(egui::Key::ArrowUp)) {
            self.focus.1 = self.focus.1.saturating_sub(1);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter))
            && let Some(item) = items.get(self.focus.1)
        {
            self.select(item.clone());
        }
        if ctx.input(|i| i.key_pressed(egui::Key::O))
            && let Some(item) = self.selected.as_ref().or_else(|| items.get(self.focus.1))
        {
            ctx.open_url(egui::OpenUrl::new_tab(item.url()));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::T)) {
            self.settings.light = !self.settings.light;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.help = !self.help;
        }
    }
    fn panel(&mut self, ctx: &egui::Context) {
        let Some(item) = self.selected.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("PR details").id(egui::Id::new("details-sheet")).title_bar(false).resizable(false).collapsible(false).fixed_pos(egui::pos2((ctx.screen_rect().right()-640.0).max(0.0),50.0)).fixed_size(egui::vec2(592.0,ctx.screen_rect().height()-98.0)).frame(egui::Frame::new().fill(ctx.style().visuals.window_fill).inner_margin(24).stroke(egui::Stroke::new(1.0_f32,ctx.style().visuals.widgets.noninteractive.bg_stroke.color))).show(ctx,|ui|{
            ui.set_min_height((ctx.screen_rect().height()-98.0).max(400.0));
            ui.horizontal(|ui|{ui.add(egui::Label::new(RichText::new(item.title()).font(egui::FontId::new(20.0,egui::FontFamily::Name("Inter Semibold".into())))).wrap());if ui.button("×").on_hover_text("Close · Escape").clicked(){open=false;}});
            ui.add_space(8.0);
            ui.label(format!("{} · {} #{}",item.label,item.repo(),item.data["number"]));
            ui.horizontal_wrapped(|ui|{
                ui.hyperlink_to("Open in browser",item.url());
                if ui.button("Copy URL").clicked(){ui.ctx().copy_text(item.url());}
                if ui.button("Copy branch").clicked(){ui.ctx().copy_text(item.text("headRefName").into());}
                if item.kind!=2 {
                    for (label,action) in [("Approve","approve"),("Toggle draft / ready","draft"),("Toggle auto-merge","auto")] {if ui.add_enabled(!self.busy,egui::Button::new(label)).clicked(){self.confirm=Some((item.clone(),action.into()));}}
                    if item.kind==1 && ui.button("Dismiss review locally").clicked(){self.send(Command::Action(item.clone(),"dismiss".into(),None));self.selected=None;}
                } else if ui.add_enabled(!self.busy,egui::Button::new("Mark done")).clicked(){self.send(Command::Action(item.clone(),"done".into(),None));self.selected=None;}
            });
            ui.separator();
            if item.kind==2 {ui.label(format!("Reason: {}",item.text("reason")));return;}
            ui.horizontal(|ui|{for (index,label) in ["Overview","Comments","Files"].iter().enumerate(){ui.selectable_value(&mut self.tab,index,*label);}});
            egui::ScrollArea::vertical().id_salt("detail-scroll").show(ui,|ui|{
                match self.tab {
                    0=>{status(ui,&item);ui.label(format!("{} → {}   +{} −{}",item.text("headRefName"),item.text("baseRefName"),item.data["additions"],item.data["deletions"]));ui.separator();ui.label(item.text("body"));},
                    1=>match &self.details {None=>{ui.spinner();},Some(Err(e))=>{ui.colored_label(Color32::LIGHT_RED,e);},Some(Ok(data))=>{
                        for category in ["comments","reviews"] {for comment in data[category].as_array().into_iter().flatten(){ui.group(|ui|{ui.strong(comment["user"]["login"].as_str().unwrap_or("unknown"));if let Some(path)=comment["path"].as_str(){ui.monospace(format!("{path}:{}",comment["line"]));}ui.label(comment["body"].as_str().unwrap_or(""));});}}
                    }},
                    _=>{match &self.details {None=>{ui.spinner();},Some(Err(e))=>{ui.colored_label(Color32::LIGHT_RED,e);},Some(Ok(data))=>{
                        for file in data["files"].as_array().into_iter().flatten(){let name=file["filename"].as_str().unwrap_or("");egui::CollapsingHeader::new(format!("{name}  +{} −{}",file["additions"],file["deletions"])).default_open(true).show(ui,|ui|{if ui.button("Comment on this file").clicked(){self.file=name.into();}let patch=file["patch"].as_str().unwrap_or("Binary or large file — open in browser to view");for line in patch.lines(){let color=if line.starts_with('+'){Color32::LIGHT_GREEN}else if line.starts_with('-'){Color32::LIGHT_RED}else{ui.visuals().text_color()};ui.label(RichText::new(line).monospace().color(color));}});}
                    }}
                    ui.separator();ui.label("Post a line review comment");ui.text_edit_singleline(&mut self.file);ui.horizontal(|ui|{ui.label("Line");ui.add(egui::DragValue::new(&mut self.line).range(1..=1_000_000));ui.checkbox(&mut self.left,"Deleted line (LEFT)");});ui.text_edit_multiline(&mut self.comment);
                    if ui.add_enabled(!self.busy && !self.comment.trim().is_empty() && !self.file.is_empty(),egui::Button::new("Post comment")).clicked(){let oid=item.data["commits"]["nodes"][0]["commit"]["oid"].clone();self.send(Command::Action(item.clone(),"comment".into(),Some(json!({"body":self.comment,"path":self.file,"line":self.line.max(1),"side":if self.left{"LEFT"}else{"RIGHT"},"commit_id":oid}))));self.comment.clear();}
                    }
                }
            });
        });
        if !open {
            self.selected = None;
        }
    }
}
fn status(ui: &mut egui::Ui, item: &Item) {
    let p = &item.data;
    ui.horizontal_wrapped(|ui| {
        if p["isDraft"] == true {
            ui.label(RichText::new("DRAFT").color(Color32::GRAY));
        }
        let ci = p["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"]
            .as_str()
            .unwrap_or("UNKNOWN");
        let color = match ci {
            "SUCCESS" => Color32::LIGHT_GREEN,
            "FAILURE" | "ERROR" => Color32::LIGHT_RED,
            _ => Color32::GRAY,
        };
        ui.label(RichText::new(format!("CI {}", ci.to_lowercase())).color(color));
        if p["mergeable"] == "CONFLICTING" {
            ui.label(RichText::new("CONFLICT").color(Color32::LIGHT_RED));
        }
        if !p["mergeQueueEntry"].is_null() {
            ui.label(RichText::new("QUEUED").color(Color32::LIGHT_BLUE));
        }
        if !p["autoMergeRequest"].is_null() {
            ui.label("Auto-merge");
        }
        if let Some(decision) = p["reviewDecision"].as_str() {
            ui.small(decision.replace('_', " "));
        }
        let mut reviews = std::collections::BTreeMap::new();
        for review in p["reviews"]["nodes"].as_array().into_iter().flatten() {
            let user = review["author"]["login"].as_str().unwrap_or("");
            let state = review["state"].as_str().unwrap_or("");
            if !user.is_empty() && state != "COMMENTED" {
                reviews.insert(user, state);
            }
        }
        for (user, state) in reviews {
            if state == "APPROVED" || state == "CHANGES_REQUESTED" {
                ui.small(format!(
                    "{user}: {}",
                    state.to_lowercase().replace('_', " ")
                ));
            }
        }
        for label in p["labels"]["nodes"].as_array().into_iter().flatten() {
            if let Some(name) = label["name"].as_str() {
                ui.small(RichText::new(name).color(Color32::LIGHT_BLUE));
            }
        }
        let unresolved = p["reviewThreads"]["nodes"].as_array().map_or(0, |rows| {
            rows.iter().filter(|r| r["isResolved"] == false).count()
        });
        if unresolved > 0 {
            ui.small(format!("{unresolved} unresolved"));
        }
    });
}
impl eframe::App for Dashboard {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "settings", &self.settings);
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Board(board) => {
                    if let Some(selected) = &self.selected {
                        self.selected = board
                            .items
                            .iter()
                            .find(|i| i.key() == selected.key())
                            .cloned();
                    }
                    self.board = board;
                    self.busy = false;
                }
                Event::Message(message) => {
                    self.message = message;
                    self.busy = false;
                }
                Event::Details(key, result) => {
                    if self.selected.as_ref().is_some_and(|i| i.key() == key) {
                        self.details = Some(result);
                    }
                    self.busy = false;
                }
            }
        }
        ui::theme(ctx, self.settings.light);
        self.keys(ctx);
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(if self.settings.light {
                        Color32::from_gray(250)
                    } else {
                        Color32::from_gray(23)
                    })
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        ctx.style().visuals.widgets.noninteractive.bg_stroke.color,
                    )),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(4)
                        .inner_margin(3)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut self.settings.instance,
                                    String::new(),
                                    RichText::new("All").strong(),
                                );
                                let instances: std::collections::BTreeMap<_, _> = self
                                    .board
                                    .items
                                    .iter()
                                    .map(|item| (item.instance.clone(), item.label.clone()))
                                    .collect();
                                for (host, label) in instances {
                                    ui.selectable_value(
                                        &mut self.settings.instance,
                                        host,
                                        RichText::new(format!("•  {label}")).strong(),
                                    );
                                }
                            });
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("⚙", |ui| {
                            ui.set_min_width(240.0);
                            ui.label(RichText::new("Dashboard settings").strong());
                            ui.separator();
                            ui.checkbox(&mut self.settings.light, "Light theme");
                            ui.label("Display scale");
                            if ui
                                .add(egui::Slider::new(&mut self.settings.zoom, 0.8..=1.8))
                                .changed()
                            {
                                ctx.set_zoom_factor(self.settings.zoom);
                            }
                            ui.label("Filter by title or repository");
                            ui.text_edit_singleline(&mut self.settings.filter);
                            ui.separator();
                            if ui.button("Keyboard shortcuts · F1").clicked() {
                                self.help = true;
                                ui.close_menu();
                            }
                            if ui.button("Restore dismissed reviews").clicked() {
                                self.send(Command::Restore);
                                ui.close_menu();
                            }
                        });
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("↻"))
                            .on_hover_text("Refresh · R")
                            .clicked()
                        {
                            self.send(Command::Refresh);
                        }
                        if self.busy {
                            ui.spinner();
                        }
                        for health in &self.board.health {
                            let color = if health.message == "Up to date" {
                                ui::GREEN
                            } else {
                                ui::AMBER
                            };
                            let response = ui
                                .horizontal(|ui| {
                                    ui::dot(ui, color);
                                    ui.label(
                                        RichText::new(if health.message == "Up to date" {
                                            "Synced"
                                        } else {
                                            "Sync status"
                                        })
                                        .size(11.0)
                                        .color(ui::muted(ui)),
                                    );
                                })
                                .response;
                            response.on_hover_ui(|ui| {
                                ui.strong(&health.label);
                                ui.label(&health.message);
                                ui.label(format!(
                                    "Last updated {} seconds ago",
                                    engine::now().saturating_sub(health.updated)
                                ));
                                if let Some(remaining) = health.remaining {
                                    ui.label(format!("{remaining} API points remaining"));
                                }
                            });
                        }
                    });
                });
            });
        if !self.message.is_empty() {
            egui::TopBottomPanel::bottom("message").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&self.message);
                    if ui.small_button("×").clicked() {
                        self.message.clear();
                    }
                });
            });
        }
        self.panel(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
            .show(ctx, |ui| {
                let board = ui.max_rect();
                let fractions = [0.0, 0.4, 0.8, 1.0];
                for (kind, title) in ["MY WORK", "REVIEW REQUESTS", "NOTIFICATIONS"]
                    .iter()
                    .enumerate()
                {
                    let left = board.left() + board.width() * fractions[kind];
                    let right = board.left() + board.width() * fractions[kind + 1];
                    if kind > 0 {
                        ui.painter().line_segment(
                            [
                                egui::pos2(left, board.top()),
                                egui::pos2(left, board.bottom()),
                            ],
                            egui::Stroke::new(
                                1.0_f32,
                                ui.visuals().widgets.noninteractive.bg_stroke.color,
                            ),
                        );
                    }
                    let rect = egui::Rect::from_min_max(
                        egui::pos2(left + 16.0, board.top() + 16.0),
                        egui::pos2(right - 16.0, board.bottom() - 12.0),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.set_clip_rect(rect);
                        let items = self.visible(kind);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(*title)
                                    .size(12.0)
                                    .strong()
                                    .color(ui::muted(ui)),
                            );
                            ui.label(
                                RichText::new(items.len().to_string())
                                    .size(12.0)
                                    .color(ui::tertiary(ui)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if right - left < 280.0 {
                                        return;
                                    }
                                    egui::ComboBox::from_id_salt(("sort", kind))
                                        .width(95.0)
                                        .selected_text(
                                            RichText::new(
                                                [
                                                    "UPDATED ↓",
                                                    "REPO",
                                                    "TITLE",
                                                    "CREATED ↑",
                                                    "CI FAILURES",
                                                ][self.settings.sort.min(4)],
                                            )
                                            .size(10.0)
                                            .color(ui::muted(ui)),
                                        )
                                        .show_ui(ui, |ui| {
                                            for (i, label) in [
                                                "Recently updated",
                                                "Repository",
                                                "Title",
                                                "Oldest first",
                                                "CI failures",
                                            ]
                                            .iter()
                                            .enumerate()
                                            {
                                                ui.selectable_value(
                                                    &mut self.settings.sort,
                                                    i,
                                                    *label,
                                                );
                                            }
                                        });
                                },
                            );
                        });
                        ui.add_space(12.0);
                        egui::ScrollArea::vertical()
                            .id_salt(kind)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if items.is_empty() {
                                    ui.add_space(48.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new(if self.busy {
                                                "Loading…"
                                            } else {
                                                "All clear"
                                            })
                                            .size(14.0)
                                            .color(ui::muted(ui)),
                                        );
                                    });
                                }
                                for (index, item) in items.iter().enumerate() {
                                    let focused = self.focus == (kind, index);
                                    let response = if kind == 2 {
                                        ui::notification(ui, item, focused)
                                    } else {
                                        ui::card(ui, item, focused)
                                    };
                                    if response.clicked() {
                                        self.focus = (kind, index);
                                        self.select(item.clone());
                                    }
                                    if focused
                                        && ctx.input(|i| {
                                            i.key_pressed(egui::Key::J)
                                                || i.key_pressed(egui::Key::K)
                                                || i.key_pressed(egui::Key::ArrowDown)
                                                || i.key_pressed(egui::Key::ArrowUp)
                                        })
                                    {
                                        response.scroll_to_me(Some(egui::Align::Center));
                                    }
                                    ui.add_space(8.0);
                                }
                            });
                    });
                }
            });
        let title = self
            .selected
            .as_ref()
            .map(|item| {
                format!(
                    "GitHub Dashboard — {} · {}",
                    item.title(),
                    ["Overview", "Comments", "Files"][self.tab.min(2)]
                )
            })
            .unwrap_or_else(|| "GitHub Dashboard".into());
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        if let Some((item, action)) = self.confirm.clone() {
            egui::Window::new("Confirm GitHub action")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!("{action}: {}", item.title()));
                    ui.horizontal(|ui| {
                        if ui.button("Confirm").clicked() {
                            self.send(Command::Action(item, action, None));
                            self.confirm = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm = None;
                        }
                    });
                });
        }
        if self.help {
            egui::Window::new("Keyboard shortcuts").open(&mut self.help).show(ctx,|ui|{ui.label("H / L or ← / →: switch columns\nJ / K or ↓ / ↑: move selection\nEnter: inspect selected item\nO: open in browser\nR: refresh\nEscape: close details\n1 / 2 / 3: overview / comments / files\nT: toggle theme\nF1: shortcuts\n\nRefreshes every 60 seconds. Cached data stays visible offline.\nWindow position and size are restored for your second monitor.");});
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
fn demo_board() -> Board {
    let mut board = Board::default();
    for (index, (title, ci, queue, conflict)) in [
        (
            "Native Rust dashboard with offline cache",
            "SUCCESS",
            false,
            false,
        ),
        ("Keep pending CI calm and readable", "PENDING", true, false),
        (
            "Resolve conflicting dependency update",
            "FAILURE",
            false,
            true,
        ),
    ]
    .iter()
    .enumerate()
    {
        for kind in 0..2 {
            board.items.push(Item{instance:"github.com".into(),label:"GitHub".into(),kind,data:json!({"id":format!("PR_{index}_{kind}"),"number":100+index,"title":title,"body":"A native desktop dashboard for the second monitor.\n\nThis isolated demo never sends requests to GitHub.","url":"https://github.com/AntonNiklasson/github-dashboard","repository":{"nameWithOwner":"anton/github-dashboard"},"author":{"login":"anton"},"updatedAt":"2026-12-03T10:00:00Z","headRefName":"feat/native","baseRefName":"main","additions":42,"deletions":7,"isDraft":index==1,"mergeable":if *conflict{"CONFLICTING"}else{"MERGEABLE"},"mergeQueueEntry":if *queue{json!({"id":"queue"})}else{Value::Null},"autoMergeRequest":Value::Null,"commits":{"nodes":[{"commit":{"oid":"abc","statusCheckRollup":{"state":ci}}}]},"reviewDecision":"APPROVED"})});
        }
    }
    board.items.push(Item{instance:"github.com".into(),label:"GitHub".into(),kind:2,data:json!({"id":"123","subject":{"title":"A new review is ready","url":"https://api.github.com/repos/anton/github-dashboard/pulls/42"},"repository":{"full_name":"anton/github-dashboard"},"reason":"review_requested"})});
    board.health.push(engine::Health {
        label: "Demo".into(),
        message: "Isolated fixtures · no network or credentials".into(),
        updated: engine::now(),
        remaining: Some(4980),
    });
    board
}
fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--check") {
        let result = engine::config().and_then(|config| {
            let mut engine = Engine::open(Engine::default_path())?;
            let board = engine.cycle(&config);
            for health in &board.health {
                println!("{}: {}", health.label, health.message);
            }
            for kind in 0..3 {
                println!(
                    "{}: {} items",
                    ["PRs", "Reviews", "Notifications"][kind],
                    board.items.iter().filter(|i| i.kind == kind).count()
                );
            }
            if board.health.iter().any(|h| h.message != "Up to date") {
                Err("One or more instances failed to sync".into())
            } else {
                Ok(())
            }
        });
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let demo = std::env::args().any(|a| a == "--demo");
    let (tx, commands) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    std::thread::spawn(move || worker(commands, events, demo));
    eframe::run_native(
        "GitHub Dashboard",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1600.0, 1000.0])
                .with_min_inner_size([900.0, 600.0]),
            ..Default::default()
        },
        Box::new(move |cc| {
            ui::fonts(&cc.egui_ctx);
            let mut settings: Settings = cc
                .storage
                .and_then(|s| eframe::get_value(s, "settings"))
                .unwrap_or_default();
            if settings.zoom == 0.0 {
                settings.zoom = 1.0;
            }
            cc.egui_ctx.set_zoom_factor(settings.zoom);
            Ok(Box::new(Dashboard {
                board: Board::default(),
                rx,
                tx,
                settings,
                selected: None,
                details: None,
                tab: 0,
                message: String::new(),
                busy: true,
                help: false,
                confirm: None,
                focus: (0, 0),
                comment: String::new(),
                file: String::new(),
                line: 1,
                left: false,
            }))
        }),
    )
}
