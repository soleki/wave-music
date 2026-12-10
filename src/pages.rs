use crate::{store, widgets, ytm, Page, WaveApp};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use egui::{Align, Color32, FontId, Layout, RichText};
use crate::models::{Playlist, Track, TrackKind};

// ---------------- sidebar ----------------

fn nav_btn(ui: &mut egui::Ui, icon: widgets::NavIcon, label: &str, selected: bool, accent: Color32, sub: Color32, collapsed: bool) -> bool {
    let _ = accent;
    let width = ui.available_width();
    if collapsed {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 44.0), egui::Sense::click());
        if selected {
            ui.painter().rect_filled(rect.shrink(6.0), egui::Rounding::same(12.0), Color32::from_white_alpha(44));
        } else if resp.hovered() {
            ui.painter().rect_filled(rect.shrink(6.0), egui::Rounding::same(12.0), Color32::from_white_alpha(14));
        }
        let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(23.0, 23.0));
        widgets::draw_nav_icon(ui.painter(), icon_rect, icon, if selected { Color32::WHITE } else { sub });
        resp.clone().on_hover_text(label);
        return resp.clicked();
    }
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 42.0), egui::Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(44));
    } else if resp.hovered() {
        painter.rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(12));
    }
    let icon_color = if selected { Color32::WHITE } else { sub };
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.center().y - 11.0),
        egui::vec2(22.0, 22.0),
    );
    widgets::draw_nav_icon(painter, icon_rect, icon, icon_color);
    let txt_color = if selected { Color32::WHITE } else { widgets::accent([198, 198, 208]) };
    painter.text(
        egui::pos2(rect.left() + 46.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(15.0),
        txt_color,
    );
    resp.clicked()
}

fn sidebar_wrapped(ui: &mut egui::Ui, text: &str, color: Color32) {
    let mut line = String::new();
    for word in text.split_whitespace() {
        if line.chars().count() + word.chars().count() + 1 > 30 && !line.is_empty() {
            ui.label(RichText::new(line.clone()).color(color).size(11.5));
            line = String::new();
        }
        if !line.is_empty() { line.push(' '); }
        line.push_str(word);
    }
    if !line.is_empty() {
        ui.label(RichText::new(line).color(color).size(11.5));
    }
}

pub fn render_sidebar(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let collapsed = app.sidebar_collapsed;
    crate::paint_ambient_bg(ui, app);
    ui.add_space(10.0);
    if collapsed {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
            let c = rect.center();
            ui.painter().circle_filled(c, 18.0, accent);
            ui.painter().text(c, egui::Align2::CENTER_CENTER, "♪", FontId::proportional(21.0), Color32::BLACK);
        });
        ui.add_space(10.0);
    }

    let cur = app.page.clone();
    if nav_btn(ui, widgets::NavIcon::Home, "Home", cur == Page::Home, accent, sub, collapsed) { app.page = Page::Home; }
    if nav_btn(ui, widgets::NavIcon::Explore, "Explore", cur == Page::Explore, accent, sub, collapsed) {
        app.page = Page::Explore;
        app.load_explore();
    }
    if nav_btn(ui, widgets::NavIcon::Search, "Search", cur == Page::Search, accent, sub, collapsed) { app.page = Page::Search; }
    if nav_btn(ui, widgets::NavIcon::Library, "Library", cur == Page::Library, accent, sub, collapsed) { app.page = Page::Library; }
    if nav_btn(ui, widgets::NavIcon::Stats, "Your Stats", cur == Page::Stats, accent, sub, collapsed) { app.page = Page::Stats; }
    // Listen together quick action (opens Library import section)
    if nav_btn(ui, widgets::NavIcon::Music, "Listen together", false, accent, sub, collapsed) { app.page = Page::Library; }

    if !collapsed {
        ui.add_space(16.0);
        ui.label(RichText::new("P L A Y L I S T S").color(sub).size(11.0).strong());
        ui.add_space(6.0);
        if sidebar_playlist_row(app, ui, "Liked Songs", &format!("{} tracks", app.db.liked.len()), app.db.liked.first().cloned(), true, false) {
            app.page = Page::Library;
        }
        let playlists_snapshot: Vec<Playlist> = app.db.playlists.clone();
        for (i, pl) in playlists_snapshot.iter().enumerate() {
            if sidebar_playlist_row(app, ui, &pl.name, &format!("{} tracks", pl.tracks.len()), pl.tracks.first().cloned(), false, cur == Page::Playlist(i)) {
                app.page = Page::Playlist(i);
            }
        }
        ui.add_space(2.0);
        if app.show_pl_input {
            ui.horizontal(|ui| {
                let w = ui.available_width() - 118.0;
                ui.add(egui::TextEdit::singleline(&mut app.new_playlist_name).hint_text("Playlist name").desired_width(w.max(60.0)));
                if ui.small_button("Create").clicked() {
                    let name = app.new_playlist_name.trim().to_string();
                    if !name.is_empty() {
                        let idx = app.create_playlist(name, Vec::new());
                        app.new_playlist_name.clear();
                        app.show_pl_input = false;
                        app.page = Page::Playlist(idx);
                    }
                }
                if ui.small_button("✕").clicked() {
                    app.show_pl_input = false;
                    app.new_playlist_name.clear();
                }
            });
        } else {
            let width = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(12));
            }
            ui.painter().text(
                egui::pos2(rect.left() + 12.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                "＋  New playlist",
                FontId::proportional(14.0),
                sub,
            );
            if resp.clicked() { app.show_pl_input = true; }
        }
    }

    // Settings pinned to the bottom of the sidebar, like the reference
    {
        let remaining = ui.available_height();
        if remaining > 48.0 {
            ui.add_space(remaining - 48.0);
        }
        if nav_btn(ui, widgets::NavIcon::Settings, "Settings", cur == Page::Settings, accent, sub, collapsed) {
            app.page = Page::Settings;
        }
    }
}

fn sidebar_playlist_row(app: &mut WaveApp, ui: &mut egui::Ui, title: &str, subtitle: &str, cover: Option<Track>, heart: bool, selected: bool) -> bool {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 48.0), egui::Sense::click());
    if selected {
        ui.painter().rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(44));
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(14));
    }
    let trect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.center().y - 19.0),
        egui::vec2(38.0, 38.0),
    );
    if heart {
        ui.painter().rect_filled(trect, 8.0, accent.gamma_multiply(0.85));
        let hrect = egui::Rect::from_center_size(trect.center(), egui::vec2(22.0, 22.0));
        widgets::draw_heart(ui.painter(), hrect, Color32::WHITE, true);
    } else if let Some(t) = &cover {
        let tex = app.texture_for_track(ui.ctx(), t);
        match tex {
            Some(tex) => {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().with_clip_rect(trect).image(tex.id(), trect.shrink(1.0), uv, Color32::WHITE);
            }
            None => {
                ui.painter().rect_filled(trect, 8.0, Color32::from_white_alpha(20));
                ui.painter().text(trect.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(18.0), accent);
            }
        }
    } else {
        ui.painter().rect_filled(trect, 8.0, Color32::from_white_alpha(20));
        ui.painter().text(trect.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(18.0), accent);
    }
    ui.painter().rect_stroke(trect, 8.0, egui::Stroke::new(1.0, Color32::from_white_alpha(30)));
    let tx = trect.right() + 12.0;
    ui.painter().text(
        egui::pos2(tx, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        truncate_str(title, 22),
        FontId::proportional(14.0),
        Color32::WHITE,
    );
    ui.painter().text(
        egui::pos2(tx, rect.center().y + 11.0),
        egui::Align2::LEFT_CENTER,
        truncate_str(subtitle, 26),
        FontId::proportional(12.0),
        sub,
    );
    resp.clicked()
}


// ---------------- shared row/card widgets ----------------

fn placeholder_tile(ui: &mut egui::Ui, size: f32, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 8.0, Color32::from_white_alpha(18));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(size * 0.45), accent);
}

fn track_row(app: &mut WaveApp, ui: &mut egui::Ui, track: &Track, queue: &[Track], show_remove: bool, mixes: bool) -> bool {
    if app.db.settings.hide_explicit && track.explicit {
        return false;
    }
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let t = track.clone();
    let q = queue.to_vec();
    let is_current = app.current.as_ref().map(|c| c.key()) == Some(t.key());
    let liked = app.db.is_liked(&t);
    let downloaded = app.db.downloads.contains_key(&t.key());
    let dl_frac = app.download_progress.get(&t.key()).copied();
    let mut remove_clicked = false;
    let mut play = false;
    let mut pending_add: Option<usize> = None;
    let mut pending_new_playlist = false;
    let mut pending_download = false;
    let mut pending_radio = false;
    let mut pending_artist: Option<String> = None;
    let mut pending_copy = false;

    let row_width = ui.available_width();
    let (row_rect, row_resp) = ui.allocate_exact_size(egui::vec2(row_width, if mixes { 52.0 } else { 58.0 }), egui::Sense::hover());
    let hovered = row_resp.hovered();
    if is_current {
        ui.painter().rect_filled(row_rect, egui::Rounding::same(10.0), accent.gamma_multiply(0.13));
    } else if hovered {
        ui.painter().rect_filled(row_rect, egui::Rounding::same(10.0), Color32::from_white_alpha(11));
    }

    ui.allocate_ui_at_rect(row_rect, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if is_current {
                ui.label(RichText::new("▶").color(accent).size(13.0));
            }
            // thumb (clickable)
            let tex = app.texture_for_track_sized(ui.ctx(), &t, 120);
            let thumb_sz = if mixes { 40.0 } else { 46.0 };
            let (trect, tresp) = if let Some(tex) = tex {
                let r = ui.add(
                    egui::Image::new((tex.id(), egui::vec2(thumb_sz, thumb_sz)))
                        .rounding(egui::Rounding::same(8.0))
                        .sense(egui::Sense::click()),
                );
                (r.rect, r)
            } else {
                let (r2, rresp) = ui.allocate_exact_size(egui::vec2(thumb_sz, thumb_sz), egui::Sense::click());
                ui.painter().rect_filled(r2, 8.0, Color32::from_white_alpha(20));
                ui.painter().text(r2.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(20.0), accent);
                (r2, rresp)
            };
            ui.painter().rect_stroke(trect, 8.0, egui::Stroke::new(1.0, Color32::from_white_alpha(30)));
            if tresp.clicked() { play = true; }
            tresp.clone().on_hover_text("Play");

            ui.vertical(|ui| {
                // mixes rows must stay single-line so the grid columns align uniformly;
                // title gets (almost) the full remaining width minus the ⋮ button
                let avail = ui.available_width();
                let tw = if mixes {
                    (avail - 46.0).max(120.0)
                } else {
                    (avail * 0.48).clamp(140.0, 460.0)
                };
                ui.set_width(tw);
                let title_resp = ui.add(egui::Label::new(
                    RichText::new(truncate_str(&t.title, if mixes { 36 } else { 52 }))
                        .color(if is_current { accent } else { Color32::WHITE })
                        .size(if mixes { 14.0 } else { 15.0 })
                        .strong(),
                ).sense(egui::Sense::click()));
                if title_resp.clicked() { play = true; }
                let mut sub_text = t.display_artist().to_string();
                if !t.album.is_empty() { sub_text.push_str(&format!(" • {}", t.album)); }
                if t.kind != TrackKind::Song { sub_text = format!("{} • {}", t.kind_label(), sub_text); }
                if t.is_local_only() { sub_text.push_str(" • Local file"); }
                ui.label(RichText::new(truncate_str(&sub_text, if mixes { 44 } else { 64 })).color(sub).size(if mixes { 12.0 } else { 12.5 }));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let show_hover = hovered || is_current;
                let show_dots = show_hover || mixes;
                // overflow menu first (= rightmost in this layout); always visible in mixes rows like the reference
                if show_dots {
                    let playlists_snapshot: Vec<(usize, String)> = app.db.playlists.iter().enumerate().map(|(i, p)| (i, p.name.clone())).collect();
                    let has_artist = !t.artist_id.is_empty();
                    let artist_id = t.artist_id.clone();
                    let popup_id = egui::Id::new(format!("rowmenu_{}", t.key()));
                    let (dot_rect, dot_resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
                    if dot_resp.hovered() {
                        ui.painter().rect_filled(dot_rect, egui::Rounding::same(8.0), Color32::from_white_alpha(16));
                    }
                    widgets::draw_dots(ui.painter(), dot_rect, sub);
                    dot_resp.clone().on_hover_text("More actions");
                    if dot_resp.clicked() {
                        ui.ctx().memory_mut(|m| m.toggle_popup(popup_id));
                    }
                    egui::popup_below_widget::<()>(ui, popup_id, &dot_resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui: &mut egui::Ui| {
                        ui.set_min_width(190.0);
                        ui.label(RichText::new("Add to playlist").color(sub).size(12.0));
                        if playlists_snapshot.is_empty() {
                            ui.label("No playlists yet");
                        }
                        for (idx, name) in &playlists_snapshot {
                            if ui.button(name.clone()).clicked() { pending_add = Some(*idx); ui.close_menu(); }
                        }
                        if ui.button("＋ New playlist with this song").clicked() { pending_new_playlist = true; ui.close_menu(); }
                        ui.separator();
                        if !t.id.is_empty() && !downloaded {
                            if ui.button("⬇ Download for offline").clicked() { pending_download = true; ui.close_menu(); }
                        }
                        if ui.button("♪ Start radio").clicked() { pending_radio = true; ui.close_menu(); }
                        if has_artist {
                            if ui.button("Open artist page").clicked() { pending_artist = Some(artist_id.clone()); ui.close_menu(); }
                        }
                        if !t.id.is_empty() {
                            if ui.button("Copy YouTube link").clicked() { pending_copy = true; ui.close_menu(); }
                        }
                    });
                }
                if !mixes {
                    ui.label(RichText::new(store::fmt_duration(t.duration_secs)).color(sub).size(12.5));
                }
                if let Some(f) = dl_frac {
                    ui.label(RichText::new(format!("{:.0}%", f * 100.0)).color(accent).size(12.0));
                } else if downloaded && !hovered {
                    ui.label(RichText::new("✓").color(accent).size(14.0)).on_hover_text("Downloaded — plays offline");
                }
                if show_hover {
                    if show_remove {
                        if ui.small_button("✕").on_hover_text("Remove from playlist").clicked() { remove_clicked = true; }
                    }
                    if widgets::icon_click(ui, 32.0, "Add to queue", |p, r| {
                        p.text(r.center(), egui::Align2::CENTER_CENTER, "＋", FontId::proportional(19.0), sub);
                    }) {
                        app.add_to_queue(t.clone(), false);
                    }
                    if !t.id.is_empty() && !downloaded {
                        if widgets::icon_click(ui, 32.0, "Download for offline", |p, r| {
                            widgets::draw_download(p, r, sub);
                        }) {
                            app.start_download(t.clone());
                        }
                    }
                    if widgets::icon_click(ui, 32.0, "Start radio", |p, r| {
                        p.text(r.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(18.0), sub);
                    }) {
                        pending_radio = true;
                    }
                    if widgets::icon_click(ui, 32.0, "Like", |p, r| {
                        widgets::draw_heart(p, r, if liked { accent } else { sub }, liked);
                    }) {
                        app.toggle_like(&t);
                    }
                }
            });
        });
    });

    if let Some(idx) = pending_add {
        if idx < app.db.playlists.len() {
            if app.db.playlists[idx].tracks.iter().any(|x| x.key() == t.key()) {
                app.toast(format!("Already in “{}”", app.db.playlists[idx].name));
            } else {
                let pname = app.db.playlists[idx].name.clone();
                app.db.playlists[idx].tracks.push(t.clone());
                app.save();
                app.toast(format!("Added to “{}”", pname));
            }
        }
    }
    if pending_new_playlist {
        let _idx = app.create_playlist(format!("{} mix", t.title), vec![t.clone()]);
        app.toast("Created playlist — find it in the sidebar".into());
    }
    if pending_download {
        app.start_download(t.clone());
    }
    if pending_radio {
        let tx = app.msg_tx.clone();
        let seed = t.clone();
        app.toast("Starting radio…".into());
        std::thread::spawn(move || {
            let qq = format!("{} {} radio", seed.artist, seed.title);
            let mut tracks = Vec::new();
            if let Ok(r) = ytm::search(&qq) {
                tracks = r.tracks.into_iter().filter(|x| x.key() != seed.key()).take(15).collect();
            }
            let _ = tx.send(crate::Msg::RadioDone(tracks));
        });
    }
    if let Some(id) = pending_artist {
        app.open_browse(&id, true);
    }
    if pending_copy && !t.id.is_empty() {
        ui.ctx().copy_text(format!("https://music.youtube.com/watch?v={}", t.id));
        app.toast("YouTube link copied".into());
    }
    if play {
        app.play_track(t.clone(), Some(q));
    }
    ui.add_space(2.0);
    remove_clicked
}

fn truncate_str(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn card_tile(app: &mut WaveApp, ui: &mut egui::Ui, card: &ytm::ResultCard, width: f32) -> bool {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let mut clicked = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        let tex = app.texture_for_url_sized(ui.ctx(), &card.thumb, 360);
        let rect;
        let resp;
        if let Some(tex) = tex {
            let r = ui.add(
                egui::Image::new((tex.id(), egui::vec2(width, width)))
                    .rounding(egui::Rounding::same(14.0))
                    .sense(egui::Sense::click()),
            );
            rect = r.rect;
            resp = r;
        } else {
            let (r2, rresp) = ui.allocate_exact_size(egui::vec2(width, width), egui::Sense::click());
            ui.painter().rect_filled(r2, 14.0, Color32::from_white_alpha(20));
            ui.painter().text(r2.center(), egui::Align2::CENTER_CENTER, if card.is_artist { "♫" } else { "♪" }, FontId::proportional(44.0), accent);
            rect = r2;
            resp = rresp;
        }
        ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0, Color32::from_white_alpha(36)));
        if resp.hovered() {
            let btn = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 28.0, rect.bottom() - 28.0),
                egui::vec2(42.0, 42.0),
            );
            ui.painter().circle_filled(btn.center(), 21.0, Color32::WHITE);
            widgets::draw_play_pause(ui.painter(), btn, false, Color32::BLACK);
        }
        if resp.clicked() { clicked = true; }
        resp.clone().on_hover_text("Open");
        ui.add_space(5.0);
        ui.label(RichText::new(truncate_str(&card.title, 52)).color(Color32::WHITE).size(14.0).strong());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(truncate_str(&card.subtitle, 30)).color(sub).size(12.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let popup_id = egui::Id::new(format!("cardmenu_{}", card.browse_id));
                let (dot_rect, dot_resp) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
                widgets::draw_dots(ui.painter(), dot_rect, sub);
                dot_resp.clone().on_hover_text("More actions");
                if dot_resp.clicked() {
                    ui.ctx().memory_mut(|m| m.toggle_popup(popup_id));
                }
                let browse_id = card.browse_id.clone();
                egui::popup_below_widget::<()>(ui, popup_id, &dot_resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui: &mut egui::Ui| {
                    ui.set_min_width(180.0);
                    if ui.button("Open").clicked() {
                        clicked = true;
                        ui.close_menu();
                    }
                    if ui.button("Copy YouTube Music link").clicked() {
                        let url = if let Some(vid) = browse_id.strip_prefix("VL") {
                            format!("https://music.youtube.com/playlist?list=VL{}", vid)
                        } else if browse_id.starts_with("UC") {
                            format!("https://music.youtube.com/channel/{}", browse_id)
                        } else {
                            format!("https://music.youtube.com/browse/{}", browse_id)
                        };
                        ui.ctx().copy_text(url);
                        ui.close_menu();
                    }
                });
            });
        });
    });
    clicked
}

fn shelf_cards(app: &mut WaveApp, ui: &mut egui::Ui, shelf: &ytm::Shelf, shelf_idx: usize) {
    let accent = widgets::accent(app.theme.accent);
    let salt = format!("shelf_{}_{}", shelf_idx, shelf.title);
    if !shelf.title.is_empty() || !shelf.cards.is_empty() {
        ui.horizontal(|ui| {
            if !shelf.title.is_empty() {
                ui.label(RichText::new(shelf.title.clone()).color(Color32::WHITE).size(24.0).strong());
            }
            if !shelf.cards.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_click(ui, 30.0, "Scroll right", |p, r| {
                        widgets::draw_chevron(p, r, Color32::WHITE, false, false);
                    }) {
                        *app.shelf_scroll_delta.entry(salt.clone()).or_insert(0.0) += 620.0;
                    }
                    if widgets::icon_click(ui, 30.0, "Scroll left", |p, r| {
                        widgets::draw_chevron(p, r, Color32::WHITE, true, false);
                    }) {
                        *app.shelf_scroll_delta.entry(salt.clone()).or_insert(0.0) -= 620.0;
                    }
                });
            }
        });
        ui.add_space(6.0);
    }
    if !shelf.tracks.is_empty() {
        let tracks = shelf.tracks.clone();
        for t in &tracks {
            track_row(app, ui, t, &tracks, false, false);
        }
    }
    if !shelf.cards.is_empty() {
        let cards = shelf.cards.clone();
        egui::ScrollArea::horizontal().id_salt(salt.clone()).show(ui, |ui| {
            if let Some(d) = app.shelf_scroll_delta.remove(&salt) {
                ui.scroll_with_delta(egui::Vec2::new(d, 0.0));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for card in &cards {
                    let c = card.clone();
                    if card_tile(app, ui, &c, 200.0) {
                        app.open_browse(&c.browse_id, c.is_artist);
                    }
                }
            });
        });
    }
    let _ = accent;
    ui.add_space( matching_space() );
}

fn matching_space() -> f32 { 14.0 }

// ---------------- Home / Explore ----------------

fn greeting() -> &'static str {
    match chrono::Timelike::hour(&chrono::Local::now()) {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

fn recent_history_tracks(app: &WaveApp) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<Track> = Vec::new();
    for ev in app.db.history.iter().rev() {
        if seen.insert(ev.key.clone()) {
            let id = ev.key.strip_prefix("yt:").unwrap_or("").to_string();
            let mut t = Track::new_yt(id, ev.title.clone(), ev.artist.clone());
            t.album = ev.album.clone();
            t.thumb = ev.thumb.clone();
            out.push(t);
            if out.len() >= 14 { break; }
        }
    }
    out
}

fn listen_again_tile(app: &mut WaveApp, ui: &mut egui::Ui, track: &Track, queue: &[Track]) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let t = track.clone();
    let mut clicked = false;
    ui.vertical(|ui| {
        ui.set_width(196.0);
        let tex = app.texture_for_track_sized(ui.ctx(), &t, 360);
        let (rect, resp) = if let Some(tex) = tex {
            let r = ui.add(
                egui::Image::new((tex.id(), egui::vec2(196.0, 196.0)))
                    .rounding(egui::Rounding::same(14.0))
                    .sense(egui::Sense::click()),
            );
            (r.rect, r)
        } else {
            let (r2, rresp) = ui.allocate_exact_size(egui::vec2(196.0, 196.0), egui::Sense::click());
            ui.painter().rect_filled(r2, 14.0, Color32::from_white_alpha(20));
            ui.painter().text(r2.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(56.0), accent);
            (r2, rresp)
        };
        ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0, Color32::from_white_alpha(36)));
        if resp.hovered() {
            let btn = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 30.0, rect.bottom() - 30.0),
                egui::vec2(44.0, 44.0),
            );
            ui.painter().circle_filled(btn.center(), 22.0, Color32::WHITE);
            widgets::draw_play_pause(ui.painter(), btn, false, Color32::BLACK);
        }
        if resp.clicked() { clicked = true; }
        resp.clone().on_hover_text(format!("{} — {}", t.title, t.display_artist()));
    });
    if clicked {
        app.play_track(t, Some(queue.to_vec()));
    }
}

fn render_feed(app: &mut WaveApp, ui: &mut egui::Ui, explore: bool) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let page_data = if explore { app.explore.clone() } else { app.home.clone() };
    let loading = if explore { app.explore_loading } else { app.home_loading };
    let error = if explore { None } else { app.home_error.clone() };

    egui::ScrollArea::vertical().show(ui, |ui| {
        if !explore {
            let panel2 = widgets::accent(app.theme.panel2);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (label, q) in [
                    ("Energize", "workout pop hits"), ("Feel good", "feel good hits"), ("Relax", "relaxing acoustic"),
                    ("Workout", "workout motivational music"), ("Party", "party hits"), ("Commute", "drive chill music"),
                    ("Focus", "lofi focus beats"), ("Romance", "love songs romantic"), ("Sad", "sad songs acoustic"),
                    ("Sleep", "sleep ambient music"),
                ] {
                    if ui.add(egui::Button::new(RichText::new(label).color(Color32::WHITE).size(13.0))
                        .fill(panel2)
                        .stroke(egui::Stroke::NONE)
                        .rounding(egui::Rounding::same(18.0)))
                        .clicked()
                    {
                        app.do_search(q.to_string());
                    }
                }
            });
            ui.add_space(16.0);
        } else {
            ui.label(RichText::new("Explore").color(Color32::WHITE).size(30.0).strong());
            ui.label(RichText::new("Charts, new releases and what's trending on YouTube Music.").color(sub).size(14.0));
            ui.add_space(10.0);
        }

        if loading && page_data.is_none() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Loading your feed from YouTube Music…").color(sub));
            });
        }

        if let Some(err) = &error {
            egui::Frame::default().fill(Color32::from_white_alpha(14)).rounding(12.0).inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
                ui.label(RichText::new(format!("Couldn't load the home feed: {}", err)).color(Color32::WHITE).size(14.0));
                ui.label(RichText::new("Search still works. Check your connection, then retry.").color(sub).size(13.0));
                if ui.button("Retry").clicked() { app.load_home(); }
            });
            ui.add_space(10.0);
        }

        if let Some(page) = &page_data {
            // quick picks = first shelf tracks (or all tracks)
            let mut all_tracks: Vec<Track> = if !page.tracks.is_empty() {
                page.tracks.clone()
            } else {
                page.shelves.iter().find(|s| !s.tracks.is_empty()).map(|s| s.tracks.clone()).unwrap_or_default()
            };
            if all_tracks.is_empty() {
                // guest home feed sometimes has no playable rows — fall back to the
                // user's own music so Song mixes is never an empty section
                let mut seen = std::collections::HashSet::new();
                let mut fallback: Vec<Track> = Vec::new();
                for t in app.db.liked.iter().chain(recent_history_tracks(app).iter()) {
                    if seen.insert(t.key()) {
                        fallback.push(t.clone());
                    }
                }
                all_tracks = fallback;
            }
            if !explore && !all_tracks.is_empty() {
                let max_offset = all_tracks.len().saturating_sub(12);
                if app.quick_offset > max_offset { app.quick_offset = max_offset; }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Song mixes").color(Color32::WHITE).size(24.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_click(ui, 32.0, "Next mixes", |p, r| {
                            widgets::draw_chevron(p, r, Color32::WHITE, false, false);
                        }) {
                            app.quick_offset = (app.quick_offset + 12).min(max_offset);
                        }
                        let prev_col = if app.quick_offset > 0 { Color32::WHITE } else { sub };
                        if widgets::icon_click(ui, 32.0, "Previous mixes", |p, r| {
                            widgets::draw_chevron(p, r, prev_col, true, false);
                        }) {
                            app.quick_offset = app.quick_offset.saturating_sub(12);
                        }
                        if ui.button(RichText::new("▶ Play all").color(accent)).clicked() {
                            let first = all_tracks[0].clone();
                            app.play_track(first, Some(all_tracks.clone()));
                        }
                        if ui.button("Shuffle").clicked() {
                            app.shuffle = true;
                            let first = all_tracks[0].clone();
                            app.play_track(first, Some(all_tracks.clone()));
                        }
                    });
                });
                ui.add_space(8.0);
                let visible: Vec<Track> = all_tracks.iter().skip(app.quick_offset).take(12).cloned().collect();
                let avail_w = ui.available_width();
                if avail_w > 900.0 {
                    ui.columns(3, |cols| {
                        for (i, t) in visible.iter().enumerate() {
                            track_row(app, &mut cols[i % 3], t, &all_tracks, false, true);
                        }
                    });
                } else if avail_w > 560.0 {
                    ui.columns(2, |cols| {
                        for (i, t) in visible.iter().enumerate() {
                            track_row(app, &mut cols[i % 2], t, &all_tracks, false, true);
                        }
                    });
                } else {
                    for t in &visible {
                        track_row(app, ui, t, &all_tracks, false, true);
                    }
                }
                ui.add_space(18.0);
            }
            if !explore {
                let recent = recent_history_tracks(app);
                if !recent.is_empty() {
                    ui.label(RichText::new("Listen again").color(Color32::WHITE).size(24.0).strong());
                    ui.add_space(10.0);
                    egui::ScrollArea::horizontal().id_salt("listen_again").show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            for t in &recent {
                                listen_again_tile(app, ui, t, &recent);
                            }
                        });
                    });
                    ui.add_space(18.0);
                }
            }
            let shelves = page.shelves.clone();
            for (si, shelf) in shelves.iter().enumerate() {
                // the feed's own mixes shelf duplicates the Song mixes grid above — skip it
                if !shelf.tracks.is_empty() && !all_tracks.is_empty()
                    && shelf.tracks[0].id == all_tracks[0].id && !shelf.tracks[0].id.is_empty()
                {
                    continue;
                }
                shelf_cards(app, ui, shelf, si);
            }
            if page.shelves.is_empty() && page.tracks.is_empty() && !loading {
                ui.label(RichText::new("The feed came back empty (YouTube sometimes rate-limits guests).").color(sub));
                if ui.button("Retry").clicked() {
                    if explore { app.explore = None; app.load_explore(); } else { app.load_home(); }
                }
            }
        } else if !loading {
            // offline / first-load fallback suggestions
            ui.label(RichText::new("Start with a search").color(Color32::WHITE).size(20.0).strong());
            ui.add_space(6.0);
            for q in ["Top hits 2026", "Billie Eilish", "Lo-fi beats to relax", "Taylor Swift", "Discover Weekly vibes", "Yesterday's hits"] {
                if ui.button(q).clicked() { app.do_search(q.to_string()); }
                ui.add_space(2.0);
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Tip: the first play downloads the small yt-dlp helper once (~18 MB) so real songs can stream. You can also drop local audio files anywhere in the window.").color(sub).size(13.0));
        }

        if !app.local_tracks.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("On this device").color(Color32::WHITE).size(20.0).strong());
            let locals = app.local_tracks.clone();
            for t in locals.iter().take(6) {
                track_row(app, ui, t, &locals, false, false);
            }
            if ui.button("Open Library →").clicked() { app.page = Page::Library; }
        }
    });
}

pub fn render_home(app: &mut WaveApp, ui: &mut egui::Ui) { render_feed(app, ui, false); }
pub fn render_explore(app: &mut WaveApp, ui: &mut egui::Ui) { render_feed(app, ui, true); }

// ---------------- Search ----------------

pub fn render_search(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let mut query = app.search_query.clone();
    let mut submitted = false;
    ui.horizontal(|ui| {
        let resp = ui.add(egui::TextEdit::singleline(&mut query)
            .hint_text("Search songs, artists, albums, podcasts…")
            .desired_width(ui.available_width() - 110.0)
            .font(egui::TextStyle::Heading));
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            submitted = true;
        }
        if ui.button(RichText::new("Search").color(Color32::WHITE)).clicked() { submitted = true; }
    });
    if submitted {
        app.search_query = query.clone();
        app.do_search(query.clone());
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for f in ["All", "Songs", "Videos", "Podcasts", "Albums", "Artists", "Playlists"] {
            if widgets::chip(ui, f, app.search_filter == f, accent) {
                app.search_filter = f.to_string();
            }
        }
    });
    ui.add_space(6.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        if app.search_loading {
            ui.horizontal(|ui| { ui.spinner(); ui.label("Searching YouTube Music…"); });
            return;
        }
        let Some(results) = app.search_results.clone() else {
            ui.vertical(|ui| {
                ui.label(RichText::new("Search the whole YouTube Music catalogue").color(Color32::WHITE).size(20.0).strong());
                ui.label(RichText::new("Try an artist, a song title, a mood (“rainy day jazz”), or paste a vibe. Podcasts and videos live here too — use the filters above.").color(sub).size(14.0));
                ui.add_space(8.0);
                for q in ["Billie Eilish", "lofi hip hop radio", "Sakura Sakura", "podcast true crime", "workout motivational"] {
                    if ui.button(q).clicked() { app.do_search(q.to_string()); }
                }
            });
            return;
        };
        if results.tracks.is_empty() && results.cards.is_empty() {
            ui.label(RichText::new("No results. Try different words, or check your connection.").color(sub));
            return;
        }

        let filter = app.search_filter.clone();
        let tracks_match = |t: &Track| match filter.as_str() {
            "Songs" => t.kind == TrackKind::Song,
            "Videos" => t.kind == TrackKind::Video,
            "Podcasts" => t.kind == TrackKind::Podcast,
            _ => true,
        };
        let filtered_tracks: Vec<Track> = results.tracks.iter().filter(|t| tracks_match(t)).cloned().collect();

        // top result
        if filter == "All" {
            if let Some(top) = results.tracks.first().or_else(|| results.tracks.iter().find(|t| t.kind == TrackKind::Song)) {
                let top = top.clone();
                ui.label(RichText::new("Top result").color(Color32::WHITE).size(18.0).strong());
                egui::Frame::default().fill(Color32::from_white_alpha(14)).rounding(14.0).inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let tex = app.texture_for_track_sized(ui.ctx(), &top, 360);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(120.0, 120.0), egui::Sense::click());
                        if let Some(tex) = tex {
                            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                            ui.painter().with_clip_rect(rect).image(tex.id(), rect, uv, Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(rect, 10.0, Color32::from_white_alpha(22));
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(44.0), accent);
                        }
                        if resp.clicked() {
                            let q = results.tracks.clone();
                            app.play_track(top.clone(), Some(q));
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(top.title.clone()).color(Color32::WHITE).size(24.0).strong());
                            ui.label(RichText::new(format!("{} • {}", top.kind_label(), top.display_artist())).color(sub).size(14.0));
                            if ui.button(RichText::new("▶ Play").color(accent)).clicked() {
                                let q = results.tracks.clone();
                                app.play_track(top.clone(), Some(q));
                            }
                        });
                    });
                });
                ui.add_space(10.0);
            }
        }

        if !filtered_tracks.is_empty() && (filter == "All" || filter == "Songs" || filter == "Videos" || filter == "Podcasts") {
            ui.label(RichText::new("Songs").color(Color32::WHITE).size(18.0).strong());
            for t in &filtered_tracks {
                track_row(app, ui, t, &filtered_tracks, false, false);
            }
            ui.add_space(8.0);
        }

        let mut show_cards: Vec<ytm::ResultCard> = Vec::new();
        for c in &results.cards {
            let keep = match filter.as_str() {
                "All" => true,
                "Albums" => !c.is_artist && (c.subtitle.to_lowercase().contains("album") || c.browse_id.starts_with("MPRE")),
                "Artists" => c.is_artist,
                "Playlists" => !c.is_artist && (c.browse_id.starts_with("VL") || c.subtitle.to_lowercase().contains("playlist")),
                "Podcasts" => c.subtitle.to_lowercase().contains("podcast"),
                _ => filter == "All",
            };
            if keep { show_cards.push(c.clone()); }
        }
        if filter == "All" && show_cards.is_empty() && !results.cards.is_empty() {
            show_cards = results.cards.clone();
        }
        if !show_cards.is_empty() {
            ui.label(RichText::new("Albums, artists & playlists").color(Color32::WHITE).size(18.0).strong());
            ui.horizontal_wrapped(|ui| {
                for card in &show_cards.clone() {
                    if card_tile(app, ui, card, 184.0) {
                        app.open_browse(&card.browse_id, card.is_artist);
                    }
                }
            });
        }
    });
}

// ---------------- Browse (artist / album / playlist from YouTube Music) ----------------

pub fn render_browse(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let (bid, is_artist) = match &app.page {
        Page::Browse { id, is_artist } => (id.clone(), *is_artist),
        _ => return,
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        if app.browse_loading && app.current_browse.is_none() {
            ui.horizontal(|ui| { ui.spinner(); ui.label("Loading from YouTube Music…"); });
            return;
        }
        let Some(page) = app.current_browse.clone() else {
            ui.label("Couldn't load this page.");
            if ui.button("Back").clicked() { app.page = Page::Home; }
            if ui.button("Retry").clicked() { app.browse_cache.remove(&bid); app.open_browse(&bid, is_artist); }
            return;
        };
        // header
        ui.horizontal(|ui| {
            let tex = app.texture_for_url(ui.ctx(), &page.thumb);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(184.0, 184.0), egui::Sense::hover());
            if let Some(tex) = tex {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().with_clip_rect(rect).image(tex.id(), rect, uv, Color32::WHITE);
            } else {
                ui.painter().rect_filled(rect, 14.0, Color32::from_white_alpha(18));
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, if is_artist { "♫" } else { "♪" }, FontId::proportional(64.0), accent);
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(if is_artist { "Artist" } else { "Collection" }).color(sub).size(12.0).strong());
                ui.label(RichText::new(page.title.clone()).color(Color32::WHITE).size(34.0).strong());
                if !page.subtitle.is_empty() {
                    ui.label(RichText::new(page.subtitle.clone()).color(sub).size(14.0));
                }
                let total_dur: u64 = page.tracks.iter().map(|t| t.duration_secs).sum();
                ui.label(RichText::new(format!("{} songs • {}", page.tracks.len(), store::fmt_duration(total_dur))).color(sub).size(13.0));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if !page.tracks.is_empty() {
                        if ui.button(RichText::new("▶ Play").color(accent)).clicked() {
                            let first = page.tracks[0].clone();
                            let q = page.tracks.clone();
                            app.play_track(first, Some(q));
                        }
                        if ui.button("Shuffle").clicked() {
                            app.shuffle = true;
                            let first = page.tracks[0].clone();
                            let q = page.tracks.clone();
                            app.play_track(first, Some(q));
                        }
                        if ui.button("＋ Queue all").clicked() {
                            for t in &page.tracks { app.queue.push(t.clone()); }
                            app.toast("Added to queue".into());
                        }
                    }
                    if is_artist {
                        let followed = app.db.followed_artists.iter().any(|(id2, _)| id2 == &bid);
                        if ui.button(if followed { "✓ Following" } else { "Follow" }).clicked() {
                            if followed {
                                app.db.followed_artists.retain(|(id2, _)| id2 != &bid);
                            } else {
                                app.db.followed_artists.push((bid.clone(), page.title.clone()));
                            }
                            app.save();
                        }
                    }
                });
            });
        });
        ui.add_space(10.0);
        if !page.shelves.is_empty() {
            for (si, shelf) in page.shelves.clone().iter().enumerate() {
                shelf_cards(app, ui, shelf, si);
            }
        } else if !page.tracks.is_empty() {
            let tracks = page.tracks.clone();
            for t in &tracks {
                track_row(app, ui, t, &tracks, false, false);
            }
        }
    });
}

// ---------------- Local playlist page ----------------

pub fn render_playlist(app: &mut WaveApp, ui: &mut egui::Ui, idx: usize) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    if idx >= app.db.playlists.len() {
        ui.label("Playlist not found.");
        if ui.button("Back to Library").clicked() { app.page = Page::Library; }
        return;
    }
    let playlist = app.db.playlists[idx].clone();
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.horizontal(|ui| {
            // cover: first track art or gradient tile with initial
            let first = playlist.tracks.first().cloned();
            let tex = first.as_ref().and_then(|t| app.texture_for_track(ui.ctx(), t));
            let (rect, _) = ui.allocate_exact_size(egui::vec2(168.0, 168.0), egui::Sense::hover());
            if let Some(tex) = tex {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().with_clip_rect(rect).image(tex.id(), rect, uv, Color32::WHITE);
            } else {
                ui.painter().rect_filled(rect, 14.0, accent.gamma_multiply(0.5));
                let initial = playlist.name.chars().next().unwrap_or('♪').to_string();
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, FontId::proportional(72.0), Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.label(RichText::new("Playlist").color(sub).size(12.0).strong());
                let mut name = playlist.name.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut name).font(egui::TextStyle::Heading));
                if r.lost_focus() && name.trim().is_empty() == false && name != playlist.name {
                    app.db.playlists[idx].name = name;
                    app.save();
                }
                let total: u64 = playlist.tracks.iter().map(|t| t.duration_secs).sum();
                ui.label(RichText::new(format!("{} songs • {}", playlist.tracks.len(), store::fmt_duration(total))).color(sub).size(13.0));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if !playlist.tracks.is_empty() {
                        if ui.button(RichText::new("▶ Play").color(accent)).clicked() {
                            let first = playlist.tracks[0].clone();
                            let q = playlist.tracks.clone();
                            app.play_track(first, Some(q));
                        }
                        if ui.button("Shuffle").clicked() {
                            app.shuffle = true;
                            let first = playlist.tracks[0].clone();
                            let q = playlist.tracks.clone();
                            app.play_track(first, Some(q));
                        }
                    }
                    if ui.button("Export JSON").clicked() { export_playlist_file(app, idx, ExportFmt::Json); }
                    if ui.button("Export M3U8").clicked() { export_playlist_file(app, idx, ExportFmt::M3u); }
                    if ui.button("Export CSV").clicked() { export_playlist_file(app, idx, ExportFmt::Csv); }
                    if ui.button(RichText::new("Delete").color(Color32::LIGHT_RED)).clicked() {
                        let name = app.db.playlists[idx].name.clone();
                        app.db.playlists.remove(idx);
                        app.save();
                        app.toast(format!("Deleted playlist {}", name));
                        app.page = Page::Library;
                        return;
                    }
                });
                ui.label(RichText::new("Add songs with the ＋PL button on any track row, or import a playlist below in Library.").color(sub).size(12.0));
            });
        });
        ui.add_space(12.0);
        if playlist.tracks.is_empty() {
            ui.label(RichText::new("This playlist is empty.").color(sub));
            return;
        }
        ui.add(
            egui::TextEdit::singleline(&mut app.playlist_find)
                .hint_text("Filter songs in this playlist…")
                .desired_width(360.0),
        );
        ui.add_space(6.0);
        let find_lc = app.playlist_find.trim().to_lowercase();
        let pairs: Vec<(usize, Track)> = playlist.tracks.iter().enumerate()
            .filter(|(_, t)| find_lc.is_empty()
                || t.title.to_lowercase().contains(&find_lc)
                || t.artist.to_lowercase().contains(&find_lc))
            .map(|(i, t)| (i, t.clone()))
            .collect();
        if pairs.is_empty() {
            ui.label(RichText::new("No songs match the filter.").color(sub));
        }
        let filtered_tracks: Vec<Track> = pairs.iter().map(|(_, t)| t.clone()).collect();
        let mut to_remove: Option<usize> = None;
        for (orig_i, t) in &pairs {
            if track_row(app, ui, t, &filtered_tracks, true, false) {
                to_remove = Some(*orig_i);
            }
        }
        if let Some(i) = to_remove {
            if i < app.db.playlists[idx].tracks.len() {
                app.db.playlists[idx].tracks.remove(i);
                app.save();
            }
        }
    });
}

#[derive(Clone, Copy)]
enum ExportFmt { Json, M3u, Csv }

fn export_playlist_file(app: &mut WaveApp, idx: usize, fmt: ExportFmt) {
    let Some(pl) = app.db.playlists.get(idx).cloned() else { return };
    let (filter_name, ext, filter_ext) = match fmt {
        ExportFmt::Json => ("JSON", "json", "json"),
        ExportFmt::M3u => ("M3U8 playlist", "m3u8", "m3u8"),
        ExportFmt::Csv => ("CSV", "csv", "csv"),
    };
    let default_name = format!("{}.{}", store::sanitize(&pl.name.replace(' ', "_")), ext);
    let Some(path) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter(filter_name, &[filter_ext])
        .save_file()
    else { return };
    let content = match fmt {
        ExportFmt::Json => serde_json::to_string_pretty(&pl).unwrap_or_default(),
        ExportFmt::M3u => {
            let mut s = String::from("#EXTM3U\n#PLAYLIST:".to_string());
            s.push_str(&pl.name);
            s.push('\n');
            for t in &pl.tracks {
                s.push_str(&format!("#EXTINF:{},{} - {}\n", t.duration_secs, t.artist, t.title));
                if let Some(p) = &t.local_path {
                    s.push_str(&format!("{}\n", p.display()));
                } else if !t.id.is_empty() {
                    s.push_str(&format!("https://music.youtube.com/watch?v={}\n", t.id));
                } else {
                    s.push_str(&format!("{} - {}\n", t.artist, t.title));
                }
            }
            s
        }
        ExportFmt::Csv => {
            let mut s = String::from("title,artist,album,duration_secs,youtube_id,local_path\n");
            for t in &pl.tracks {
                let lp = t.local_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                s.push_str(&format!("{},{},{},{},{},{}\n",
                    csv_cell(&t.title), csv_cell(&t.artist), csv_cell(&t.album), t.duration_secs, t.id, csv_cell(&lp)));
            }
            s
        }
    };
    match std::fs::write(&path, content) {
        Ok(_) => app.toast(format!("Exported to {}", path.display())),
        Err(e) => app.toast(format!("Export failed: {}", e)),
    }
}

fn csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

// ---------------- Library ----------------

pub fn render_library(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    egui::ScrollArea::vertical().show(ui, |ui| {
        widgets::section_title(ui, "Your Library", "Everything lives on this device — no account needed. Sign-in to YouTube Music itself is not required to search or play.", Color32::WHITE, sub);

        // Liked
        egui::CollapsingHeader::new(RichText::new(format!("♥ Liked Songs ({})", app.db.liked.len())).color(Color32::WHITE).size(17.0).strong())
            .default_open(true)
            .show(ui, |ui| {
                if app.db.liked.is_empty() {
                    ui.label(RichText::new("Tap the heart on any song and it lands here.").color(sub));
                } else {
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("▶ Play all").color(accent)).clicked() {
                            let first = app.db.liked[0].clone();
                            let q = app.db.liked.clone();
                            app.play_track(first, Some(q));
                        }
                    });
                    let liked = app.db.liked.clone();
                    for t in &liked.clone() {
                        track_row(app, ui, t, &liked, false, false);
                    }
                }
            });
        ui.add_space(8.0);

        // Playlists
        egui::CollapsingHeader::new(RichText::new("Playlists").color(Color32::WHITE).size(17.0).strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut app.new_playlist_name).hint_text("New playlist name"));
                    if ui.button("Create").clicked() {
                        let name = app.new_playlist_name.trim().to_string();
                        if !name.is_empty() {
                            let idx = app.create_playlist(name, Vec::new());
                            app.new_playlist_name.clear();
                            app.page = Page::Playlist(idx);
                            return;
                        }
                    }
                });
                if app.db.playlists.is_empty() {
                    ui.label(RichText::new("No playlists yet. Create one, or import from Spotify / a file below.").color(sub));
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (i, pl) in app.db.playlists.clone().iter().enumerate() {
                            let mut card = ytm::ResultCard::default();
                            card.title = pl.name.clone();
                            card.subtitle = format!("{} songs", pl.tracks.len());
                            card.thumb = pl.tracks.first().map(|t| t.thumb.clone()).unwrap_or_default();
                            if card_tile(app, ui, &card, 150.0) {
                                app.page = Page::Playlist(i);
                            }
                        }
                    });
                }
            });
        ui.add_space(8.0);

        // Downloads
        egui::CollapsingHeader::new(RichText::new(format!("⬇ Downloads ({})", app.db.downloads.len())).color(Color32::WHITE).size(17.0).strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Folder: {}", store::download_dir(&app.db).display())).color(sub).size(12.0));
                if app.db.downloads.is_empty() {
                    ui.label(RichText::new("Songs you download with ⬇ play offline from here.").color(sub));
                } else {
                    let downloads: Vec<(String, std::path::PathBuf)> = app.db.downloads.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                    let downloads_snapshot = downloads.clone();
                    for (key, path) in downloads {
                        ui.horizontal(|ui| {
                            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("download").to_string();
                            ui.label(RichText::new(title).color(Color32::WHITE).size(14.0));
                            let size = path.metadata().map(|m| m.len()).unwrap_or(0);
                            ui.label(RichText::new(format!("{:.1} MB", size as f64 / 1_048_576.0)).color(sub).size(12.0));
                            if ui.button("▶ Play").clicked() {
                                let t = store::track_from_file(&path);
                                let mut q: Vec<Track> = downloads_snapshot.iter().map(|(_, p)| store::track_from_file(p)).collect();
                                if q.is_empty() { q.push(t.clone()); }
                                app.play_track(t, Some(q));
                            }
                            if ui.small_button("Delete").clicked() {
                                let _ = std::fs::remove_file(&path);
                                app.db.downloads.remove(&key);
                                app.save();
                                app.toast("Download deleted".into());
                            }
                        });
                    }
                }
            });
        ui.add_space(8.0);

        // Local files
        egui::CollapsingHeader::new(RichText::new(format!("Local files ({})", app.local_tracks.len())).color(Color32::WHITE).size(17.0).strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.label(RichText::new("Folders are scanned recursively for MP3 / M4A / FLAC / OGG / OPUS / WAV / WMA. You can also drop files onto the window.").color(sub).size(12.0));
                ui.horizontal(|ui| {
                    if ui.button("＋ Add folder…").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            if !app.db.settings.local_music_dirs.contains(&dir) {
                                app.db.settings.local_music_dirs.push(dir);
                                app.local_dirs_text = app.db.settings.local_music_dirs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
                                app.save();
                                app.scan_local();
                            }
                        }
                    }
                    if ui.button("Add files…").clicked() {
                        if let Some(paths) = rfd::FileDialog::new()
                            .add_filter("Audio", &["mp3", "m4a", "aac", "flac", "ogg", "opus", "wav", "wma"])
                            .pick_files()
                        {
                            for p in paths {
                                if let Some(parent) = p.parent() {
                                    let pb = parent.to_path_buf();
                                    if !app.db.settings.local_music_dirs.contains(&pb) {
                                        app.db.settings.local_music_dirs.push(pb);
                                    }
                                }
                            }
                            app.local_dirs_text = app.db.settings.local_music_dirs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
                            app.save();
                            app.scan_local();
                        }
                    }
                    if ui.button(if app.local_loading { "Scanning…" } else { "Rescan" }).clicked() { app.scan_local(); }
                });
                let mut dirs_text = app.local_dirs_text.clone();
                ui.add(egui::TextEdit::multiline(&mut dirs_text).desired_width(ui.available_width()).desired_rows(3).hint_text("One folder per line"));
                if ui.button("Apply folders").clicked() {
                    app.local_dirs_text = dirs_text.clone();
                    app.db.settings.local_music_dirs = dirs_text.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).map(std::path::PathBuf::from).collect();
                    app.save();
                    app.scan_local();
                }
                if app.local_loading {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Scanning…"); });
                }
                let locals = app.local_tracks.clone();
                for t in locals.iter().take(60) {
                    track_row(app, ui, t, &locals, false, false);
                }
                if locals.len() > 60 {
                    ui.label(RichText::new(format!("…and {} more in your folders", locals.len() - 60)).color(sub));
                }
                if locals.is_empty() && !app.local_loading {
                    ui.label(RichText::new("No local files found yet. Add a folder above, or drop files onto the app.").color(sub));
                }
            });
        ui.add_space(8.0);

        // History
        egui::CollapsingHeader::new(RichText::new("Recently played").color(Color32::WHITE).size(17.0).strong())
            .default_open(false)
            .show(ui, |ui| {
                if app.db.history.is_empty() {
                    ui.label(RichText::new("Nothing played yet.").color(sub));
                } else {
                    let mut seen = std::collections::HashSet::new();
                    let mut recent: Vec<Track> = Vec::new();
                    for ev in app.db.history.iter().rev() {
                        if seen.insert(ev.key.clone()) {
                            let id = ev.key.strip_prefix("yt:").unwrap_or("").to_string();
                            let mut t = Track::new_yt(id, ev.title.clone(), ev.artist.clone());
                            t.album = ev.album.clone();
                            t.thumb = ev.thumb.clone();
                            recent.push(t);
                            if recent.len() >= 25 { break; }
                        }
                    }
                    let q = recent.clone();
                    for t in &recent {
                        track_row(app, ui, t, &q, false, false);
                    }
                    if ui.button("Clear history").clicked() {
                        app.db.history.clear();
                        app.save();
                    }
                }
            });
        ui.add_space(8.0);

        // Import / export / together
        egui::CollapsingHeader::new(RichText::new("Import, export & Listen Together").color(Color32::WHITE).size(17.0).strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.label(RichText::new("Transfer from Spotify").color(Color32::WHITE).size(15.0).strong());
                ui.label(RichText::new("Paste a public Spotify playlist/album link. Each song is matched on YouTube Music and saved as a new playlist here.").color(sub).size(12.0));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut app.spotify_url).hint_text("https://open.spotify.com/playlist/…").desired_width(ui.available_width() - 180.0));
                    if ui.button(if app.spotify_loading { "Importing…" } else { "Import from Spotify" }).clicked() {
                        app.import_spotify();
                    }
                });
                if app.spotify_loading {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Matching songs on YouTube Music…"); });
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Import a playlist file (JSON / M3U8 / CSV)").color(Color32::WHITE).size(15.0).strong());
                if ui.button("Import file…").clicked() {
                    import_playlist_file(app);
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Listen Together").color(Color32::WHITE).size(15.0).strong());
                ui.label(RichText::new("Create a jam link from your current queue (or Liked Songs), send it to a friend — they paste it in Join and land on the same track at the same position. Each device streams its own audio, so timing is approximate (within a second or two).").color(sub).size(12.0));
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Create jam link").color(accent)).clicked() {
                        app.listen_code = make_jam_link(app);
                        ui.ctx().copy_text(app.listen_code.clone());
                        app.toast("Jam link copied to clipboard".into());
                    }
                });
                if !app.listen_code.is_empty() {
                    ui.add(egui::TextEdit::multiline(&mut app.listen_code).desired_width(ui.available_width()).desired_rows(3));
                    if ui.button("Copy jam link again").clicked() {
                        ui.ctx().copy_text(app.listen_code.clone());
                    }
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut app.join_code).hint_text("Paste a WAVE1 jam link…").desired_width(ui.available_width() - 120.0));
                    if ui.button("Join jam").clicked() {
                        join_jam_link(app);
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Tip: use your queue (open it with the ☰ button in the player bar) to choose exactly what the jam plays.").color(sub).size(12.0));
            });
    });
}

fn make_jam_link(app: &WaveApp) -> String {
    use rand::Rng;
    let code: String = rand::thread_rng().sample_iter(&rand::distributions::Alphanumeric).take(6).map(|b| (b as char).to_ascii_uppercase()).collect();
    let tracks: Vec<Track> = if !app.queue.is_empty() {
        app.queue.clone()
    } else if let Some(c) = &app.current {
        vec![c.clone()]
    } else {
        app.db.liked.iter().take(30).cloned().collect()
    };
    let start_idx = app.queue_index.unwrap_or(0).min(tracks.len().saturating_sub(1));
    let payload = serde_json::json!({
        "code": code,
        "pos": app.engine_pos,
        "index": start_idx,
        "tracks": tracks,
    });
    let raw = serde_json::to_string(&payload).unwrap_or_default();
    format!("WAVE1:{}:{}", code, B64.encode(raw.as_bytes()))
}

fn join_jam_link(app: &mut WaveApp) {
    let text = app.join_code.trim().to_string();
    let Some(b64part) = text.split(':').last() else {
        app.toast("That doesn't look like a Wave jam link".into());
        return;
    };
    let Ok(bytes) = B64.decode(b64part.trim()) else {
        app.toast("Could not decode that jam link".into());
        return;
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        app.toast("Jam link is corrupted".into());
        return;
    };
    let tracks: Vec<Track> = serde_json::from_value(v.get("tracks").cloned().unwrap_or(serde_json::Value::Null)).unwrap_or_default();
    if tracks.is_empty() {
        app.toast("Jam link has no songs".into());
        return;
    }
    let idx = v.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let pos = v.get("pos").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
    app.pending_seek = if pos > 1.0 { Some(pos) } else { None };
    let first = tracks.get(idx.min(tracks.len() - 1)).cloned().unwrap();
    app.toast(format!("Joined jam — {} songs queued", tracks.len()));
    app.play_track(first, Some(tracks));
}

fn import_playlist_file(app: &mut WaveApp) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Playlists", &["json", "m3u", "m3u8", "csv", "txt"])
        .pick_file()
    else { return };
    let Ok(text) = std::fs::read_to_string(&path) else {
        app.toast("Could not read that file".into());
        return;
    };
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut tracks: Vec<Track> = Vec::new();
    let mut name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported").to_string();
    match ext.as_str() {
        "json" => {
            if let Ok(pl) = serde_json::from_str::<Playlist>(&text) {
                name = pl.name.clone();
                tracks = pl.tracks;
            } else if let Ok(list) = serde_json::from_str::<Vec<Track>>(&text) {
                tracks = list;
            } else if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                // Spotify export format: tracks.items[].track.{name,artists}
                let mut found = Vec::new();
                fn walk(v: &serde_json::Value, out: &mut Vec<Track>) {
                    match v {
                        serde_json::Value::Object(m) => {
                            if let (Some(n), Some(a)) = (m.get("name").and_then(|x| x.as_str()), m.get("artists")) {
                                let artist = a.as_array().and_then(|x| x.first()).and_then(|x| x.get("name")).and_then(|x| x.as_str()).unwrap_or("");
                                out.push(Track::new_yt("", n.to_string(), artist.to_string()));
                            }
                            for x in m.values() { walk(x, out); }
                        }
                        serde_json::Value::Array(a) => for x in a { walk(x, out); },
                        _ => {}
                    }
                }
                walk(&v, &mut found);
                tracks = found;
            }
        }
        "csv" => {
            for line in text.lines().skip(1) {
                let cols: Vec<&str> = line.split(',').collect();
                if cols.len() >= 2 {
                    let title = cols[0].trim().trim_matches('"').to_string();
                    let artist = cols[1].trim().trim_matches('"').trim().to_string();
                    let id = cols.get(4).map(|s| s.trim().trim_matches('"').to_string()).unwrap_or_default();
                    if !title.is_empty() && title != "title" {
                        let mut t = Track::new_yt(id, title, artist);
                        if let Some(al) = cols.get(2) { t.album = al.trim().trim_matches('"').to_string(); }
                        tracks.push(t);
                    }
                }
            }
        }
        _ => {
            // M3U / TXT
            let mut pending: Option<(String, String)> = None;
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with("#EXTINF") {
                    let mut parts = line.splitn(2, ',');
                    let _ = parts.next();
                    let meta = parts.next().unwrap_or("");
                    let (a, t) = match meta.split_once(" - ") {
                        Some((a, t)) => (a.trim().to_string(), t.trim().to_string()),
                        None => (String::new(), meta.trim().to_string()),
                    };
                    pending = Some((t, a));
                } else if line.starts_with('#') || line.is_empty() {
                    continue;
                } else {
                    let (title, artist) = pending.take().unwrap_or_else(|| {
                        let stem = std::path::Path::new(line).file_stem().and_then(|s| s.to_str()).unwrap_or(line).to_string();
                        (stem, String::new())
                    });
                    if line.starts_with("http") {
                        let id = extract_yt_id(line);
                        let mut t = Track::new_yt(id, title, artist);
                        t.thumb = "https://i.ytimg.com/vi/".to_string() + &t.id.clone() + "/hqdefault.jpg";
                        tracks.push(t);
                    } else {
                        let p = std::path::PathBuf::from(line);
                        let mut t = if p.exists() { store::track_from_file(&p) } else {
                            Track { id: String::new(), title: title.clone(), artist: artist.clone(), album: String::new(), duration_secs: 0, thumb: String::new(), kind: TrackKind::Song, local_path: Some(p), artist_id: String::new(), browse_id: String::new(), explicit: false }
                        };
                        if t.title.is_empty() { t.title = title; }
                        tracks.push(t);
                    }
                }
            }
        }
    }
    if tracks.is_empty() {
        app.toast("No tracks found in that file".into());
        return;
    }
    let idx = app.create_playlist(name.clone(), tracks.clone());
    app.toast(format!("Imported {} tracks as “{}”", tracks.len(), name));
    app.page = Page::Playlist(idx);
}

fn extract_yt_id(url: &str) -> String {
    if let Some(pos) = url.find("v=") {
        let rest = &url[pos + 2..];
        return rest.split(|c: char| c == '&' || c == '?' || c == '#').next().unwrap_or("").to_string();
    }
    if let Some(pos) = url.find("youtu.be/") {
        let rest = &url[pos + 9..];
        return rest.split(|c: char| c == '&' || c == '?' || c == '/' || c == '#').next().unwrap_or("").to_string();
    }
    String::new()
}

// ---------------- Stats / Wrapped ----------------

pub fn render_stats(app: &mut WaveApp, ui: &mut egui::Ui) {
    use chrono::TimeZone as _;
    use chrono::Timelike as _;
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    egui::ScrollArea::vertical().show(ui, |ui| {
        widgets::section_title(ui, "Your Wrapped", "Listening stats, computed locally from your history on this device.", Color32::WHITE, sub);

        let total = app.db.total_listened_secs + app.accum_listen_secs as u64;
        let hours = total / 3600;
        let mins = (total % 3600) / 60;
        let events = app.db.history.clone();
        let completed = events.iter().filter(|e| e.completed).count();

        ui.horizontal(|ui| {
            stat_card(ui, "Listening time", &format!("{}h {}m", hours, mins), accent);
            stat_card(ui, "Songs played", &format!("{}", events.len()), accent);
            stat_card(ui, "Finished songs", &format!("{}", completed), accent);
            stat_card(ui, "Skips", &format!("{}", app.db.skips), accent);
        });
        ui.add_space(10.0);

        if events.is_empty() {
            ui.label(RichText::new("Play something and your stats will appear here — top tracks, top artists, your most active hours and a shareable Wrapped summary.").color(sub).size(14.0));
        } else {
            // top tracks
            let mut by_track: std::collections::HashMap<String, (String, String, u64, u64)> = std::collections::HashMap::new();
            let mut by_artist: std::collections::HashMap<String, (u64, u64)> = std::collections::HashMap::new();
            let mut by_hour = [0u64; 24];
            for ev in &events {
                let e = by_track.entry(ev.key.clone()).or_insert((ev.title.clone(), ev.artist.clone(), 0, 0));
                e.2 += 1;
                e.3 += ev.listened_secs;
                let a = by_artist.entry(ev.artist.clone()).or_insert((0, 0));
                a.0 += 1;
                a.1 += ev.listened_secs;
                if let Some(dt) = chrono::Local.timestamp_opt(ev.started_at, 0).single() {
                    by_hour[dt.hour() as usize] += ev.listened_secs.max(1);
                }
            }
            let mut tracks: Vec<_> = by_track.into_values().collect();
            tracks.sort_by_key(|x| std::cmp::Reverse(x.3));
            ui.label(RichText::new("Top tracks").color(Color32::WHITE).size(19.0).strong());
            let max_secs = tracks.first().map(|t| t.3).unwrap_or(1).max(1);
            for (title, artist, plays, secs) in tracks.iter().take(5) {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("{} — {}", title, artist)).color(Color32::WHITE).size(14.0));
                        ui.label(RichText::new(format!("{} plays • {}", plays, store::fmt_duration(*secs))).color(sub).size(12.0));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::progress_bar(ui, *secs as f32 / max_secs as f32, accent, 220.0);
                    });
                });
            }
            ui.add_space(10.0);

            let mut artists: Vec<_> = by_artist.into_iter().collect();
            artists.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
            ui.label(RichText::new("Top artists").color(Color32::WHITE).size(19.0).strong());
            let amax = artists.first().map(|a| a.1 .1).unwrap_or(1).max(1);
            for (name, (plays, secs)) in artists.iter().take(5) {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(name.clone()).color(Color32::WHITE).size(14.0));
                        ui.label(RichText::new(format!("{} plays • {}", plays, store::fmt_duration(*secs))).color(sub).size(12.0));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::progress_bar(ui, *secs as f32 / amax as f32, accent, 220.0);
                    });
                });
            }
            ui.add_space(10.0);

            ui.label(RichText::new("When you listen (by hour of day)").color(Color32::WHITE).size(19.0).strong());
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(720.0), 130.0), egui::Sense::hover());
            let max_h = by_hour.iter().max().copied().unwrap_or(1).max(1);
            let bw = rect.width() / 24.0;
            for h in 0..24 {
                let frac = by_hour[h] as f32 / max_h as f32;
                let bh = (frac * (rect.height() - 22.0)).max(2.0);
                let x = rect.left() + h as f32 * bw;
                let bar = egui::Rect::from_min_max(
                    egui::pos2(x + 2.0, rect.bottom() - 20.0 - bh),
                    egui::pos2(x + bw - 2.0, rect.bottom() - 20.0),
                );
                ui.painter().rect_filled(bar, 3.0, accent);
                if h % 3 == 0 {
                    ui.painter().text(
                        egui::pos2(x + bw / 2.0, rect.bottom() - 6.0),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", h),
                        FontId::proportional(10.0),
                        sub,
                    );
                }
            }
            ui.add_space(10.0);

            // wrapped summary (shareable text)
            let top_track = tracks.first().map(|t| format!("{} ({})", t.0, t.1)).unwrap_or_else(|| "—".into());
            let top_artist = artists.first().map(|a| a.0.clone()).unwrap_or_else(|| "—".into());
            let summary = format!(
                "My Wave Wrapped 🎧\n• Listened {}h {}m\n• {} plays ({} finished, {} skips)\n• Top track: {}\n• Top artist: {}\nMade with Wave Music — YouTube Music, without the browser.",
                hours, mins, events.len(), completed, app.db.skips, top_track, top_artist
            );
            ui.label(RichText::new("Shareable summary").color(Color32::WHITE).size(16.0).strong());
            ui.add(egui::TextEdit::multiline(&mut summary.clone()).desired_width(ui.available_width().min(640.0)).desired_rows(6));
            if ui.button("Copy Wrapped summary").clicked() {
                ui.ctx().copy_text(summary.clone());
                app.toast("Wrapped summary copied".into());
            }
            ui.add_space(8.0);
            if ui.button(RichText::new("Reset stats").color(Color32::LIGHT_RED)).clicked() {
                app.db.history.clear();
                app.db.total_listened_secs = 0;
                app.db.skips = 0;
                app.save();
                app.toast("Stats reset".into());
            }
        }
        let _ = accent;
    });
}

fn stat_card(ui: &mut egui::Ui, label: &str, value: &str, accent: Color32) {
    egui::Frame::default()
        .fill(Color32::from_white_alpha(14))
        .rounding(12.0)
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.label(RichText::new(value).color(accent).size(24.0).strong());
            ui.label(RichText::new(label).color(Color32::from_white_alpha(160)).size(12.0));
        });
}

// ---------------- Settings ----------------

pub fn render_settings(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let categories: [(&str, &str); 10] = [
        ("appearance", "Appearance"),
        ("playback", "Playback"),
        ("sound", "Sound & EQ"),
        ("lyrics", "Lyrics"),
        ("downloads", "Downloads"),
        ("connections", "Connections"),
        ("mini", "Mini player"),
        ("data", "Data & Backup"),
        ("shortcuts", "Shortcuts"),
        ("about", "About"),
    ];
    ui.horizontal(|ui| {
        // category rail (like ytm-rs Settings)
        ui.vertical(|ui| {
            ui.set_width(188.0);
            ui.label(RichText::new("Settings").color(Color32::WHITE).size(24.0).strong());
            ui.add_space(8.0);
            for (id, label) in categories {
                let selected = app.settings_category == id;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(186.0, 38.0), egui::Sense::click());
                if selected {
                    ui.painter().rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(36));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, egui::Rounding::same(10.0), Color32::from_white_alpha(14));
                }
                ui.painter().text(
                    egui::pos2(rect.left() + 14.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(15.0),
                    if selected { Color32::WHITE } else { widgets::accent([198, 198, 208]) },
                );
                if resp.clicked() {
                    app.settings_category = id.to_string();
                }
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Everything stays on this device unless you connect Discord / Last.fm / ListenBrainz yourself.").color(sub).size(11.5));
        });
        ui.add_space(14.0);

        // category content
        ui.allocate_ui_with_layout(ui.available_size(), Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("settings_content").show(ui, |ui| {
                match app.settings_category.as_str() {
                    "appearance" => {
                        ui.label(RichText::new("Appearance — themes").color(Color32::WHITE).size(18.0).strong());
                        ui.label(RichText::new("Presets inspired by the Better Lyrics community themes from ytm-rs. Custom themes you save appear here too.").color(sub).size(12.0));
                        let all_themes = crate::themes::Theme::all(&app.db.custom_themes.clone());
                        ui.horizontal_wrapped(|ui| {
                            for th in &all_themes {
                                let selected = app.theme.id == th.id;
                                let btn = egui::Button::new(
                                    egui::RichText::new(format!("{}  ·  {}", th.name, th.author))
                                        .color(if selected { Color32::BLACK } else { Color32::WHITE })
                                        .size(13.0),
                                )
                                .fill(if selected { widgets::accent(th.accent) } else { Color32::from_white_alpha(20) })
                                .rounding(egui::Rounding::same(10.0));
                                if ui.add(btn).on_hover_text(format!("Lyrics style: {:?}", th.lyric_style)).clicked() {
                                    app.db.settings.theme_id = th.id.clone();
                                    app.refresh_theme();
                                    app.apply_theme(ui.ctx());
                                    app.save();
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let mut acc_arr: [u8; 3] = app.db.settings.custom_accent.unwrap_or([accent.r(), accent.g(), accent.b()]);
                            if egui::color_picker::color_edit_button_srgb(ui, &mut acc_arr).changed() {
                                app.db.settings.custom_accent = Some(acc_arr);
                                app.theme.accent = acc_arr;
                                app.apply_theme(ui.ctx());
                            }
                            ui.label(RichText::new("Accent colour").color(sub).size(13.0));
                            if app.db.settings.custom_accent.is_some() {
                                if ui.button("Reset accent").clicked() {
                                    app.db.settings.custom_accent = None;
                                    app.refresh_theme();
                                    app.apply_theme(ui.ctx());
                                    app.save();
                                }
                            }
                            if ui.button("Save as custom theme…").clicked() {
                                let name = format!("My Theme {}", app.db.custom_themes.len() + 1);
                                let mut th = app.theme.clone();
                                th.id = format!("custom_{}", store::u64_now());
                                th.name = name;
                                th.author = "You".into();
                                if let Some(a) = app.db.settings.custom_accent { th.accent = a; }
                                app.db.custom_themes.push(th);
                                app.save();
                                app.toast("Custom theme saved".into());
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Visualizer:").color(sub).size(13.0));
                            for (val, lbl) in [("bars", "Bars"), ("wave", "Wave"), ("orb", "Orb")] {
                                if widgets::chip(ui, lbl, app.db.settings.visualizer_style == val, accent) {
                                    app.db.settings.visualizer_style = val.into();
                                    app.save();
                                }
                            }
                        });
                    }
                    "playback" => {
                        ui.label(RichText::new("Playback").color(Color32::WHITE).size(18.0).strong());
                        if ui.checkbox(&mut app.db.settings.crossfade, "Crossfade (fade out last 2.5s, fade in next track)").changed() {
                            app.sync_engine_fx(); app.save();
                        }
                        if ui.checkbox(&mut app.db.settings.gapless_preload, "Preload next song + autoplay related radio when the queue ends").changed() {
                            app.save();
                        }
                        if ui.checkbox(&mut app.db.settings.hide_explicit, "Hide explicit songs in lists, search and home").changed() {
                            app.save();
                        }
                        let mut spd = app.db.settings.speed;
                        let spd_resp = ui.add_sized([340.0, 24.0], egui::Slider::new(&mut spd, 0.5..=1.75).text("Speed (pitch follows tempo)"));
                        if spd_resp.changed() {
                            app.db.settings.speed = spd;
                            app.sync_engine_fx();
                        }
                        if spd_resp.drag_stopped() { app.save(); }
                        ui.add_space(6.0);
                        ui.label(RichText::new("Sleep timer").color(Color32::WHITE).size(15.0).strong());
                        ui.horizontal(|ui| {
                            for mins in [0u32, 15, 30, 45, 60] {
                                let lbl = if mins == 0 { "Off".to_string() } else { format!("{}m", mins) };
                                if ui.button(RichText::new(lbl).color(if app.db.settings.sleep_timer_mins == mins { accent } else { sub })).clicked() {
                                    app.db.settings.sleep_timer_mins = mins;
                                    app.sleep_deadline = if mins > 0 { Some(std::time::Instant::now() + std::time::Duration::from_secs(mins as u64 * 60)) } else { None };
                                    app.save();
                                }
                            }
                            if ui.button(RichText::new("End of track").color(if app.sleep_at_track_end { accent } else { sub })).clicked() {
                                app.sleep_at_track_end = !app.sleep_at_track_end;
                            }
                            if app.sleep_deadline.is_some() {
                                let remain = app.sleep_deadline.unwrap().duration_since(std::time::Instant::now());
                                ui.label(RichText::new(format!("{}:{:02} left", remain.as_secs() / 60, remain.as_secs() % 60)).color(accent).size(12.0));
                            }
                        });
                        ui.label(RichText::new("A–B loop points are set from the Now Playing view (Set A / Set B buttons).").color(sub).size(12.0));
                    }
                    "sound" => {
                        ui.label(RichText::new("Sound & EQ").color(Color32::WHITE).size(18.0).strong());
                        let mut vol = app.db.settings.volume;
                        if ui.add_sized([340.0, 24.0], egui::Slider::new(&mut vol, 0.0..=1.0).text("Volume")).changed() {
                            app.db.settings.volume = vol;
                            app.sync_engine_fx();
                        }
                        if ui.checkbox(&mut app.db.settings.loudness, "Loudness normalization (soft limiter + gentle boost)").changed() {
                            app.sync_engine_fx(); app.save();
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("Equalizer").color(Color32::WHITE).size(15.0).strong());
                        ui.horizontal_wrapped(|ui| {
                            for (name, vals) in crate::themes::eq_presets() {
                                let sel = app.db.settings.eq_preset == name;
                                if ui.button(RichText::new(name).color(if sel { accent } else { Color32::WHITE })).clicked() {
                                    app.db.settings.eq = vals.to_vec();
                                    app.db.settings.eq_preset = name.to_string();
                                    app.sync_engine_fx();
                                    app.save();
                                }
                            }
                        });
                        let labels = ["31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"];
                        for i in 0..10 {
                            let mut v = app.db.settings.eq.get(i).copied().unwrap_or(0.0);
                            if ui.add_sized([340.0, 24.0], egui::Slider::new(&mut v, -10.0..=10.0).text(labels[i])).changed() {
                                if app.db.settings.eq.len() < 10 {
                                    app.db.settings.eq.resize(10, 0.0);
                                }
                                app.db.settings.eq[i] = v;
                                app.db.settings.eq_preset = "Custom".into();
                                app.sync_engine_fx();
                            }
                            if ui.input(|inp| inp.key_released(egui::Key::Enter)) { app.save(); }
                        }
                        if ui.checkbox(&mut app.db.settings.prevent_clipping, "Prevent clipping (turn everything down by as much as the bands boost)").changed() {
                            app.sync_engine_fx(); app.save();
                        }
                        let mut rev = app.db.settings.reverb;
                        if ui.add_sized([340.0, 24.0], egui::Slider::new(&mut rev, 0.0..=1.0).text("Reverb (room → hall)")).changed() {
                            app.db.settings.reverb = rev;
                            app.sync_engine_fx();
                        }
                    }
                    "lyrics" => {
                        ui.label(RichText::new("Lyrics").color(Color32::WHITE).size(18.0).strong());
                        ui.label(RichText::new("Synced lyrics come from LRCLib (with local embedded lyrics first for your own files). Click any line in Now Playing to jump there.").color(sub).size(12.5));
                        ui.add_space(4.0);
                        if ui.checkbox(&mut app.db.settings.romanization, "Show romanization for non-Latin lyrics where the source provides it").changed() {
                            app.save();
                        }
                        if ui.checkbox(&mut app.db.settings.show_lyrics_translation, "Show English translation under non-Latin lines (fetched live)").changed() {
                            app.save();
                            if app.db.settings.show_lyrics_translation {
                                app.translations.clear();
                                app.maybe_fetch_translations();
                            }
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Timing offset (current song):").color(sub).size(13.0));
                            if ui.button("−0.5s").clicked() { app.lyric_offset -= 0.5; }
                            if ui.button("+0.5s").clicked() { app.lyric_offset += 0.5; }
                            if app.lyric_offset.abs() > 0.01 {
                                ui.label(RichText::new(format!("{:+.1}s", app.lyric_offset)).color(accent).size(12.0));
                            }
                            if ui.button("Reset").clicked() { app.lyric_offset = 0.0; }
                        });
                        ui.label(RichText::new("Load a .lrc file for the current song from the empty-lyrics view in Now Playing.").color(sub).size(12.0));
                    }
                    "downloads" => {
                        ui.label(RichText::new("Downloads").color(Color32::WHITE).size(18.0).strong());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(store::download_dir(&app.db).display().to_string()).color(sub).size(13.0));
                            if ui.button("Choose folder…").clicked() {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    app.db.settings.download_dir = dir.display().to_string();
                                    app.save();
                                    app.toast("Download folder updated".into());
                                }
                            }
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new("Streaming helper (yt-dlp)").color(Color32::WHITE).size(15.0).strong());
                        ui.label(RichText::new(format!("Status: {}", app.ytdlp_status)).color(sub).size(13.0));
                        ui.label(RichText::new("YouTube Music search works without it, but reliable playback/downloads use yt-dlp's signed stream resolver. Wave can download the official yt-dlp binary into its own app-data folder for you (one-time), or use a yt-dlp already on your PATH.").color(sub).size(12.0));
                        ui.horizontal(|ui| {
                            if ui.button("Download yt-dlp helper").clicked() { app.ensure_ytdlp(); }
                            if ui.button("Re-check").clicked() {
                                app.ytdlp_status = match ytm::find_ytdlp() {
                                    Some(p) => format!("Ready ({})", p.display()),
                                    None => "Not installed".to_string(),
                                };
                            }
                            if ui.checkbox(&mut app.db.settings.auto_ytdlp, "Auto-download helper on first failed stream").changed() { app.save(); }
                        });
                    }
                    "connections" => {
                        ui.label(RichText::new("Connections").color(Color32::WHITE).size(18.0).strong());
                        // --- Discord ---
                        ui.label(RichText::new("Discord").color(Color32::WHITE).size(15.0).strong());
                        ui.label(RichText::new("Show what you're playing on your Discord profile.").color(sub).size(12.5));
                        let disc_on = app.db.settings.discord_enabled;
                        let disc_connected = disc_on && app.discord.is_connected();
                        let status_text = if !disc_on {
                            "Presence is off."
                        } else if disc_connected {
                            "Connected — your profile shows the current song."
                        } else if app.db.settings.discord_client_id.trim().is_empty() {
                            "Not connected — enter your Discord app's Client ID below (Discord desktop must be running)."
                        } else {
                            "Not connected — check the Client ID, and that the Discord desktop app is running."
                        };
                        let status_col = if disc_connected { Color32::from_rgb(74, 222, 128) } else { sub };
                        ui.label(RichText::new(status_text).color(status_col).size(12.5));
                        let mut disc = app.db.settings.discord_enabled;
                        if ui.checkbox(&mut disc, "Discord Rich Presence").changed() {
                            app.db.settings.discord_enabled = disc;
                            app.save();
                            let cid = app.db.settings.discord_client_id.clone();
                            app.discord.set_enabled(disc, &cid);
                            app.last_discord_key_clear();
                            if disc { app.update_discord(true); }
                        }
                        let mut cid = app.db.settings.discord_client_id.clone();
                        let r = ui.add(egui::TextEdit::singleline(&mut cid).hint_text("Discord application client ID").desired_width(360.0));
                        if r.lost_focus() {
                            app.db.settings.discord_client_id = cid.trim().to_string();
                            app.save();
                            app.discord.set_enabled(app.db.settings.discord_enabled, &app.db.settings.discord_client_id.clone());
                            app.last_discord_key_clear();
                            app.update_discord(true);
                        }
                        ui.label(RichText::new("One-time setup (free, ~1 minute):").color(sub).size(12.0));
                        ui.label(RichText::new("1. Open discord.com/developers → New Application → name it “Wave Music”.").color(sub).size(12.0));
                        ui.label(RichText::new("2. Open OAuth2 in the left sidebar and copy the Client ID.").color(sub).size(12.0));
                        ui.label(RichText::new("3. Paste it above and press Enter. Optional: upload artwork named wave_logo under Rich Presence → Art Assets.").color(sub).size(12.0));
                        if ui.button("Send test presence (current song)").clicked() {
                            if app.current.is_some() {
                                app.update_discord(true);
                                app.toast("Presence sent — check your Discord profile".into());
                            } else {
                                app.toast("Play a song first, then send the test presence".into());
                            }
                        }
                        ui.add_space(10.0);
                        // --- Last.fm ---
                        ui.label(RichText::new("Last.fm").color(Color32::WHITE).size(15.0).strong());
                        ui.label(RichText::new("Scrobble what you play to your Last.fm profile.").color(sub).size(12.5));
                        let mut lfm = app.db.settings.lastfm_enabled;
                        if ui.checkbox(&mut lfm, "Scrobble to Last.fm (after 30s or a finished song)").changed() {
                            app.db.settings.lastfm_enabled = lfm;
                            app.save();
                        }
                        for (label, field) in [
                            ("Username", "u"), ("API key", "k"), ("Shared secret", "s"),
                        ] {
                            let mut val = match field {
                                "u" => app.db.settings.lastfm_username.clone(),
                                "k" => app.db.settings.lastfm_api_key.clone(),
                                _ => app.db.settings.lastfm_shared_secret.clone(),
                            };
                            let rr = ui.add(egui::TextEdit::singleline(&mut val).hint_text(label).desired_width(360.0));
                            if rr.lost_focus() {
                                match field {
                                    "u" => app.db.settings.lastfm_username = val.trim().to_string(),
                                    "k" => app.db.settings.lastfm_api_key = val.trim().to_string(),
                                    _ => app.db.settings.lastfm_shared_secret = val.trim().to_string(),
                                }
                                app.save();
                                app.toast(format!("Last.fm {} saved", label));
                            }
                        }
                        if ui.button("Test scrobble (current song)").clicked() {
                            if let Some(t) = app.current.clone() {
                                let (u, k, s) = (app.db.settings.lastfm_username.clone(), app.db.settings.lastfm_api_key.clone(), app.db.settings.lastfm_shared_secret.clone());
                                let tx = app.msg_tx.clone();
                                let ts = store::u64_now();
                                app.toast("Testing Last.fm…".into());
                                std::thread::spawn(move || {
                                    let r = ytm::lastfm_scrobble(&u, &k, &s, &t, ts)
                                        .map_err(|e| format!("Last.fm: {}", e));
                                    let _ = tx.send(crate::Msg::ScrobbleDone(r));
                                });
                            } else {
                                app.toast("Play a song first, then test the scrobble".into());
                            }
                        }
                        ui.add_space(10.0);
                        // --- ListenBrainz ---
                        ui.label(RichText::new("ListenBrainz").color(Color32::WHITE).size(15.0).strong());
                        ui.label(RichText::new("Send listens to ListenBrainz (token from listenbrainz.org/settings).").color(sub).size(12.5));
                        let mut lb = app.db.settings.listenbrainz_enabled;
                        if ui.checkbox(&mut lb, "Send listens to ListenBrainz (after 30s or a finished song)").changed() {
                            app.db.settings.listenbrainz_enabled = lb;
                            app.save();
                        }
                        let mut tok = app.db.settings.listenbrainz_token.clone();
                        let rr = ui.add(egui::TextEdit::singleline(&mut tok).hint_text("ListenBrainz token").desired_width(360.0));
                        if rr.lost_focus() {
                            app.db.settings.listenbrainz_token = tok.trim().to_string();
                            app.save();
                            app.toast("ListenBrainz token saved".into());
                        }
                        if ui.button("Test ListenBrainz scrobble (current song)").clicked() {
                            if let Some(t) = app.current.clone() {
                                let token = app.db.settings.listenbrainz_token.clone();
                                let tx = app.msg_tx.clone();
                                let ts = store::u64_now();
                                app.toast("Testing ListenBrainz…".into());
                                std::thread::spawn(move || {
                                    let r = ytm::listenbrainz_scrobble(&token, &t, ts)
                                        .map_err(|e| format!("ListenBrainz: {}", e));
                                    let _ = tx.send(crate::Msg::ScrobbleDone(r));
                                });
                            } else {
                                app.toast("Play a song first, then test the scrobble".into());
                            }
                        }
                        ui.add_space(10.0);
                        // --- Spotify transfer ---
                        ui.label(RichText::new("Transfer from Spotify").color(Color32::WHITE).size(15.0).strong());
                        ui.label(RichText::new("Paste a public Spotify playlist, album or track link — songs are matched on YouTube Music into a new playlist.").color(sub).size(12.5));
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut app.spotify_url).hint_text("https://open.spotify.com/playlist/…").desired_width(420.0));
                            if ui.button(if app.spotify_loading { "Importing…" } else { "Import from Spotify" }).clicked() {
                                app.import_spotify();
                            }
                        });
                        if app.spotify_loading {
                            ui.horizontal(|ui| { ui.spinner(); ui.label("Matching songs on YouTube Music…"); });
                        }
                    }
                    "mini" => {
                        ui.label(RichText::new("Mini player").color(Color32::WHITE).size(18.0).strong());
                        let mut mini = app.db.settings.mini_player;
                        if ui.checkbox(&mut mini, "Compact mini-player window").changed() {
                            app.db.settings.mini_player = mini;
                            app.save();
                            if mini {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(460.0, 190.0)));
                            } else {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1320.0, 840.0)));
                            }
                        }
                        ui.label(RichText::new("Toggle it anytime from the picture-in-picture button in the player bar.").color(sub).size(12.0));
                    }
                    "data" => {
                        ui.label(RichText::new("Data & Backup").color(Color32::WHITE).size(18.0).strong());
                        ui.horizontal(|ui| {
                            if ui.button("Export library backup (JSON)…").clicked() {
                                if let Some(path) = rfd::FileDialog::new().set_file_name("wave-backup.json").add_filter("JSON", &["json"]).save_file() {
                                    let raw = serde_json::to_string_pretty(&app.db).unwrap_or_default();
                                    match std::fs::write(&path, raw) {
                                        Ok(_) => app.toast("Backup saved".into()),
                                        Err(e) => app.toast(format!("Backup failed: {}", e)),
                                    }
                                }
                            }
                            if ui.button("Import library backup…").clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                                    if let Ok(text) = std::fs::read_to_string(&path) {
                                        if let Ok(db2) = serde_json::from_str::<crate::models::Db>(&text) {
                                            app.db = db2;
                                            app.refresh_theme();
                                            app.apply_theme(ui.ctx());
                                            app.sync_engine_fx();
                                            app.save();
                                            app.scan_local();
                                            app.toast("Library backup imported".into());
                                        } else {
                                            app.toast("That file is not a Wave library backup".into());
                                        }
                                    }
                                }
                            }
                            if ui.button("Open app data folder").clicked() {
                                let _ = open::that(store::data_dir());
                            }
                        });
                    }
                    "shortcuts" => {
                        ui.label(RichText::new("Keyboard shortcuts").color(Color32::WHITE).size(18.0).strong());
                        for (keys, what) in [
                            ("Space", "Play / pause"),
                            ("Ctrl+→", "Next song"),
                            ("Ctrl+←", "Previous song (or restart song)"),
                            ("Ctrl+↑ / Ctrl+↓", "Volume up / down"),
                            ("L", "Now Playing / lyrics"),
                            ("Esc", "Back from Now Playing"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(keys).color(Color32::WHITE).size(14.0).strong());
                                ui.label(RichText::new(format!("— {}", what)).color(sub).size(14.0));
                            });
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("Drop audio files (MP3 / FLAC / M4A / OGG / OPUS / WAV) onto the window to play them.").color(sub).size(12.5));
                    }
                    _ => {
                        ui.label(RichText::new("About Wave Music").color(Color32::WHITE).size(18.0).strong());
                        ui.label(RichText::new(format!("Wave Music v{} — a native Rust/egui YouTube Music player inspired by ytm-rs, with local-file playback, downloads, word-synced LRCLib lyrics, themes, 10-band EQ/reverb/visualizer, sleep timer, A–B loops, Smart Shuffle, podcasts & video search, Spotify/file import, Listen Together links, Discord presence, Last.fm + ListenBrainz scrobbling and local Wrapped stats.", env!("CARGO_PKG_VERSION"))).color(sub).size(13.0));
                        ui.label(RichText::new("Unofficial client — not affiliated with YouTube. Playback uses public stream resolving (yt-dlp helper / Innertube) and may be affected by YouTube changes. Synced lyrics from LRCLib.").color(sub).size(12.0));
                        ui.horizontal(|ui| {
                            if ui.button("Open YouTube Music").clicked() { let _ = open::that("https://music.youtube.com"); }
                            if ui.button("LRCLib").clicked() { let _ = open::that("https://lrclib.net"); }
                            if ui.button("yt-dlp on GitHub").clicked() { let _ = open::that("https://github.com/yt-dlp/yt-dlp"); }
                            if ui.button("ytm-rs (inspiration)").clicked() { let _ = open::that("https://grapedjuice.github.io/ytm-rs/"); }
                        });
                        ui.add_space(10.0);
                        ui.label(RichText::new("Updates").color(Color32::WHITE).size(15.0).strong());
                        ui.label(RichText::new("Wave Music checks GitHub Releases (soleki/wave-music) at startup. Download a new version here, then restart to install it.").color(sub).size(12.5));
                        let upd = app.update_available.clone();
                        if app.update_checking {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Checking GitHub for updates…").color(sub).size(13.0));
                            });
                        } else if let Some((tag, _url)) = &upd {
                            ui.label(RichText::new(format!("Wave Music {} is available.", tag)).color(accent).size(13.5).strong());
                            if let Some(f) = app.update_progress {
                                ui.label(RichText::new(format!("Downloading update… {:.0}%", f * 100.0)).color(sub).size(13.0));
                                widgets::progress_bar(ui, f, accent, 320.0);
                            } else if app.update_downloaded.is_some() {
                                if ui.add(egui::Button::new(RichText::new("Restart to update").color(Color32::BLACK).strong())
                                    .fill(accent)
                                    .rounding(egui::Rounding::same(10.0)))
                                    .clicked()
                                {
                                    app.restart_to_update(ui.ctx());
                                }
                            } else if ui.button("Download update").clicked() {
                                app.download_update();
                            }
                        } else {
                            ui.horizontal(|ui| {
                                if ui.button("Check for updates").clicked() {
                                    app.check_for_updates(true);
                                }
                                ui.label(RichText::new(format!("Current version v{}", env!("CARGO_PKG_VERSION"))).color(sub).size(12.5));
                            });
                        }
                    }
                }
            });
        });
    });
}


impl WaveApp {
    pub fn last_discord_key_clear(&mut self) {
        // force next discord update
        self.discord_force();
    }
    fn discord_force(&mut self) {
        // last_discord_key is private to main module; this helper lives in pages but same crate:
        // we cannot touch private field from here, so update_discord(force=true) is the mechanism.
        self.update_discord(true);
    }
}
