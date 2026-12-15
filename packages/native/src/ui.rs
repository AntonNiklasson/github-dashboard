use crate::engine::{self, Item};
use crate::layout::{self, Element};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
pub const GREEN: Color32 = Color32::from_rgb(16, 185, 129);
pub const RED: Color32 = Color32::from_rgb(248, 113, 113);
pub const AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub fn muted(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_gray(150)
    } else {
        Color32::from_gray(100)
    }
}
pub fn tertiary(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_gray(100)
    } else {
        Color32::from_gray(140)
    }
}
pub fn theme(ctx: &egui::Context, light: bool) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = if light {
        Color32::WHITE
    } else {
        Color32::from_gray(10)
    };
    visuals.window_fill = if light {
        Color32::WHITE
    } else {
        Color32::from_gray(23)
    };
    visuals.override_text_color = Some(if light {
        Color32::from_gray(23)
    } else {
        Color32::from_gray(245)
    });
    visuals.faint_bg_color = if light {
        Color32::from_gray(245)
    } else {
        Color32::from_gray(32)
    };
    visuals.extreme_bg_color = visuals.panel_fill;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(
        1.0_f32,
        if light {
            Color32::from_gray(230)
        } else {
            Color32::from_gray(40)
        },
    );
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(
        1.0_f32,
        if light {
            Color32::from_gray(110)
        } else {
            Color32::from_gray(160)
        },
    );
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_fill = visuals.faint_bg_color;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.weak_bg_fill = if light {
        Color32::from_gray(235)
    } else {
        Color32::from_gray(42)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.selection.bg_fill = if light {
        Color32::from_gray(225)
    } else {
        Color32::from_gray(50)
    };
    visuals.selection.stroke = Stroke::new(
        1.0_f32,
        if light {
            Color32::BLACK
        } else {
            Color32::WHITE
        },
    );
    visuals.window_corner_radius = egui::CornerRadius::same(6);
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 5.0);
    style.spacing.interact_size.y = 20.0;
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(18.0, egui::FontFamily::Name("Inter Semibold".into())),
    );
    ctx.set_style(style);
}
pub fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".into(),
        egui::FontData::from_static(include_bytes!("../assets/InterVariable.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "Inter".into());
    fonts.font_data.insert(
        "Inter Semibold".into(),
        egui::FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf")).into(),
    );
    fonts.families.insert(
        egui::FontFamily::Name("Inter Semibold".into()),
        vec!["Inter Semibold".into()],
    );
    fonts
        .families
        .insert(egui::FontFamily::Monospace, vec!["Inter".into()]);
    ctx.set_fonts(fonts);
}
pub fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}
pub fn tone(ui: &egui::Ui, color: Color32) -> Color32 {
    if ui.visuals().dark_mode {
        color
    } else if color == GREEN {
        Color32::from_rgb(5, 128, 85)
    } else if color == RED {
        Color32::from_rgb(185, 28, 28)
    } else if color == AMBER {
        Color32::from_rgb(161, 82, 7)
    } else {
        color
    }
}
pub fn pill(ui: &mut egui::Ui, label: &str, color: Color32) {
    let color = tone(ui, color);
    egui::Frame::new()
        .fill(color.gamma_multiply(if ui.visuals().dark_mode { 0.12 } else { 0.08 }))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(5, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.0).color(color));
        });
}
fn age(value: &str) -> String {
    let seconds = chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|d| engine::now().saturating_sub(d.timestamp().max(0) as u64));
    match seconds {
        None => "—".into(),
        Some(s) if s < 60 => "now".into(),
        Some(s) if s < 3600 => format!("{}m ago", s / 60),
        Some(s) if s < 86400 => format!("{}h ago", s / 3600),
        Some(s) => format!("{}d ago", s / 86400),
    }
}
/// Paint the PR state glyph centered in `rect`.
fn pr_icon(ui: &egui::Ui, item: &Item, rect: egui::Rect) {
    let color = if !item.data["mergeQueueEntry"].is_null() {
        AMBER
    } else if item.data["isDraft"] == true {
        tertiary(ui)
    } else {
        GREEN
    };
    let p = ui.painter();
    let origin = rect.center() - Vec2::new(5.0, 7.0);
    let stroke = Stroke::new(1.4_f32, color);
    p.line_segment(
        [origin + Vec2::new(0.0, 3.0), origin + Vec2::new(0.0, 14.0)],
        stroke,
    );
    p.line_segment(
        [origin + Vec2::new(8.0, 14.0), origin + Vec2::new(8.0, 5.0)],
        stroke,
    );
    p.line_segment(
        [origin + Vec2::new(8.0, 5.0), origin + Vec2::new(4.0, 1.0)],
        stroke,
    );
    p.circle_stroke(origin, 2.0, stroke);
    p.circle_stroke(origin + Vec2::new(8.0, 16.0), 2.0, stroke);
}
fn is_pill(e: Element) -> bool {
    matches!(
        e,
        Element::Review
            | Element::Ci
            | Element::Conflict
            | Element::Queued
            | Element::AutoMerge
            | Element::Draft
    )
}
/// Lay out one row like a flexbox: left items, free space, right items.
/// `grow` elements share the free space; without any, it becomes the gap
/// between the sides. Natural widths come from the previous frame.
fn flex_row(ui: &mut egui::Ui, item: &Item, row: &layout::Row, index: usize, grow: &[Element]) {
    // Skip elements with nothing to show, so they take no gap.
    let left: Vec<Element> = row
        .left
        .iter()
        .copied()
        .filter(|e| visible(item, *e))
        .collect();
    let right = row.right.iter().copied().filter(|e| visible(item, *e));
    let left_len = left.len();
    let elements: Vec<Element> = left.into_iter().chain(right).collect();
    let id = |e: Element| egui::Id::new(("flex", item.key(), index, e));
    let gap = ui.spacing().item_spacing.x;
    let ctx = ui.ctx().clone();
    let width = |e: Element| ctx.data(|d| d.get_temp::<f32>(id(e))).unwrap_or(0.0);
    let fixed: f32 = elements
        .iter()
        .filter(|e| !grow.contains(e))
        .map(|e| width(*e) + gap)
        .sum();
    let growers = elements.iter().filter(|e| grow.contains(e)).count();
    // Until every fixed element was measured once, skip the free space so the
    // first frame never overflows the card.
    let measured_all = elements
        .iter()
        .filter(|e| !grow.contains(e))
        .all(|e| ctx.data(|d| d.get_temp::<f32>(id(*e))).is_some());
    let free = if measured_all {
        (ui.available_width() - fixed).max(0.0)
    } else {
        0.0
    };
    // Grow elements also take a gap each.
    let free = (free - growers as f32 * gap).max(0.0);
    let share = if growers > 0 {
        free / growers as f32
    } else {
        0.0
    };
    let available = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_max_width(available);
        for (position, e) in elements.iter().enumerate() {
            if position == left_len && growers == 0 {
                ui.add_space((free - gap).max(0.0));
            }
            let rect = if grow.contains(e) {
                let size = egui::vec2(share.max(20.0), 0.0);
                ui.allocate_ui_with_layout(
                    size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(size.x);
                        element(ui, item, *e);
                    },
                )
                .response
                .rect
            } else {
                ui.scope(|ui| element(ui, item, *e)).response.rect
            };
            let measured = if grow.contains(e) { 0.0 } else { rect.width() };
            let known = ctx.data(|d| d.get_temp::<f32>(id(*e))).is_some();
            if !known || (measured - width(*e)).abs() > 0.5 {
                ctx.data_mut(|d| d.insert_temp(id(*e), measured));
                ctx.request_repaint();
            }
        }
    });
}
/// GitHub-style check mark for passing checks.
fn check_mark(ui: &mut egui::Ui, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    let c = rect.center();
    let stroke = Stroke::new(2.0_f32, color);
    let points = vec![
        c + Vec2::new(-5.0, 0.5),
        c + Vec2::new(-1.5, 4.0),
        c + Vec2::new(5.0, -3.5),
    ];
    ui.painter().add(egui::Shape::line(points, stroke));
    response
}
/// Small rotating arc: checks are still running.
fn working(ui: &mut egui::Ui, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let start = t * std::f32::consts::TAU * 0.8;
    let points: Vec<egui::Pos2> = (0..=24)
        .map(|i| {
            let a = start + i as f32 / 24.0 * std::f32::consts::TAU * 0.7;
            rect.center() + 5.0 * Vec2::angled(a)
        })
        .collect();
    let painter = ui.painter();
    painter.circle_stroke(
        rect.center(),
        5.0,
        Stroke::new(1.5_f32, color.gamma_multiply(0.2)),
    );
    painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, color)));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(30));
    response
}
/// Whether an element renders anything for this item.
pub fn visible(item: &Item, e: Element) -> bool {
    let ci = || {
        item.data["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };
    match e {
        Element::Review => matches!(
            item.text("reviewDecision"),
            "APPROVED" | "CHANGES_REQUESTED"
        ),
        Element::Ci => matches!(
            ci().as_str(),
            "SUCCESS" | "FAILURE" | "ERROR" | "PENDING" | "EXPECTED"
        ),
        Element::Conflict => item.text("mergeable") == "CONFLICTING",
        Element::Queued => !item.data["mergeQueueEntry"].is_null(),
        Element::AutoMerge => !item.data["autoMergeRequest"].is_null(),
        Element::Draft => item.data["isDraft"] == true,
        _ => true,
    }
}
/// Render one card element; conditional elements may render nothing.
pub fn element(ui: &mut egui::Ui, item: &Item, e: Element) {
    let small = |text: String, color: Color32| RichText::new(text).size(12.0).color(color);
    match e {
        Element::Repo => {
            ui.horizontal(|ui| {
                dot(ui, GREEN);
                ui.add(egui::Label::new(small(item.repo().into(), muted(ui))).truncate());
            });
        }
        Element::Number => {
            ui.label(small(format!("#{}", item.data["number"]), tertiary(ui)));
        }
        Element::Author => {
            let login = item.data["author"]["login"].as_str().unwrap_or("unknown");
            ui.add(egui::Label::new(small(format!("@{login}"), tertiary(ui))).truncate());
        }
        Element::Title => {
            let font = egui::FontId::new(14.0, egui::FontFamily::Name("Inter Semibold".into()));
            ui.add(egui::Label::new(RichText::new(item.title()).font(font)).wrap());
        }
        Element::Branch => {
            let text = RichText::new(item.text("headRefName"))
                .monospace()
                .size(12.0);
            ui.add(egui::Label::new(text.color(muted(ui))).truncate());
        }
        Element::Diff => {
            ui.horizontal(|ui| {
                ui.label(small(
                    format!("+{}", item.data["additions"]),
                    tone(ui, GREEN),
                ));
                ui.label(small("/".into(), tertiary(ui)));
                ui.label(small(format!("−{}", item.data["deletions"]), tone(ui, RED)));
            });
        }
        Element::Comments => {
            let comments = item.data["comments"]["totalCount"].as_u64().unwrap_or(0);
            ui.label(small(format!("▢  {comments}"), muted(ui)));
        }
        Element::Review => match item.text("reviewDecision") {
            "APPROVED" => pill(ui, "✓ Approved", GREEN),
            "CHANGES_REQUESTED" => pill(ui, "Changes requested", RED),
            _ => {}
        },
        Element::Ci => {
            let rollup = &item.data["commits"]["nodes"][0]["commit"]["statusCheckRollup"];
            match rollup["state"].as_str().unwrap_or("") {
                "SUCCESS" => {
                    check_mark(ui, tone(ui, GREEN)).on_hover_text("Checks passing");
                }
                "FAILURE" | "ERROR" => pill(ui, "× checks failing", RED),
                "PENDING" | "EXPECTED" => {
                    working(ui, tone(ui, AMBER)).on_hover_text("Checks running");
                }
                _ => {}
            }
        }
        Element::Conflict => {
            if item.text("mergeable") == "CONFLICTING" {
                pill(ui, "△ conflict", RED);
            }
        }
        Element::Queued => {
            if !item.data["mergeQueueEntry"].is_null() {
                pill(ui, "queued", AMBER);
            }
        }
        Element::AutoMerge => {
            if !item.data["autoMergeRequest"].is_null() {
                pill(ui, "auto-merge", GREEN);
            }
        }
        Element::Draft => {
            if item.data["isDraft"] == true {
                pill(ui, "draft", muted(ui));
            }
        }
        Element::Updated => {
            let text = RichText::new(format!("updated {}", age(item.text("updatedAt"))));
            ui.label(text.size(10.0).color(tertiary(ui)))
                .on_hover_text(item.text("updatedAt"));
        }
    }
}
pub fn card(ui: &mut egui::Ui, item: &Item, focused: bool) -> egui::Response {
    card_with(ui, item, focused, layout::current())
}
pub fn card_with(
    ui: &mut egui::Ui,
    item: &Item,
    focused: bool,
    layout: &layout::Layout,
) -> egui::Response {
    // Every card has the same 1px border, so focus never changes layout;
    // the focus ring is painted on top afterwards.
    let border = Stroke::new(
        1.0_f32,
        if ui.visuals().dark_mode {
            Color32::from_gray(36)
        } else {
            Color32::from_gray(230)
        },
    );
    let fill = if ui.visuals().dark_mode {
        Color32::from_gray(23)
    } else {
        Color32::WHITE
    };
    let available = ui.available_width() - 3.0;
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(border)
        .corner_radius(5)
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width((available - 34.0).max(0.0));
            ui.horizontal_top(|ui| {
                // Icon column: reserved now, painted once the content height is known,
                // so the glyph is vertically centered in the whole card.
                let (column, _) =
                    ui.allocate_exact_size(Vec2::new(18.0, 0.0), egui::Sense::hover());
                ui.add_space(8.0);
                let content = ui.vertical(|ui| {
                    let inner = ui.available_width().max(80.0);
                    ui.set_width(inner);
                    ui.set_max_width(inner);
                    for (index, row) in layout.rows.iter().enumerate() {
                        let mut all = row.left.iter().chain(&row.right);
                        // A row whose elements all render nothing takes no space.
                        if !all.clone().any(|e| visible(item, *e)) {
                            continue;
                        }
                        if all.any(|e| is_pill(*e)) && index > 0 {
                            ui.add_space(3.0);
                        }
                        if row.right.is_empty()
                            && let [single] = row.left.as_slice()
                        {
                            element(ui, item, *single);
                            continue;
                        }
                        flex_row(ui, item, row, index, &layout.grow);
                    }
                });
                let rect =
                    egui::Rect::from_x_y_ranges(column.x_range(), content.response.rect.y_range());
                pr_icon(ui, item, rect);
            });
        });
    let response = ui.interact(
        frame.response.rect,
        ui.id().with(item.key()),
        egui::Sense::click(),
    );
    if focused {
        ui.painter().rect_stroke(
            response.rect,
            5,
            Stroke::new(2.5_f32, BLUE),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        ui.painter().rect_stroke(
            response.rect,
            5,
            Stroke::new(1.0_f32, Color32::from_gray(75)),
            egui::StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_fit_their_column_and_never_fill_the_monitor_height() {
        let context = egui::Context::default();
        fonts(&context);
        let item = crate::demo_board().items.remove(0);
        for light in [false, true] {
            theme(&context, light);
            for width in [300.0, 580.0] {
                let mut bounds = egui::Rect::NOTHING;
                // Several passes: flex rows use widths measured in earlier frames.
                for _ in 0..3 {
                    let _ = context.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                Vec2::new(1600.0, 1000.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let rect = egui::Rect::from_min_size(
                                    ui.max_rect().min,
                                    Vec2::new(width, 900.0),
                                );
                                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                                    let card = card(ui, &item, false).rect;
                                    // Content (not just the frame) must stay inside the column.
                                    bounds = card.union(ui.min_rect());
                                });
                            });
                        },
                    );
                }
                assert!(
                    bounds.height() > 60.0 && bounds.height() < 260.0,
                    "Unexpected card height: {bounds:?}"
                );
                assert!(
                    bounds.width() <= width,
                    "Card escaped its column: {bounds:?}"
                );
            }
        }
    }
}
