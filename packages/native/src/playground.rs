//! `--playground`: drive every field the PR card reads and preview the result.
use crate::{
    engine::Item,
    layout::{self, Element, Layout, Row},
    ui,
};
use eframe::egui::{self, RichText};
use serde_json::{Value, json};

pub struct Playground {
    title: String,
    repo: String,
    number: u64,
    author: String,
    branch: String,
    additions: u64,
    deletions: u64,
    comments: u64,
    review: usize,
    ci: usize,
    conflict: bool,
    queued: bool,
    auto_merge: bool,
    draft: bool,
    focused: bool,
    light: bool,
    inspect: bool,
    width: f32,
    full_width: bool,
    updated_minutes: u64,
    layout: Layout,
    saved: Layout,
    status: String,
}

const REVIEWS: [&str; 4] = ["none", "REVIEW_REQUIRED", "APPROVED", "CHANGES_REQUESTED"];
const CI: [&str; 5] = ["none", "SUCCESS", "FAILURE", "PENDING", "ERROR"];

impl Default for Playground {
    fn default() -> Self {
        Self {
            title: "AI-13890 mark and filter workflow-initiated chats".into(),
            repo: "sana-labs/sana-ai".into(),
            number: 2224,
            author: "anton-niklasson".into(),
            branch: "an/chat-initiated-by-workflow-app".into(),
            additions: 28,
            deletions: 3,
            comments: 11,
            review: 2,
            ci: 1,
            conflict: false,
            queued: false,
            auto_merge: true,
            draft: false,
            focused: true,
            light: false,
            inspect: false,
            width: 520.0,
            full_width: true,
            updated_minutes: 12,
            layout: layout::current().clone(),
            saved: layout::current().clone(),
            status: String::new(),
        }
    }
}

impl Playground {
    fn item(&self) -> Item {
        let updated = chrono::DateTime::from_timestamp(
            (crate::engine::now() - self.updated_minutes * 60) as i64,
            0,
        )
        .map(|d| d.to_rfc3339())
        .unwrap_or_default();
        let opt = |on: bool, v: Value| if on { v } else { Value::Null };
        Item {
            instance: "github.com".into(),
            label: "GitHub".into(),
            kind: 0,
            data: json!({
                "id": "playground",
                "number": self.number,
                "title": self.title,
                "url": "https://github.com",
                "repository": {"nameWithOwner": self.repo},
                "author": {"login": self.author},
                "updatedAt": updated,
                "headRefName": self.branch,
                "additions": self.additions,
                "deletions": self.deletions,
                "comments": {"totalCount": self.comments},
                "isDraft": self.draft,
                "mergeable": if self.conflict { "CONFLICTING" } else { "MERGEABLE" },
                "mergeQueueEntry": opt(self.queued, json!({"id": "q"})),
                "autoMergeRequest": opt(self.auto_merge, json!({})),
                "reviewDecision": opt(self.review > 0, json!(REVIEWS[self.review])),
                "commits": {"nodes": [{"commit": {"statusCheckRollup":
                    opt(self.ci > 0, json!({"state": CI[self.ci]}))}}]},
            }),
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let num = |ui: &mut egui::Ui, label: &str, v: &mut u64| {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(v));
                ui.label(label);
            });
        };
        ui.strong("View");
        ui.checkbox(&mut self.light, "Light theme");
        ui.checkbox(&mut self.focused, "Focused");
        if cfg!(debug_assertions) {
            ui.checkbox(&mut self.inspect, "Inspect widgets on hover");
        }
        ui.checkbox(&mut self.full_width, "Full width");
        ui.add_enabled(
            !self.full_width,
            egui::Slider::new(&mut self.width, 340.0..=1000.0).text("Width"),
        );
        ui.separator();
        ui.strong("Flags");
        ui.checkbox(&mut self.draft, "Draft");
        ui.checkbox(&mut self.conflict, "Conflict");
        ui.checkbox(&mut self.queued, "In merge queue");
        ui.checkbox(&mut self.auto_merge, "Auto-merge");
        combo(ui, "Review", &mut self.review, &REVIEWS);
        combo(ui, "CI", &mut self.ci, &CI);
        ui.separator();
        ui.strong("Content");
        for (label, value) in [
            ("Title", &mut self.title),
            ("Repo", &mut self.repo),
            ("Author", &mut self.author),
            ("Branch", &mut self.branch),
        ] {
            ui.label(label);
            ui.text_edit_singleline(value);
        }
        num(ui, "Number", &mut self.number);
        num(ui, "Additions", &mut self.additions);
        num(ui, "Deletions", &mut self.deletions);
        num(ui, "Comments", &mut self.comments);
        num(ui, "Updated (min ago)", &mut self.updated_minutes);
        ui.separator();
        if ui.button("Reset fields").clicked() {
            let (layout, saved) = (self.layout.clone(), self.saved.clone());
            *self = Self::default();
            (self.layout, self.saved) = (layout, saved);
        }
    }
}

fn combo(ui: &mut egui::Ui, label: &str, value: &mut usize, options: &[&str]) {
    egui::ComboBox::from_label(label)
        .selected_text(options[*value])
        .show_ui(ui, |ui| {
            for (i, option) in options.iter().enumerate() {
                ui.selectable_value(value, i, *option);
            }
        });
}

impl eframe::App for Playground {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.cumulative_pass_nr() == 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        ui::theme(ctx, self.light);
        #[cfg(debug_assertions)]
        ctx.style_mut(|s| s.debug.debug_on_hover = self.inspect);
        egui::SidePanel::left("controls")
            .exact_width(280.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(RichText::new("PR card playground").strong());
            ui.add_space(12.0);
            let item = self.item();
            let width = if self.full_width {
                ui.available_width()
            } else {
                self.width
            };
            ui.allocate_ui(egui::vec2(width, ui.available_height()), |ui| {
                ui::card_with(ui, &item, self.focused, &self.layout);
            });
            ui.add_space(20.0);
            ui.separator();
            self.editor(ui);
        });
    }
}

/// Where a chip sits. `slot` is `row * 2 + side` (0 left, 1 right) or `HIDDEN`.
#[derive(Clone, Copy)]
struct Loc {
    slot: usize,
    index: usize,
    element: Element,
}
const HIDDEN: usize = usize::MAX;

/// Drag payload for reordering a whole row.
struct RowDrag(usize);

/// Drop target collected while drawing: slot and insert index.
#[derive(Default)]
struct Drag {
    target: Option<(usize, usize)>,
    dropped: Option<Loc>,
}

impl Playground {
    fn editor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Layout");
            ui.label(
                RichText::new("drag chips · each row has a left and right side")
                    .color(ui::muted(ui)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dirty = self.layout != self.saved;
                if ui.add_enabled(dirty, egui::Button::new("Save")).clicked() {
                    self.save();
                }
                if ui.add_enabled(dirty, egui::Button::new("Revert")).clicked() {
                    self.layout = self.saved.clone();
                }
                if ui.button("+ Row").clicked() {
                    self.layout.rows.push(Row::default());
                }
                if dirty {
                    ui.label(RichText::new("unsaved").color(ui::AMBER));
                } else if !self.status.is_empty() {
                    ui.label(RichText::new(&self.status).color(ui::muted(ui)));
                }
            });
        });
        ui.add_space(6.0);
        let mut drag = Drag::default();
        let mut delete: Option<usize> = None;
        let mut moved: Option<(usize, usize)> = None;
        let rows = self.layout.rows.clone();
        let hidden = self.layout.hidden();
        self.grow_toggles(ui);
        ui.add_space(6.0);
        // Zone frames add 6px margin + 1px stroke on each side.
        let spacing = ui.spacing().item_spacing.x;
        let full = ui.available_width() - 56.0 - 28.0 - spacing * 4.0 - 14.0;
        let half = full / 2.0 - 14.0;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (row, line) in rows.iter().enumerate() {
                    let response = ui
                        .horizontal(|ui| {
                            ui.dnd_drag_source(egui::Id::new(("row", row)), RowDrag(row), |ui| {
                                row_label(ui, &format!("≡ row {}", row + 1));
                            })
                            .response
                            .on_hover_text("Drag to reorder row");
                            zone(
                                ui,
                                row * 2,
                                &line.left,
                                half,
                                false,
                                &self.layout.grow,
                                &mut drag,
                            );
                            zone(
                                ui,
                                row * 2 + 1,
                                &line.right,
                                half,
                                true,
                                &self.layout.grow,
                                &mut drag,
                            );
                            if ui.small_button("×").on_hover_text("Remove row").clicked() {
                                delete = Some(row);
                            }
                        })
                        .response;
                    if let Some(pointer) = ui.ctx().pointer_interact_pos()
                        && response.rect.contains(pointer)
                        && response.dnd_hover_payload::<RowDrag>().is_some()
                    {
                        let below = pointer.y > response.rect.center().y;
                        let y = if below {
                            response.rect.bottom() + 2.0
                        } else {
                            response.rect.top() - 2.0
                        };
                        ui.painter().hline(
                            response.rect.x_range(),
                            y,
                            egui::Stroke::new(2.0_f32, ui::BLUE),
                        );
                        if let Some(from) = response.dnd_release_payload::<RowDrag>() {
                            moved = Some((from.0, if below { row + 1 } else { row }));
                        }
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    row_label(ui, "hidden");
                    zone(
                        ui,
                        HIDDEN,
                        &hidden,
                        half * 2.0 + 14.0 + spacing,
                        false,
                        &[],
                        &mut drag,
                    );
                });
            });
        if let (Some(from), Some((slot, index))) = (drag.dropped, drag.target) {
            self.apply(from, slot, index);
        }
        if let Some((from, to)) = moved {
            let line = self.layout.rows.remove(from);
            let to = if from < to { to - 1 } else { to };
            self.layout
                .rows
                .insert(to.min(self.layout.rows.len()), line);
        }
        if let Some(row) = delete {
            self.layout.rows.remove(row);
        }
    }

    /// Toggle which placed elements grow to fill free row space.
    fn grow_toggles(&mut self, ui: &mut egui::Ui) {
        let placed: Vec<Element> = Element::ALL
            .into_iter()
            .filter(|e| !self.layout.hidden().contains(e))
            .collect();
        ui.horizontal_wrapped(|ui| {
            row_label(ui, "grow");
            for e in placed {
                let on = self.layout.grow.contains(&e);
                if ui.selectable_label(on, e.name()).clicked() {
                    if on {
                        self.layout.grow.retain(|g| *g != e);
                    } else {
                        self.layout.grow.push(e);
                    }
                }
            }
        });
    }

    fn slot(&mut self, slot: usize) -> &mut Vec<Element> {
        self.layout.rows[slot / 2].side_mut(slot % 2 == 1)
    }

    fn apply(&mut self, from: Loc, slot: usize, mut index: usize) {
        if from.slot != HIDDEN {
            self.slot(from.slot).remove(from.index);
            if from.slot == slot && from.index < index {
                index -= 1;
            }
        }
        if slot != HIDDEN {
            let target = self.slot(slot);
            target.insert(index.min(target.len()), from.element);
        }
    }

    fn save(&mut self) {
        let path = Layout::source_path();
        match std::fs::write(&path, self.layout.to_json()) {
            Ok(()) => {
                self.saved = self.layout.clone();
                self.status = "saved · rebuild the app to apply".into();
            }
            Err(error) => self.status = format!("save failed: {error}"),
        }
    }
}

fn chip(ui: &mut egui::Ui, element: Element, grow: bool) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(egui::Stroke::new(
            1.0_f32,
            ui.visuals().widgets.inactive.bg_stroke.color,
        ))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            let name = if grow {
                format!("{} ⟷", element.name())
            } else {
                element.name().into()
            };
            ui.label(RichText::new(name).size(12.0));
        });
}

fn row_label(ui: &mut egui::Ui, label: &str) {
    ui.add_sized(
        [56.0, 20.0],
        egui::Label::new(RichText::new(label).size(11.0).color(ui::muted(ui))),
    );
}

/// One drop zone of chips. Right zones align their chips to the right edge.
fn zone(
    ui: &mut egui::Ui,
    slot: usize,
    elements: &[Element],
    width: f32,
    right: bool,
    grow: &[Element],
    drag: &mut Drag,
) {
    let frame = egui::Frame::new()
        .inner_margin(6)
        .corner_radius(4)
        .stroke(egui::Stroke::new(
            1.0_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ));
    let (_, payload) = ui.dnd_drop_zone::<Loc, ()>(frame, |ui| {
        ui.set_width(width);
        ui.set_min_height(24.0);
        let layout = if right {
            egui::Layout::right_to_left(egui::Align::Center)
        } else {
            egui::Layout::left_to_right(egui::Align::Center)
        };
        ui.with_layout(layout.with_main_wrap(true), |ui| {
            // Right zones draw reversed so chips read in file order.
            let order: Vec<usize> = if right {
                (0..elements.len()).rev().collect()
            } else {
                (0..elements.len()).collect()
            };
            for index in order {
                let element = elements[index];
                let id = egui::Id::new(("chip", slot, index));
                let loc = Loc {
                    slot,
                    index,
                    element,
                };
                let response = ui
                    .dnd_drag_source(id, loc, |ui| chip(ui, element, grow.contains(&element)))
                    .response;
                if slot != HIDDEN
                    && let Some(pointer) = ui.ctx().pointer_interact_pos()
                    && response.rect.contains(pointer)
                    && response.dnd_hover_payload::<Loc>().is_some()
                {
                    let before = pointer.x < response.rect.center().x;
                    let x = if before {
                        response.rect.left() - 3.0
                    } else {
                        response.rect.right() + 3.0
                    };
                    ui.painter().vline(
                        x,
                        response.rect.y_range(),
                        egui::Stroke::new(2.0_f32, ui::BLUE),
                    );
                    drag.target = Some((slot, if before { index } else { index + 1 }));
                }
            }
        });
    });
    if let Some(payload) = payload {
        drag.dropped = Some(*payload);
        if drag.target.is_none_or(|(s, _)| s != slot) {
            drag.target = Some((slot, if slot == HIDDEN { 0 } else { elements.len() }));
        }
    }
}
