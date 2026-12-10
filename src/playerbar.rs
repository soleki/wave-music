use crate::{store, widgets, Page, WaveApp};
use egui::{Align, Color32, Layout, RichText};
use crate::models::RepeatMode;

fn set_mini(app: &mut WaveApp, ctx: &egui::Context, mini: bool) {
    app.db.settings.mini_player = mini;
    app.save();
    if mini {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(460.0, 190.0)));
    } else {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1320.0, 840.0)));
    }
}

pub fn render(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    let panel = widgets::accent(app.theme.panel);
    let mut p_add: Option<usize> = None;
    let mut p_new = false;
    let mut p_download = false;
    let mut p_radio = false;
    let mut p_artist: Option<String> = None;
    let mut p_copy = false;
    let mut p_cast = false;

    let ambient = app.ambient_colors();
    egui::Frame::default()
        .fill(if ambient.is_some() { Color32::TRANSPARENT } else { panel })
        .inner_margin(egui::Margin { left: 14.0, right: 14.0, top: 0.0, bottom: 6.0 })
        .show(ui, |ui| {
            if ambient.is_some() {
                crate::paint_ambient_bg(ui, app);
            }
            // progress line flush with the top edge of the bar
            let dur = app.engine_dur.max(0.001);
            let mut pos = if app.scrubbing { app.scrub_pos } else { app.engine_pos };
            let was_scrubbing = app.scrubbing;
            let stopped = widgets::seek_bar(ui, &mut pos, dur, accent);
            let resp_dragged = pos != if was_scrubbing { app.scrub_pos } else { app.engine_pos };
            if resp_dragged { app.scrubbing = true; app.scrub_pos = pos; }
            if stopped {
                app.scrubbing = false;
                if let Some(e) = &app.engine { e.seek(pos); }
                app.engine_pos = pos;
            }

            // three equal zones: info (left) | transport (dead center) | controls (right)
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.columns(3, |cols| {
                // ---------- LEFT: track info ----------
                cols[0].horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if let Some(track) = app.current.clone() {
                            let tex = app.texture_for_track_sized(ui.ctx(), &track, 120);
                            let (trect, tresp) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::click());
                            if let Some(tex) = tex {
                                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                                ui.painter().with_clip_rect(trect).image(tex.id(), trect, uv, Color32::WHITE);
                            } else {
                                ui.painter().rect_filled(trect, 10.0, widgets::accent(app.theme.panel2));
                                ui.painter().text(trect.center(), egui::Align2::CENTER_CENTER, "♪", egui::FontId::proportional(22.0), accent);
                            }
                            ui.painter().rect_stroke(trect, 10.0, egui::Stroke::new(1.0, Color32::from_white_alpha(36)));
                            if tresp.clicked() { app.page = Page::NowPlaying; }
                            tresp.clone().on_hover_text("Open now playing");

                            ui.vertical(|ui| {
                                ui.set_width(185.0);
                                let title = track.title.clone();
                                if ui.add(egui::Label::new(RichText::new(title).color(Color32::WHITE).size(15.0).strong()).sense(egui::Sense::click())).clicked() {
                                    app.page = Page::NowPlaying;
                                }
                                if app.pending_play_key.is_some() {
                                    ui.label(RichText::new(format!("{} {:.0}%", app.resolve_phase, app.resolve_frac * 100.0)).color(accent).size(12.0));
                                } else {
                                    let subtext = if track.album.is_empty() {
                                        track.display_artist().to_string()
                                    } else {
                                        format!("{} • {}", track.display_artist(), track.album)
                                    };
                                    let subtext = if subtext.chars().count() > 30 {
                                        let mut t: String = subtext.chars().take(29).collect();
                                        t.push('…');
                                        t
                                    } else {
                                        subtext
                                    };
                                    ui.label(RichText::new(subtext).color(sub).size(12.5));
                                }
                            });

                            let liked = app.db.is_liked(&track);
                            if widgets::icon_click(ui, 34.0, "Like", |p, r| {
                                widgets::draw_heart(p, r, if liked { accent } else { sub }, liked);
                            }) {
                                app.toggle_like(&track);
                            }
                            let disliked = app.db.disliked.contains(&track.key());
                            if widgets::icon_click(ui, 34.0, "Dislike — skip and play less like this", |p, r| {
                                widgets::draw_thumb_down(p, r, if disliked { accent } else { sub }, disliked);
                            }) {
                                if !app.db.disliked.contains(&track.key()) {
                                    app.db.disliked.push(track.key());
                                    app.save();
                                }
                                app.toast("Got it — skipping and we'll play less like this".into());
                                app.next_track(true);
                            }
                            // overflow menu for the current track
                            let playlists_snapshot: Vec<(usize, String)> = app.db.playlists.iter().enumerate().map(|(i, p)| (i, p.name.clone())).collect();
                            let t_id_empty = track.id.is_empty();
                            let t_artist_id = track.artist_id.clone();
                            let t_downloaded = app.db.downloads.contains_key(&track.key());
                            let popup_id = egui::Id::new("player_track_menu");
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
                                    if ui.button(name.clone()).clicked() { p_add = Some(*idx); ui.close_menu(); }
                                }
                                if ui.button("＋ New playlist with this song").clicked() { p_new = true; ui.close_menu(); }
                                ui.separator();
                                if !t_id_empty && !t_downloaded {
                                    if ui.button("⬇ Download for offline").clicked() { p_download = true; ui.close_menu(); }
                                }
                                if ui.button("♪ Start radio").clicked() { p_radio = true; ui.close_menu(); }
                                if !t_artist_id.is_empty() {
                                    if ui.button("Open artist page").clicked() { p_artist = Some(t_artist_id.clone()); ui.close_menu(); }
                                }
                                if !t_id_empty {
                                    if ui.button("Copy YouTube link").clicked() { p_copy = true; ui.close_menu(); }
                                }
                            });
                        } else {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Nothing playing").color(Color32::WHITE).size(14.0).strong());
                                ui.label(RichText::new("Search for a song, or drop audio files here").color(sub).size(12.0));
                            });
                        }
                    });
                });

                // ---------- CENTER: transport, dead-center of the window ----------
                cols[1].with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let transport_w = 38.0 + 42.0 + 52.0 + 42.0 + 38.0 + 4.0 * 10.0;
                    let avail = ui.available_width();
                    if avail > transport_w {
                        ui.add_space((avail - transport_w) / 2.0);
                    }
                    let playing = app.engine_state == crate::audio::PlayState::Playing
                        || (app.engine_state == crate::audio::PlayState::Loading && app.pending_play_key.is_some() && app.current.is_some());
                    let loading = app.pending_play_key.is_some();

                    if widgets::icon_click(ui, 38.0, "Shuffle (click again for Smart shuffle)", |p, r| {
                        let col = if app.smart_shuffle { widgets::accent(app.theme.accent2) } else if app.shuffle { accent } else { sub };
                        widgets::draw_shuffle(p, r, col);
                    }) {
                        app.cycle_shuffle();
                    }
                    if widgets::icon_click(ui, 42.0, "Previous (Ctrl+←)", |p, r| {
                        widgets::draw_skip(p, r, false, Color32::WHITE);
                    }) {
                        app.prev_track();
                    }
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::click());
                    ui.painter().circle_filled(rect.center(), 25.0, Color32::WHITE);
                    if loading {
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "…", egui::FontId::proportional(22.0), Color32::BLACK);
                    } else {
                        widgets::draw_play_pause(ui.painter(), rect, playing, Color32::BLACK);
                    }
                    resp.clone().on_hover_text("Play/Pause (Space)");
                    if resp.clicked() { app.toggle_play_pause(); }

                    if widgets::icon_click(ui, 42.0, "Next (Ctrl+→)", |p, r| {
                        widgets::draw_skip(p, r, true, Color32::WHITE);
                    }) {
                        app.next_track(true);
                    }
                    if widgets::icon_click(ui, 38.0, "Repeat", |p, r| {
                        widgets::draw_repeat(p, r, if app.repeat != RepeatMode::Off { accent } else { sub }, app.repeat == RepeatMode::One);
                    }) {
                        app.repeat = match app.repeat { RepeatMode::Off => RepeatMode::All, RepeatMode::All => RepeatMode::One, RepeatMode::One => RepeatMode::Off };
                    }
                });

                // ---------- RIGHT: time, volume, cast, mic, queue, mini, expand ----------
                cols[2].with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if widgets::icon_click(ui, 36.0, "Now playing (L)", |p, r| {
                        widgets::draw_chevron(p, r, sub, false, true);
                    }) {
                        app.page = Page::NowPlaying;
                    }
                    if widgets::icon_click(ui, 36.0, "Mini player", |p, r| {
                        widgets::draw_mini(p, r, sub);
                    }) {
                        set_mini(app, ui.ctx(), true);
                    }
                    if widgets::icon_click(ui, 36.0, "Queue", |p, r| {
                        widgets::draw_queue(p, r, if app.show_queue { accent } else { sub });
                    }) {
                        app.show_queue = !app.show_queue;
                    }
                    let lyrics_active = app.page == Page::NowPlaying;
                    if widgets::icon_click(ui, 36.0, "Lyrics / karaoke (L)", |p, r| {
                        widgets::draw_mic(p, r, if lyrics_active { accent } else { sub });
                    }) {
                        app.page = if lyrics_active { Page::Home } else { Page::NowPlaying };
                    }
                    if widgets::icon_click(ui, 36.0, "Cast", |p, r| {
                        widgets::draw_cast(p, r, sub);
                    }) {
                        p_cast = true;
                    }
                    let mut vol = app.db.settings.volume;
                    let vresp = ui.add_sized([92.0, 20.0], egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false).text(""));
                    if vresp.changed() {
                        app.db.settings.volume = vol;
                        app.sync_engine_fx();
                        app.save();
                    }
                    widgets::icon_click(ui, 32.0, "Volume", |p, r| {
                        widgets::draw_speaker(p, r, sub);
                    });
                    if app.db.settings.speed != 1.0 {
                        ui.label(RichText::new(format!("{:.2}×", app.db.settings.speed)).color(accent).size(12.0));
                    }
                    if app.sleep_deadline.is_some() || app.sleep_at_track_end {
                        ui.label(RichText::new("☾").color(accent).size(14.0)).on_hover_text("Sleep timer on");
                    }
                    ui.label(RichText::new(format!(
                        "{} / {}",
                        store::fmt_duration_f(if app.scrubbing { app.scrub_pos } else { app.engine_pos }),
                        store::fmt_duration_f(dur)
                    )).color(sub).size(12.5));
                });
            });
        });

    // apply overflow-menu / cast actions chosen inside the frame
    if p_cast {
        app.toast("Casting isn't supported in Wave yet — audio plays on this device".into());
    }
    if let Some(track) = app.current.clone() {
        if let Some(idx) = p_add {
            if idx < app.db.playlists.len() {
                if app.db.playlists[idx].tracks.iter().any(|x| x.key() == track.key()) {
                    app.toast(format!("Already in “{}”", app.db.playlists[idx].name));
                } else {
                    let pname = app.db.playlists[idx].name.clone();
                    app.db.playlists[idx].tracks.push(track.clone());
                    app.save();
                    app.toast(format!("Added to “{}”", pname));
                }
            }
        }
        if p_new {
            app.create_playlist(format!("{} mix", track.title), vec![track.clone()]);
            app.toast("Created playlist — find it in the sidebar".into());
        }
        if p_download {
            app.start_download(track.clone());
        }
        if p_radio {
            let tx = app.msg_tx.clone();
            let seed = track.clone();
            app.toast("Starting radio…".into());
            std::thread::spawn(move || {
                let qq = format!("{} {} radio", seed.artist, seed.title);
                let mut tracks = Vec::new();
                if let Ok(r) = crate::ytm::search(&qq) {
                    tracks = r.tracks.into_iter().filter(|x| x.key() != seed.key()).take(15).collect();
                }
                let _ = tx.send(crate::Msg::RadioDone(tracks));
            });
        }
        if let Some(id) = p_artist {
            app.open_browse(&id, true);
        }
        if p_copy && !track.id.is_empty() {
            ui.ctx().copy_text(format!("https://music.youtube.com/watch?v={}", track.id));
            app.toast("YouTube link copied".into());
        }
    }
}


pub fn render_mini(app: &mut WaveApp, ctx: &egui::Context) {
    let accent = widgets::accent(app.theme.accent);
    let panel = widgets::accent(app.theme.panel);
    let bg = widgets::accent(app.theme.bg);
    let ambient = app.ambient_colors();
    egui::CentralPanel::default()
        .frame(egui::Frame { fill: if ambient.is_some() { Color32::TRANSPARENT } else { bg }, ..Default::default() })
        .show(ctx, |ui| {
            if ambient.is_some() {
                crate::paint_ambient_bg(ui, app);
            }
            egui::Frame::default().fill(if ambient.is_some() { Color32::TRANSPARENT } else { panel }).inner_margin(egui::Margin::same(10.0)).rounding(egui::Rounding::same(12.0)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(track) = app.current.clone() {
                        if let Some(tex) = app.texture_for_track_sized(ctx, &track, 120) {
                            widgets::rounded_art(ui, &tex, 58.0);
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(track.title.clone()).color(Color32::WHITE).size(15.0).strong());
                            ui.label(RichText::new(track.display_artist()).color(widgets::accent(app.theme.subtext)).size(12.0));
                            let dur = app.engine_dur.max(0.001);
                            let mut pos = app.engine_pos;
                            if widgets::seek_bar(ui, &mut pos, dur, accent) {
                                if let Some(e) = &app.engine { e.seek(pos); }
                            }
                        });
                    } else {
                        ui.label("Nothing playing");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_click(ui, 36.0, "Expand", |p, r| widgets::draw_mini(p, r, accent)) {
                            set_mini(app, ctx, false);
                        }
                        let playing = app.engine_state == crate::audio::PlayState::Playing;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(46.0, 46.0), egui::Sense::click());
                        ui.painter().circle_filled(rect.center(), 22.0, accent);
                        widgets::draw_play_pause(ui.painter(), rect, playing, Color32::BLACK);
                        if resp.clicked() { app.toggle_play_pause(); }
                        if widgets::icon_click(ui, 40.0, "Next", |p, r| widgets::draw_skip(p, r, true, Color32::WHITE)) {
                            app.next_track(true);
                        }
                        if widgets::icon_click(ui, 36.0, "Lyrics", |p, r| {
                            p.text(r.center(), egui::Align2::CENTER_CENTER, "♪", egui::FontId::proportional(19.0), accent);
                        }) {
                            set_mini(app, ctx, false);
                            app.page = Page::NowPlaying;
                        }
                    });
                });
                if app.pending_play_key.is_some() {
                    ui.label(RichText::new(format!("{} {:.0}%", app.resolve_phase, app.resolve_frac * 100.0)).color(accent).size(12.0));
                }
            });
        });
}

pub fn render_queue(app: &mut WaveApp, ui: &mut egui::Ui) {
    let accent = widgets::accent(app.theme.accent);
    let sub = widgets::accent(app.theme.subtext);
    ui.heading(RichText::new("Queue").color(Color32::WHITE).size(18.0));
    ui.horizontal(|ui| {
        if ui.button("Shuffle").clicked() { app.cycle_shuffle(); }
        if app.smart_shuffle {
            ui.label(RichText::new("smart").color(widgets::accent(app.theme.accent2)));
        } else if app.shuffle {
            ui.label(RichText::new("on").color(accent));
        } else {
            ui.label(RichText::new("off").color(sub));
        }
        if ui.button("Clear").clicked() {
            app.queue.clear();
            app.queue_index = None;
        }
    });
    ui.add(
        egui::TextEdit::singleline(&mut app.queue_find)
            .hint_text("Filter queue…")
            .desired_width(ui.available_width()),
    );
    ui.add_space(4.0);
    ui.separator();
    if app.queue.is_empty() {
        ui.label(RichText::new("Queue is empty. Play something and it lands here.").color(sub));
        return;
    }
    let mut clicked: Option<usize> = None;
    let mut remove: Option<usize> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        let qfind = app.queue_find.trim().to_lowercase();
        for (i, t) in app.queue.clone().iter().enumerate() {
            if !qfind.is_empty()
                && !t.title.to_lowercase().contains(&qfind)
                && !t.artist.to_lowercase().contains(&qfind)
            {
                continue;
            }
            let is_cur = Some(i) == app.queue_index && app.current.as_ref().map(|c| c.key()) == Some(t.key());
            ui.push_id(format!("queue_row_{}", i), |ui| {
                ui.horizontal(|ui| {
                    if is_cur {
                        ui.label(RichText::new("▶").color(accent).size(13.0));
                    } else {
                        ui.label(RichText::new(format!("{}", i + 1)).color(sub).size(12.0));
                    }
                    let label = format!("{} — {}", t.title, t.display_artist());
                    let txt = if is_cur { RichText::new(label).color(accent).strong() } else { RichText::new(label).color(Color32::WHITE) };
                    if ui.button(txt).clicked() { clicked = Some(i); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("✕").clicked() { remove = Some(i); }
                        ui.label(RichText::new(store::fmt_duration(t.duration_secs)).color(sub).size(12.0));
                    });
                });
            });
        }
    });
    if let Some(i) = remove {
        if i < app.queue.len() {
            app.queue.remove(i);
            if let Some(ci) = app.queue_index {
                if i < ci { app.queue_index = Some(ci - 1); }
            }
        }
    }
    if let Some(i) = clicked {
        app.play_queue_index(i);
    }
}
