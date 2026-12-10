use crate::{widgets, Page, WaveApp};
use egui::{Align, Color32, Layout, RichText};

/// kind: 0 = minimize, 1 = maximize/restore, 2 = close
fn window_button(ui: &mut egui::Ui, kind: u8, maximized: bool, accent: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(46.0, 32.0), egui::Sense::click());
    if resp.hovered() {
        let fill = if kind == 2 { accent } else { Color32::from_white_alpha(20) };
        ui.painter().rect_filled(rect, egui::Rounding::same(8.0), fill);
    }
    let col = Color32::WHITE;
    let c = rect.center();
    let sw = egui::Stroke::new(1.8, col);
    match kind {
        0 => {
            ui.painter().line_segment([
                egui::pos2(c.x - 6.0, c.y),
                egui::pos2(c.x + 6.0, c.y),
            ], sw);
        }
        1 => {
            if maximized {
                let r1 = egui::Rect::from_min_max(egui::pos2(c.x - 7.0, c.y - 4.0), egui::pos2(c.x + 5.0, c.y + 8.0));
                let r2 = egui::Rect::from_min_max(egui::pos2(c.x - 4.0, c.y - 7.0), egui::pos2(c.x + 8.0, c.y + 5.0));
                ui.painter().rect_stroke(r1, 1.5, sw);
                ui.painter().rect_stroke(r2, 1.5, sw);
            } else {
                let r = egui::Rect::from_center_size(c, egui::vec2(13.0, 13.0));
                ui.painter().rect_stroke(r, 1.5, sw);
            }
        }
        _ => {
            ui.painter().line_segment([egui::pos2(c.x - 6.0, c.y - 6.0), egui::pos2(c.x + 6.0, c.y + 6.0)], sw);
            ui.painter().line_segment([egui::pos2(c.x + 6.0, c.y - 6.0), egui::pos2(c.x - 6.0, c.y + 6.0)], sw);
        }
    }
    resp.clicked()
}

pub fn render(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let panel2 = widgets::accent(app.theme.panel2);
    let sub = widgets::accent(app.theme.subtext);
    let bg = widgets::accent(app.theme.bg);

    let ambient = app.ambient_colors();
    egui::Frame::default()
        .fill(if ambient.is_some() { Color32::TRANSPARENT } else { bg })
        .inner_margin(egui::Margin::symmetric(14.0, 8.0))
        .show(ui, |ui| {
            if ambient.is_some() {
                crate::paint_ambient_bg(ui, app);
            }
            // frameless-window drag surface (empty areas of the title bar)
            let drag_rect = ui.max_rect();
            let drag_resp = ui.interact(drag_rect, egui::Id::new("titlebar_drag"), egui::Sense::click_and_drag());
            if drag_resp.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                let m = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!m));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if widgets::icon_click(ui, 38.0, "Toggle sidebar", |p, r| {
                    widgets::draw_menu(p, r, Color32::WHITE);
                }) {
                    app.sidebar_collapsed = !app.sidebar_collapsed;
                }
                // logo: red play disc + wordmark
                let (lrect, lresp) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::click());
                ui.painter().circle_filled(lrect.center(), 17.0, accent);
                let play_rect = egui::Rect::from_center_size(lrect.center(), egui::vec2(20.0, 20.0));
                widgets::draw_play_pause(ui.painter(), play_rect, false, Color32::WHITE);
                if lresp.clicked() { app.page = Page::Home; }
                lresp.clone().on_hover_text("Wave Music — Home");
                ui.label(RichText::new("Wave Music").color(Color32::WHITE).size(19.0).strong());

                ui.add_space(14.0);
                let back_col = if app.can_back() { Color32::WHITE } else { sub.gamma_multiply(0.5) };
                if widgets::icon_click(ui, 34.0, "Back", |p, r| {
                    widgets::draw_chevron(p, r, back_col, true, false);
                }) {
                    app.go_back();
                }
                let fwd_col = if app.can_forward() { Color32::WHITE } else { sub.gamma_multiply(0.5) };
                if widgets::icon_click(ui, 34.0, "Forward", |p, r| {
                    widgets::draw_chevron(p, r, fwd_col, false, false);
                }) {
                    app.go_forward();
                }
                if widgets::icon_click(ui, 34.0, "Refresh", |p, r| {
                    widgets::draw_refresh(p, r, Color32::WHITE);
                }) {
                    app.refresh_current();
                }

                // centered search pill: fixed-width rect, painted background,
                // content vertically centered inside it
                let remaining = ui.available_width();
                let avatar_reserve = 52.0;
                let pill_w = ((remaining - avatar_reserve) * 0.58).clamp(280.0, 660.0);
                let slack = ((remaining - avatar_reserve - pill_w) / 2.0).max(4.0);
                ui.add_space(slack);
                let mut submitted = false;
                let (pill_rect, _) = ui.allocate_exact_size(egui::vec2(pill_w, 42.0), egui::Sense::hover());
                ui.painter().rect_filled(pill_rect, egui::Rounding::same(21.0), panel2);
                ui.allocate_ui_at_rect(pill_rect, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space(16.0);
                        let (iread, _) = ui.allocate_exact_size(egui::vec2(19.0, 19.0), egui::Sense::hover());
                        let srect = egui::Rect::from_center_size(iread.center(), egui::vec2(17.0, 17.0));
                        widgets::draw_nav_icon(ui.painter(), srect, widgets::NavIcon::Search, sub);
                        ui.add_space(10.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut app.search_query)
                                .hint_text("Search songs, albums, artists")
                                .desired_width(pill_w - 118.0)
                                .frame(false),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submitted = true;
                        }
                        ui.add_space(6.0);
                        if widgets::icon_click(ui, 30.0, "Search", |p, r| {
                            widgets::draw_headphones(p, r, sub);
                        }) {
                            submitted = true;
                        }
                    });
                });
                if submitted {
                    let q = app.search_query.clone();
                    app.do_search(q);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // custom window controls (frameless window, like ytm-rs): close | maximize | minimize
                    let maximized_now = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                    if window_button(ui, 2, maximized_now, accent) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if window_button(ui, 1, maximized_now, accent) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized_now));
                    }
                    if window_button(ui, 0, maximized_now, accent) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    ui.add_space(6.0);
                    let (arect, aresp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                    ui.painter().circle_filled(arect.center(), 18.0, panel2);
                    ui.painter().circle_stroke(arect.center(), 18.0, egui::Stroke::new(1.0, Color32::from_white_alpha(40)));
                    ui.painter().text(arect.center(), egui::Align2::CENTER_CENTER, "W", egui::FontId::proportional(17.0), accent);
                    aresp.clone().on_hover_text("Settings");
                    if aresp.clicked() { app.page = Page::Settings; }
                });
            });
        });
}
