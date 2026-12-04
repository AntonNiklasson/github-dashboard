use crate::engine::{self, Item};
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
fn pr_icon(ui: &mut egui::Ui, item: &Item) {
    let color = if !item.data["mergeQueueEntry"].is_null() {
        AMBER
    } else if item.data["isDraft"] == true {
        tertiary(ui)
    } else {
        GREEN
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 24.0), egui::Sense::hover());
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
pub fn card(ui: &mut egui::Ui, item: &Item, focused: bool) -> egui::Response {
    let border = if focused {
        Stroke::new(2.5_f32, BLUE)
    } else {
        Stroke::new(
            1.0_f32,
            if ui.visuals().dark_mode {
                Color32::from_gray(36)
            } else {
                Color32::from_gray(230)
            },
        )
    };
    let fill = if ui.visuals().dark_mode {
        Color32::from_gray(23)
    } else {
        Color32::WHITE
    };
    let available = ui.available_width() - 3.0;
    let frame=egui::Frame::new().fill(fill).stroke(border).corner_radius(5).inner_margin(egui::Margin::symmetric(16,14)).show(ui,|ui|{
        ui.set_width((available-34.0).max(0.0));
        ui.horizontal_top(|ui|{
            pr_icon(ui, item);
            ui.add_space(8.0);
            ui.vertical(|ui|{
                ui.set_width((available-76.0).max(80.0));
                ui.set_max_width((available-76.0).max(80.0));
                ui.horizontal(|ui|{
                    dot(ui,GREEN);
                    ui.add(egui::Label::new(RichText::new(item.repo()).size(12.0).color(muted(ui))).truncate());
                    ui.label(RichText::new(format!("#{}",item.data["number"])).size(12.0).color(tertiary(ui)));
                    ui.add(egui::Label::new(RichText::new(format!("@{}",item.data["author"]["login"].as_str().unwrap_or("unknown"))).size(12.0).color(tertiary(ui))).truncate());
                });
                ui.add(egui::Label::new(RichText::new(item.title()).font(egui::FontId::new(14.0,egui::FontFamily::Name("Inter Semibold".into())))).wrap());
                ui.add(egui::Label::new(RichText::new(item.text("headRefName").to_string()).monospace().size(12.0).color(muted(ui))).truncate());
                ui.horizontal(|ui|{
                    ui.label(RichText::new(format!("+{}",item.data["additions"])).size(12.0).color(tone(ui,GREEN)));
                    ui.label(RichText::new("/").size(12.0).color(tertiary(ui)));
                    ui.label(RichText::new(format!("−{}",item.data["deletions"])).size(12.0).color(tone(ui,RED)));
                    ui.add_space(8.0);
                    let comments=item.data["comments"]["totalCount"].as_u64().unwrap_or(0);
                    ui.label(RichText::new(format!("▢  {comments}")).size(12.0).color(muted(ui)));
                    let decision=item.text("reviewDecision");
                    if decision=="APPROVED"{pill(ui,"✓ Approved",GREEN);}else if decision=="CHANGES_REQUESTED"{pill(ui,"Changes requested",RED);}
                });
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui|{
                    let ci=item.data["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"].as_str().unwrap_or("");
                    match ci {"SUCCESS"=>pill(ui,"✓ passing",GREEN),"FAILURE"|"ERROR"=>pill(ui,"× failing",RED),"PENDING"|"EXPECTED"=>pill(ui,"• running checks",AMBER),_=>{}}
                    if item.text("mergeable")=="CONFLICTING"{pill(ui,"△ conflict",RED);}
                    if !item.data["mergeQueueEntry"].is_null(){pill(ui,"queued",AMBER);}
                    if !item.data["autoMergeRequest"].is_null(){pill(ui,"auto-merge",GREEN);}
                    if item.data["isDraft"]==true{pill(ui,"draft",muted(ui));}
                });
                ui.horizontal(|ui|{ui.label(RichText::new(format!("updated {}",age(item.text("updatedAt")))).size(10.0).color(tertiary(ui))).on_hover_text(item.text("updatedAt"));});
            });
        });
    });
    let response = ui.interact(
        frame.response.rect,
        ui.id().with(item.key()),
        egui::Sense::click(),
    );
    if response.hovered() && !focused {
        ui.painter().rect_stroke(
            response.rect,
            5,
            Stroke::new(1.0_f32, Color32::from_gray(75)),
            egui::StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
pub fn notification(ui: &mut egui::Ui, item: &Item, focused: bool) -> egui::Response {
    let width = ui.available_width();
    let frame = egui::Frame::new()
        .fill(if focused {
            ui.visuals().faint_bg_color
        } else {
            Color32::TRANSPARENT
        })
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(8, 10))
        .show(ui, |ui| {
            ui.set_width((width - 16.0).max(0.0));
            ui.horizontal(|ui| {
                dot(ui, GREEN);
                ui.add(
                    egui::Label::new(RichText::new(item.repo()).size(12.0).color(muted(ui)))
                        .truncate(),
                );
            });
            ui.label(RichText::new(item.title()).size(14.0));
            ui.label(
                RichText::new(format!(
                    "{}  {}",
                    item.text("reason").replace('_', " "),
                    age(item.text("updated_at"))
                ))
                .size(11.0)
                .color(muted(ui)),
            );
        });
    ui.interact(
        frame.response.rect,
        ui.id().with(item.key()),
        egui::Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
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
                                bounds = card(ui, &item, false).rect;
                            });
                        });
                    },
                );
                assert!(
                    bounds.height() > 100.0 && bounds.height() < 260.0,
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
