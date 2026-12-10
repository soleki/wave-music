use crate::{audio, store, themes::LyricStyle, widgets, Page, WaveApp};
use egui::{Align, Color32, FontId, Layout, RichText};
use crate::models::RepeatMode;

pub fn render(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let Some(track) = app.current.clone() else {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(RichText::new("Nothing is playing yet").color(Color32::WHITE).size(28.0).strong());
            ui.label(RichText::new("Pick a song from Home or Search — lyrics will show up here, word by word.").color(sub).size(15.0));
            ui.add_space(16.0);
            if ui.button("Browse Home").clicked() { app.page = Page::Home; }
        });
        return;
    };

    // blurred warped cover as background
    let bg_rect = ui.available_rect_before_wrap();
    if let Some(tex) = app.texture_for_track(ui.ctx(), &track) {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        // oversized image, low alpha: cheap "warp" backdrop like Kawarp themes
        let big = bg_rect.expand(60.0);
        ui.painter().with_clip_rect(bg_rect).image(tex.id(), big, uv, Color32::from_white_alpha(64));
    }
    ui.painter().rect_filled(bg_rect, 0.0, Color32::from_black_alpha(178));

    ui.horizontal(|ui| {
        // ---------- left column ----------
        ui.vertical(|ui| {
            ui.set_width(360.0);
            if let Some(tex) = app.texture_for_track(ui.ctx(), &track) {
                let w = 324.0f32;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, w), egui::Sense::click());
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                // soft shadow + rounded border (drawn under/over the image)
                let shadow = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 4.0, rect.top() + 10.0),
                    egui::pos2(rect.right() + 4.0, rect.bottom() + 10.0),
                );
                ui.painter().rect_filled(shadow, 18.0, Color32::from_black_alpha(120));
                ui.painter().with_clip_rect(rect.expand(1.0)).image(tex.id(), rect, uv, Color32::WHITE);
                ui.painter().rect_stroke(rect, 16.0, egui::Stroke::new(1.0, Color32::from_white_alpha(52)));
                resp.clone().on_hover_text("Open on YouTube Music");
                if resp.clicked() && !track.id.is_empty() {
                    let _ = open::that(format!("https://music.youtube.com/watch?v={}", track.id));
                }
                let _ = viz_level(app);
            } else {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(324.0, 324.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 16.0, widgets::accent(app.theme.panel2));
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "♪", FontId::proportional(90.0), accent);
            }
            ui.add_space(12.0);
            ui.label(RichText::new(track.title.clone()).color(Color32::WHITE).size(27.0).strong());
            ui.horizontal(|ui| {
                if !track.artist_id.is_empty() {
                    if ui.button(RichText::new(track.display_artist()).color(sub).size(16.0)).clicked() {
                        let id = track.artist_id.clone();
                        app.open_browse(&id, true);
                    }
                } else {
                    ui.label(RichText::new(track.display_artist()).color(sub).size(16.0));
                }
                if !track.album.is_empty() {
                    ui.label(RichText::new(format!("• {}", track.album)).color(sub).size(14.0));
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let liked = app.db.is_liked(&track);
                if ui.button(if liked { "♥ Liked" } else { "♡ Like" }).clicked() { app.toggle_like(&track); }
                let dl_frac = app.download_progress.get(&track.key()).copied();
                if let Some(f) = dl_frac {
                    ui.label(RichText::new(format!("Downloading {:.0}%", f * 100.0)).color(accent));
                } else if app.db.downloads.contains_key(&track.key()) {
                    ui.label(RichText::new("Downloaded ✓").color(accent).size(13.0));
                } else if !track.id.is_empty() {
                    if ui.button("⬇ Download").clicked() { app.start_download(track.clone()); }
                }
                if ui.button("＋ Queue").clicked() { app.add_to_queue(track.clone(), false); }
                if ui.button("Radio").clicked() {
                    let tx = app.msg_tx.clone();
                    let seed = track.clone();
                    app.toast("Starting radio…".into());
                    std::thread::spawn(move || {
                        let q = format!("{} {} radio", seed.artist, seed.title);
                        let mut tracks = Vec::new();
                        if let Ok(r) = crate::ytm::search(&q) {
                            tracks = r.tracks.into_iter().filter(|t| t.key() != seed.key()).take(15).collect();
                        }
                        let _ = tx.send(crate::Msg::RadioDone(tracks));
                    });
                }
                if !track.id.is_empty() {
                    if ui.button("Open in YouTube ↗").clicked() {
                        let _ = open::that(format!("https://music.youtube.com/watch?v={}", track.id));
                    }
                }
            });

            ui.add_space(10.0);
            draw_visualizer(app, ui);
            ui.add_space(8.0);

            // progress
            let dur = app.engine_dur.max(0.001);
            let mut pos = if app.scrubbing { app.scrub_pos } else { app.engine_pos };
            if widgets::seek_bar(ui, &mut pos, dur, accent) {
                app.scrubbing = false;
                if let Some(e) = &app.engine { e.seek(pos); }
            } else if pos != app.engine_pos {
                app.scrubbing = true;
                app.scrub_pos = pos;
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(store::fmt_duration_f(pos)).color(sub).size(12.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(store::fmt_duration_f(dur)).color(sub).size(12.0));
                });
            });

            // transport
            ui.horizontal(|ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(24.0);
                    if widgets::icon_click(ui, 38.0, "Shuffle (click again for Smart shuffle)", |p, r| {
                        let col = if app.smart_shuffle { widgets::accent(app.theme.accent2) } else if app.shuffle { accent } else { sub };
                        widgets::draw_shuffle(p, r, col);
                    }) { app.cycle_shuffle(); }
                    if widgets::icon_click(ui, 44.0, "Previous", |p, r| widgets::draw_skip(p, r, false, Color32::WHITE)) { app.prev_track(); }
                    let playing = app.engine_state == audio::PlayState::Playing || app.pending_play_key.is_some();
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(58.0, 58.0), egui::Sense::click());
                    ui.painter().circle_filled(rect.center(), 28.0, accent);
                    if app.pending_play_key.is_some() {
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "…", FontId::proportional(24.0), Color32::BLACK);
                    } else {
                        widgets::draw_play_pause(ui.painter(), rect, playing, Color32::BLACK);
                    }
                    if resp.clicked() { app.toggle_play_pause(); }
                    if widgets::icon_click(ui, 44.0, "Next", |p, r| widgets::draw_skip(p, r, true, Color32::WHITE)) { app.next_track(true); }
                    if widgets::icon_click(ui, 38.0, "Repeat", |p, r| {
                        widgets::draw_repeat(p, r, if app.repeat != RepeatMode::Off { accent } else { sub }, app.repeat == RepeatMode::One);
                    }) {
                        app.repeat = match app.repeat { RepeatMode::Off => RepeatMode::All, RepeatMode::All => RepeatMode::One, RepeatMode::One => RepeatMode::Off };
                    }
                });
            });

            // FX mini row: A-B loop, sleep, speed
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (a_lbl, a_on) = match app.ab_a { Some(v) => (format!("A {:.0}s", v), true), None => ("Set A loop".to_string(), false) };
                if ui.button(RichText::new(a_lbl).color(if a_on { accent } else { sub })).clicked() {
                    app.ab_a = Some(app.engine_pos);
                    if let (Some(a), Some(b)) = (app.ab_a, app.ab_b) {
                        if let Some(e) = &app.engine { e.set_ab_loop(Some((a.min(b), a.max(b)))); }
                    }
                    app.toast("Loop point A set — set B to loop a section".into());
                }
                let (b_lbl, b_on) = match app.ab_b { Some(v) => (format!("B {:.0}s", v), true), None => ("Set B loop".to_string(), false) };
                if ui.button(RichText::new(b_lbl).color(if b_on { accent } else { sub })).clicked() {
                    app.ab_b = Some(app.engine_pos);
                    if let (Some(a), Some(b)) = (app.ab_a, app.ab_b) {
                        if let Some(e) = &app.engine { e.set_ab_loop(Some((a.min(b), a.max(b)))); }
                        app.toast("A–B loop on. Click ✕ to clear.".into());
                    }
                }
                if app.ab_a.is_some() || app.ab_b.is_some() {
                    if ui.button("✕ loop").clicked() {
                        app.ab_a = None; app.ab_b = None;
                        if let Some(e) = &app.engine { e.set_ab_loop(None); }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Sleep:").color(sub).size(13.0));
                for mins in [0u32, 15, 30, 45, 60] {
                    let lbl = if mins == 0 { "Off" } else { &format!("{}m", mins) };
                    let sel = app.db.settings.sleep_timer_mins == mins && app.sleep_deadline.is_some() || (mins == 0 && app.sleep_deadline.is_none());
                    let _ = sel;
                    if ui.button(RichText::new(lbl.to_string()).color(if app.db.settings.sleep_timer_mins == mins { accent } else { sub })).clicked() {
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
        });

        // ---------- lyrics column ----------
        ui.separator();
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Lyrics").color(Color32::WHITE).size(18.0).strong());
                if app.lyrics_loading {
                    ui.spinner();
                    ui.label(RichText::new("Finding synced lyrics…").color(sub).size(12.0));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut off = app.lyric_offset;
                    if ui.button("−0.5s").clicked() { off -= 0.5; app.lyric_offset = off; }
                    if ui.button("+0.5s").clicked() { off += 0.5; app.lyric_offset = off; }
                    if off.abs() > 0.01 {
                        ui.label(RichText::new(format!("{:+.1}s", off)).color(accent).size(12.0));
                    }
                    if ui.button(RichText::new("Follow").color(if app.follow_lyrics { accent } else { sub })).clicked() {
                        app.follow_lyrics = !app.follow_lyrics;
                        app.last_scrolled_line = -1;
                    }
                    let nonlatin = app.lyrics.iter().any(|l| crate::ytm::has_non_latin(&l.text));
                    if nonlatin {
                        if ui.button(RichText::new("文A Translation").color(if app.db.settings.show_lyrics_translation { accent } else { sub })).clicked() {
                            app.db.settings.show_lyrics_translation = !app.db.settings.show_lyrics_translation;
                            app.save();
                            if app.db.settings.show_lyrics_translation { app.translations.clear(); app.maybe_fetch_translations(); }
                        }
                        if ui.button(RichText::new("あa Romaji*").color(if app.db.settings.romanization { accent } else { sub })).on_hover_text("*Romanization source depends on the lyrics provider; translation is fetched live").clicked() {
                            app.db.settings.romanization = !app.db.settings.romanization;
                            app.save();
                        }
                    }
                });
            });
            ui.add_space(4.0);
            render_lyrics(app, ui);
        });
    });

    if app.pending_play_key.is_some() {
        ui.label(RichText::new(format!("Preparing audio… {} {:.0}%", app.resolve_phase, app.resolve_frac * 100.0)).color(accent).size(13.0));
    }
}

fn viz_level(app: &WaveApp) -> f32 {
    if let Some(e) = &app.engine {
        if let Ok(buf) = e.spectrum.lock() {
            if buf.is_empty() { return 0.0; }
            let n = buf.len().min(512);
            let sum: f32 = buf.iter().skip(buf.len() - n).map(|v| v.abs()).sum();
            return (sum / n as f32 * 3.0).clamp(0.0, 1.0);
        }
    }
    0.0
}

fn draw_visualizer(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let accent2 = widgets::accent(app.theme.accent2);
    let style = app.db.settings.visualizer_style.clone();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(340.0), 72.0), egui::Sense::hover());
    let bands_target = 36usize;
    let bands = if let Some(e) = &app.engine {
        if let Ok(buf) = e.spectrum.lock() {
            audio::spectrum_bands(&buf, bands_target)
        } else { vec![0.0; bands_target] }
    } else { vec![0.0; bands_target] };
    if app.viz_smooth.len() != bands_target {
        app.viz_smooth = vec![0.0; bands_target];
    }
    for i in 0..bands_target {
        let target = bands.get(i).copied().unwrap_or(0.0);
        let cur = app.viz_smooth[i];
        app.viz_smooth[i] = cur + (target - cur) * 0.35;
    }
    let painter = ui.painter();
    match style.as_str() {
        "wave" => {
            let mut pts = Vec::new();
            for (i, v) in app.viz_smooth.iter().enumerate() {
                let x = rect.left() + rect.width() * (i as f32 / (bands_target.max(1) - 1) as f32);
                let y = rect.center().y - (v - 0.25) * rect.height() * 0.9;
                pts.push(egui::pos2(x, y));
            }
            if pts.len() > 1 {
                for (w, col) in [(4.0f32, accent.gamma_multiply(0.35)), (2.0f32, accent)] {
                    for pair in pts.windows(2) {
                        painter.line_segment([pair[0], pair[1]], egui::Stroke::new(w, col));
                    }
                }
                let _ = accent2;
            }
        }
        "orb" => {
            let lvl = app.viz_smooth.iter().sum::<f32>() / bands_target.max(1) as f32;
            let c = rect.center();
            for (i, frac) in [0.95f32, 0.7, 0.45].iter().enumerate() {
                let r = (rect.height() * 0.42 * frac) * (0.85 + lvl * 0.5);
                let col = if i == 1 { accent2 } else { accent };
                painter.circle_stroke(c, r, egui::Stroke::new(2.5 - i as f32 * 0.5, col.gamma_multiply(0.8)));
            }
            painter.circle_filled(c, 5.0 + lvl * 12.0, accent);
        }
        _ => {
            // bars
            let bw = rect.width() / bands_target.max(1) as f32;
            for (i, v) in app.viz_smooth.iter().enumerate() {
                let h = (v.clamp(0.02, 1.0)) * (rect.height() - 4.0);
                let x = rect.left() + i as f32 * bw;
                let bar = egui::Rect::from_min_max(
                    egui::pos2(x + bw * 0.18, rect.bottom() - h),
                    egui::pos2(x + bw * 0.82, rect.bottom()),
                );
                let t = i as f32 / bands_target.max(1) as f32;
                let col = lerp_color(accent, accent2, t);
                painter.rect_filled(bar, bw * 0.22, col);
            }
        }
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

fn render_lyrics(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    if app.lyrics_loading && app.lyrics.is_empty() {
        ui.spinner();
        ui.label("Loading lyrics…");
        return;
    }
    if app.lyrics.is_empty() {
        ui.vertical(|ui| {
            ui.label(RichText::new("No synced lyrics found for this track.").color(sub).size(15.0));
            if let Some(e) = &app.lyrics_error {
                ui.label(RichText::new(e.clone()).color(sub).size(12.0));
            }
            ui.label(RichText::new("Lyrics come from LRCLib (the same open library many players use). Local files with embedded lyrics work too.").color(sub).size(12.0));
            if ui.button("Retry").clicked() {
                if let Some(t) = app.current.clone() { app.fetch_lyrics_for(&t); }
            }
            if ui.button("Load .lrc file…").clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("Lyrics", &["lrc", "txt"]).pick_file() {
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        let mut lines = crate::ytm::parse_lrc(&text);
                        if lines.is_empty() {
                            lines = text.lines().enumerate().map(|(i, l)| crate::ytm::LyricLine { time: i as f32 * 4.0, text: l.to_string() }).collect();
                        }
                        app.lyrics = lines;
                        app.lyrics_error = None;
                        app.lyrics_loading = false;
                    }
                }
            }
        });
        return;
    }

    let pos = (app.engine_pos + app.lyric_offset).max(0.0);
    let style = app.theme.lyric_style;
    let (base_size, cur_size) = match style {
        LyricStyle::Apple => (26.0, 42.0),
        LyricStyle::Glow => (24.0, 34.0),
        LyricStyle::Spotlight => (22.0, 32.0),
        LyricStyle::Minimal => (18.0, 22.0),
        _ => (23.0, 30.0),
    };
    let current_idx = app.lyrics.iter().rposition(|l| l.time <= pos);

    let mut seek_to: Option<f32> = None;
    let mut scroll_target: Option<usize> = None;
    egui::ScrollArea::vertical()
        .id_salt("lyrics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(36.0);
            if style == LyricStyle::Minimal {
                ui.vertical_centered(|ui| {
                    render_lyric_lines(app, ui, style, base_size, cur_size, current_idx, pos, accent, sub, &mut seek_to, &mut scroll_target);
                });
            } else {
                render_lyric_lines(app, ui, style, base_size, cur_size, current_idx, pos, accent, sub, &mut seek_to, &mut scroll_target);
            }
        });
    if let (Some(t), _) = (seek_to, ()) {
        if let Some(e) = &app.engine { e.seek(t); }
    }
    if app.follow_lyrics {
        if let Some(idx) = current_idx {
            if idx as i32 != app.last_scrolled_line {
                app.last_scrolled_line = idx as i32;
                // scroll handled during render via scroll_to_cursor when line rendered
            }
            let _ = scroll_target;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_lyric_lines(
    app: &mut WaveApp,
    ui: &mut egui::Ui,
    style: LyricStyle,
    base_size: f32,
    cur_size: f32,
    current_idx: Option<usize>,
    pos: f32,
    accent: Color32,
    sub: Color32,
    seek_to: &mut Option<f32>,
    scroll_target: &mut Option<usize>,
) {
    let follow = app.follow_lyrics;
    for (i, line) in app.lyrics.iter().enumerate() {
        let is_cur = Some(i) == current_idx;
        let is_past = current_idx.map(|c| i < c).unwrap_or(false);
        let size = if is_cur { cur_size } else { base_size };
        let text_col = if is_cur {
            Color32::WHITE
        } else if is_past {
            match style {
                LyricStyle::Spotlight => Color32::from_white_alpha(46),
                LyricStyle::Apple => Color32::from_white_alpha(70),
                _ => sub.gamma_multiply(0.45),
            }
        } else {
            match style {
                LyricStyle::Spotlight => Color32::from_white_alpha(80),
                LyricStyle::Apple => Color32::from_white_alpha(105),
                _ => sub.gamma_multiply(0.62),
            }
        };

        let line_start = line.time;
        let line_end = app.lyrics.get(i + 1).map(|l| l.time).unwrap_or(line_start + 5.0);
        let frac = if is_cur && line_end > line_start {
            ((pos - line_start) / (line_end - line_start)).clamp(0.0, 1.0)
        } else if is_past { 1.0 } else { 0.0 };

        let resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size * 0.22;
            let words: Vec<&str> = line.text.split_whitespace().collect();
            if words.is_empty() {
                ui.add_space(size * 0.7);
                return;
            }
            let total_chars: usize = words.iter().map(|w| w.chars().count() + 1).sum::<usize>().max(1);
            let mut acc = 0usize;
            for w in &words {
                let wlen = w.chars().count() + 1;
                let wfrac = ((frac * total_chars as f32) - acc as f32) / wlen as f32;
                let col = match style {
                    LyricStyle::Karaoke | LyricStyle::Classic | LyricStyle::Burn => {
                        if wfrac >= 1.0 { accent } else if wfrac > 0.0 { lerp_color(text_col, accent, wfrac) } else { text_col }
                    }
                    LyricStyle::Glow => {
                        if wfrac >= 1.0 { accent } else { text_col }
                    }
                    _ => text_col,
                };
                let rich = if is_cur {
                    RichText::new(*w).color(col).size(size).strong()
                } else {
                    RichText::new(*w).color(col).size(size)
                };
                let lbl = ui.label(rich);
                if style == LyricStyle::Glow && is_cur && wfrac > 0.0 {
                    // glow: repaint soft copies behind is approximated by accent text above
                }
                if style == LyricStyle::Burn && is_cur && wfrac > 0.0 && wfrac < 1.0 {
                    let r = lbl.rect;
                    let lw = r.width() * wfrac;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(egui::pos2(r.left(), r.bottom() - 3.0), egui::vec2(lw, 3.0)),
                        1.5, accent,
                    );
                }
                acc += wlen;
            }
        });

        // translation under line
        if app.db.settings.show_lyrics_translation && crate::ytm::has_non_latin(&line.text) {
            if let Some(tr) = app.translations.get(i) {
                if !tr.is_empty() && tr != &line.text {
                    ui.label(RichText::new(tr.clone()).color(sub).size(size * 0.52));
                }
            }
        }

        let rect = resp.response.rect;
        let full_rect = rect.union(resp.response.rect);
        let _ = full_rect;
        if follow && is_cur && (i as i32) != app.last_scrolled_line {
            app.last_scrolled_line = i as i32;
            *scroll_target = Some(i);
            ui.scroll_to_cursor(Some(Align::Center));
        }
        // click line to seek (allocate invisible click over the row area via button semantics):
        // we approximate by checking the horizontal response click
        if resp.response.clicked() {
            *seek_to = Some(line.time);
        }
        ui.add_space(if is_cur { 14.0 } else { 8.0 });
    }
}
