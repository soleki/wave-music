#![windows_subsystem = "windows"]

mod audio;
mod discord;
mod models;
mod pages;
mod playerbar;
mod store;
mod topbar;
mod themes;
mod widgets;
mod nowplaying;
mod ytm;

use audio::{EngineHandle, PlayState};
use discord::DiscordHandle;
use crate::models::{Db, Playlist, RepeatMode, Track, TrackKind};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Home,
    Explore,
    Search,
    Library,
    Stats,
    Settings,
    NowPlaying,
    Playlist(usize),
    Browse { id: String, is_artist: bool },
}

pub enum Msg {
    SearchDone { query: String, results: ytm::SearchResults },
    HomeDone(Result<ytm::BrowsePage, String>),
    HomeTracksDone(Vec<Track>),
    UpdateCheckDone(Result<Option<(String, String)>, String>),
    UpdateDownloadProgress(f32),
    UpdateDownloadDone(PathBuf),
    UpdateDownloadFailed(String),
    ExploreDone(Result<ytm::BrowsePage, String>),
    BrowseDone { id: String, is_artist: bool, page: Result<ytm::BrowsePage, String> },
    RadioDone(Vec<Track>),
    LyricsDone { key: String, lines: Vec<ytm::LyricLine> },
    LyricsError { key: String, error: String },
    TranslationsDone { key: String, lines: Vec<String> },
    ArtDone { key: String, image: egui::ColorImage },
    ArtFailed { key: String },
    StreamProgress { key: String, frac: f32, phase: String },
    /// Stream resolved+downloaded to cache path; play if still the pending track.
    StreamReady { key: String, track: Track, path: PathBuf },
    /// Preload finished (cache only, never auto-plays).
    Preloaded { key: String, path: PathBuf },
    StreamError { key: String, error: String },
    DownloadProgress { key: String, frac: f32 },
    DownloadDone { key: String, track: Track, path: PathBuf },
    DownloadError { key: String, error: String },
    YtDlpDone(Result<PathBuf, String>),
    SpotifyDone { matched: Vec<Track>, failed: usize },
    LocalScanDone(Vec<Track>),
    Toast(String),
    ScrobbleDone(Result<(), String>),
}

pub struct WaveApp {
    pub db: Db,
    pub engine: Option<EngineHandle>,
    pub theme: themes::Theme,
    pub page: Page,
    pub msg_tx: Sender<Msg>,
    msg_rx: std::sync::mpsc::Receiver<Msg>,

    pub search_query: String,
    pub search_filter: String,
    pub search_results: Option<ytm::SearchResults>,
    pub search_loading: bool,
    pub search_error: Option<String>,

    pub home: Option<ytm::BrowsePage>,
    pub home_loading: bool,
    pub home_error: Option<String>,
    pub explore: Option<ytm::BrowsePage>,
    pub explore_loading: bool,
    pub browse_cache: HashMap<String, ytm::BrowsePage>,
    pub current_browse: Option<ytm::BrowsePage>,
    pub browse_loading: bool,

    pub local_tracks: Vec<Track>,
    pub local_loading: bool,
    pub local_dirs_text: String,

    pub queue: Vec<Track>,
    pub queue_index: Option<usize>,
    pub shuffle: bool,
    pub smart_shuffle: bool,
    pub repeat: RepeatMode,
    pub current: Option<Track>,
    pub show_queue: bool,

    pub engine_pos: f32,
    pub engine_dur: f32,
    pub engine_state: PlayState,
    pub engine_error: Option<String>,
    last_pos_poll: f32,
    accum_listen_secs: f32,
    play_started_unix: i64,
    finished_handled_for: String,

    pub pending_play_key: Option<String>,
    pub resolve_frac: f32,
    pub resolve_phase: String,
    pub pending_seek: Option<f32>,
    pub preloading_for: HashSet<String>,

    pub lyrics: Vec<ytm::LyricLine>,
    pub lyrics_key: String,
    pub lyrics_loading: bool,
    pub lyrics_error: Option<String>,
    pub translations: Vec<String>,
    pub lyric_offset: f32,
    pub lyrics_follow: bool,
    last_scrolled_line: i32,

    pub textures: HashMap<String, egui::TextureHandle>,
    pub art_pending: HashSet<String>,
    pub ambient_by_key: HashMap<String, [u8; 3]>,

    pub toasts: Vec<(String, Instant)>,
    pub download_progress: HashMap<String, f32>,

    pub new_playlist_name: String,
    pub spotify_url: String,
    pub spotify_loading: bool,
    pub listen_code: String,
    pub join_code: String,

    pub sleep_deadline: Option<Instant>,
    pub sleep_at_track_end: bool,
    pub ab_a: Option<f32>,
    pub ab_b: Option<f32>,
    pub viz_smooth: Vec<f32>,
    pub scrubbing: bool,
    pub scrub_pos: f32,

    pub sidebar_collapsed: bool,
    pub show_pl_input: bool,
    pub nav_history: Vec<Page>,
    pub nav_index: usize,
    pub last_seen_page: Page,
    pub nav_in_progress: bool,
    pub quick_offset: usize,
    pub home_fill_tried: bool,
    pub last_home_fill_at: Option<Instant>,
    pub home_fill_buffer: Vec<Track>,
    pub shelf_scroll_delta: HashMap<String, f32>,
    pub playlist_find: String,
    pub queue_find: String,
    pub settings_category: String,
    pub update_available: Option<(String, String)>,
    pub update_downloaded: Option<PathBuf>,
    pub update_progress: Option<f32>,
    pub update_checking: bool,
    pub update_check_manual: bool,
    pub discord: DiscordHandle,
    last_discord_update: Instant,
    last_discord_key: String,
    pub ytdlp_status: String,
    pub follow_lyrics: bool,
}

pub const UPDATE_REPO: &str = "soleki/wave-music";

fn version_is_newer(tag: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.trim().trim_start_matches('v').split('-').next().unwrap_or("")
            .split('.').filter_map(|p| p.parse::<u32>().ok()).collect()
    };
    let cur = parse(env!("CARGO_PKG_VERSION"));
    let new = parse(tag);
    for i in 0..new.len().max(cur.len()) {
        match (new.get(i), cur.get(i)) {
            (Some(n), Some(c)) if n != c => return n > c,
            (Some(_), None) => return true,
            _ => {}
        }
    }
    false
}

/// Fetch the latest GitHub release; Ok(Some((tag, asset_url))) when a newer
/// version with a WaveMusic.exe asset exists, Ok(None) when up to date / no releases.
fn fetch_latest_release() -> Result<Option<(String, String)>, String> {
    // Primary: the releases atom feed (not subject to API rate limits, which
    // shared/VPN IPs hit quickly — 403s). Tag is parsed from the first entry's id.
    let atom_url = format!("https://github.com/{}/releases.atom", UPDATE_REPO);
    if let Ok(resp) = ytm::client().get(&atom_url).header("User-Agent", "wave-music-updater").send() {
        if resp.status().is_success() {
            if let Ok(text) = resp.text() {
                if let Some(entry) = text.split("<entry>").nth(1) {
                    if let Some(id_start) = entry.find("<id>") {
                        let seg = &entry[id_start + 4..];
                        if let Some(end) = seg.find("</id>") {
                            let id = &seg[..end];
                            if let Some(tag) = id.rsplit('/').next() {
                                let tag = tag.trim();
                                if !tag.is_empty() && version_is_newer(tag) {
                                    let asset = format!(
                                        "https://github.com/{}/releases/download/{}/WaveMusic.exe",
                                        UPDATE_REPO, tag
                                    );
                                    return Ok(Some((tag.to_string(), asset)));
                                }
                                return Ok(None);
                            }
                        }
                    }
                }
                return Ok(None); // feed fetched, no (newer) release entries
            }
        }
    }
    // Fallback: REST API
    let url = format!("https://api.github.com/repos/{}/releases/latest", UPDATE_REPO);
    let resp = ytm::client().get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "wave-music-updater")
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).unwrap_or("").to_string();
    if tag.is_empty() || !version_is_newer(&tag) {
        return Ok(None);
    }
    let asset_url = v.get("assets").and_then(|a| a.as_array())
        .and_then(|arr| arr.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some("WaveMusic.exe")))
        .and_then(|a| a.get("browser_download_url"))
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string();
    if asset_url.is_empty() {
        return Err(format!("Release {} has no WaveMusic.exe asset", tag));
    }
    Ok(Some((tag, asset_url)))
}

fn eq10_of(settings: &models::Settings) -> [f32; 10] {
    let mut out = [0.0f32; 10];
    for (i, v) in settings.eq.iter().take(10).enumerate() {
        out[i] = *v;
    }
    out
}

fn make_fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

impl WaveApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut db = store::load_db();
        // first-run defaults: scan ~/Music if present and no dirs configured
        if db.settings.local_music_dirs.is_empty() {
            if let Some(home) = dirs::home_dir() {
                let music = home.join("Music");
                if music.exists() {
                    db.settings.local_music_dirs.push(music);
                }
            }
        }
        let (tx, rx) = channel::<Msg>();
        let engine = match EngineHandle::new() {
            Ok(e) => {
                e.set_volume(db.settings.volume);
                e.set_speed(db.settings.speed);
                e.set_eq(eq10_of(&db.settings));
                e.set_reverb(db.settings.reverb);
                e.set_loudness(db.settings.loudness);
                e.set_crossfade(db.settings.crossfade);
                Some(e)
            }
            Err(e) => {
                eprintln!("Audio engine failed: {}", e);
                None
            }
        };
        let theme = themes::Theme::by_id(&db.settings.theme_id.clone(), &db.custom_themes);
        let local_dirs_text = db.settings.local_music_dirs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
        let ytdlp_status = match ytm::find_ytdlp() {
            Some(p) => format!("Ready ({})", p.display()),
            None => "Not installed".to_string(),
        };
        let mut app = Self {
            db, engine, theme,
            page: Page::Home,
            msg_tx: tx, msg_rx: rx,
            search_query: String::new(), search_filter: "All".into(),
            search_results: None, search_loading: false, search_error: None,
            home: None, home_loading: false, home_error: None,
            explore: None, explore_loading: false,
            browse_cache: HashMap::new(), current_browse: None, browse_loading: false,
            local_tracks: Vec::new(), local_loading: false, local_dirs_text,
            queue: Vec::new(), queue_index: None, shuffle: false, smart_shuffle: false, repeat: RepeatMode::Off,
            current: None, show_queue: false,
            engine_pos: 0.0, engine_dur: 0.0, engine_state: PlayState::Stopped, engine_error: None,
            last_pos_poll: 0.0, accum_listen_secs: 0.0, play_started_unix: 0,
            finished_handled_for: String::new(),
            pending_play_key: None, resolve_frac: 0.0, resolve_phase: String::new(),
            pending_seek: None, preloading_for: HashSet::new(),
            lyrics: Vec::new(), lyrics_key: String::new(), lyrics_loading: false,
            lyrics_error: None, translations: Vec::new(), lyric_offset: 0.0,
            lyrics_follow: true, last_scrolled_line: -1,
            textures: HashMap::new(), art_pending: HashSet::new(), ambient_by_key: HashMap::new(),
            toasts: Vec::new(), download_progress: HashMap::new(),
            new_playlist_name: String::new(), spotify_url: String::new(), spotify_loading: false,
            listen_code: String::new(), join_code: String::new(),
            sleep_deadline: None, sleep_at_track_end: false,
            ab_a: None, ab_b: None, viz_smooth: Vec::new(),
            scrubbing: false, scrub_pos: 0.0,
            sidebar_collapsed: false,
            show_pl_input: false,
            nav_history: vec![Page::Home],
            nav_index: 0,
            last_seen_page: Page::Home,
            nav_in_progress: false,
            quick_offset: 0,
            home_fill_tried: false,
            last_home_fill_at: None,
            home_fill_buffer: Vec::new(),
            shelf_scroll_delta: HashMap::new(),
            playlist_find: String::new(),
            queue_find: String::new(),
            settings_category: "appearance".to_string(),
            update_available: None,
            update_downloaded: None,
            update_progress: None,
            update_checking: false,
            update_check_manual: false,
            discord: DiscordHandle::new(),
            last_discord_update: Instant::now(), last_discord_key: String::new(),
            ytdlp_status, follow_lyrics: true,
        };
        app.apply_theme(&cc.egui_ctx);
        app.sync_engine_fx();
        app.discord.set_enabled(app.db.settings.discord_enabled, &app.db.settings.discord_client_id.clone());
        app.load_home();
        app.scan_local();
        app.check_for_updates(false);
        if app.engine.is_none() {
            app.toast("Audio output could not be opened. Check your default sound device.".into());
        }
        app
    }

    // ---------- theme / settings sync ----------
    pub fn apply_theme(&self, ctx: &egui::Context) {
        let mut theme = self.theme.clone();
        if let Some(acc) = self.db.settings.custom_accent {
            theme.accent = acc;
        }
        let bg = widgets::accent(theme.bg);
        let panel = widgets::accent(theme.panel);
        let panel2 = widgets::accent(theme.panel2);
        let accent = widgets::accent(theme.accent);
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = bg;
        visuals.window_fill = panel;
        visuals.faint_bg_color = panel2;
        visuals.extreme_bg_color = panel2;
        visuals.selection.bg_fill = accent;
        visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        visuals.hyperlink_color = accent;
        visuals.widgets.noninteractive.bg_fill = panel;
        visuals.widgets.noninteractive.weak_bg_fill = panel2;
        visuals.widgets.inactive.bg_fill = panel2;
        visuals.widgets.inactive.weak_bg_fill = panel2;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(20));
        visuals.widgets.hovered.bg_fill = panel2;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, accent);
        visuals.widgets.active.bg_fill = accent;
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::BLACK);
        let mut style = egui::Style::default();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.visuals = visuals.clone();
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
        style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.5));
        style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(26.0));
        style.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.5));
        ctx.set_visuals(visuals);
        ctx.set_style(style);
    }

    pub fn refresh_theme(&mut self) {
        self.theme = themes::Theme::by_id(&self.db.settings.theme_id.clone(), &self.db.custom_themes);
    }

    pub fn sync_engine_fx(&self) {
        if let Some(e) = &self.engine {
            // prevent clipping: turn everything down by as much as the EQ boosts
            let boost = eq10_of(&self.db.settings).iter().cloned().fold(0.0f32, f32::max);
            let comp = if self.db.settings.prevent_clipping { 10f32.powf(-boost / 20.0) } else { 1.0 };
            e.set_volume((self.db.settings.volume * comp).clamp(0.0, 1.5));
            e.set_speed(self.db.settings.speed);
            e.set_eq(eq10_of(&self.db.settings));
            e.set_reverb(self.db.settings.reverb);
            e.set_loudness(self.db.settings.loudness);
            e.set_crossfade(self.db.settings.crossfade);
        }
    }

    pub fn save(&self) {
        store::save_db(&self.db);
    }

    pub fn toast(&mut self, msg: String) {
        self.toasts.push((msg, Instant::now()));
        if self.toasts.len() > 4 { self.toasts.remove(0); }
    }

    // ---------- network spawns ----------
    pub fn check_for_updates(&mut self, manual: bool) {
        if self.update_checking { return; }
        self.update_checking = true;
        self.update_check_manual = manual;
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let r = fetch_latest_release();
            let _ = tx.send(Msg::UpdateCheckDone(r));
        });
    }

    pub fn download_update(&mut self) {
        let Some((_, url)) = self.update_available.clone() else { return };
        if self.update_downloaded.is_some() || self.update_progress.is_some() { return; }
        self.update_progress = Some(0.0);
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let dest = store::data_dir().join("updates").join("WaveMusic-new.exe");
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tx2 = tx.clone();
            match ytm::download_url_to(&url, &dest, &move |f: f32| {
                let _ = tx2.send(Msg::UpdateDownloadProgress(f));
            }) {
                Ok(_) => { let _ = tx.send(Msg::UpdateDownloadDone(dest)); }
                Err(e) => { let _ = tx.send(Msg::UpdateDownloadFailed(e)); }
            }
        });
    }

    pub fn restart_to_update(&mut self, ctx: &egui::Context) {
        let Some(new_exe) = self.update_downloaded.clone() else { return };
        let Ok(cur_exe) = std::env::current_exe() else { return };
        let dir = store::data_dir().join("updates");
        let _ = std::fs::create_dir_all(&dir);
        let script_path = dir.join("update.ps1");
        let script = format!(
            "$old = '{}'\n$new = '{}'\nWait-Process -Id {} -ErrorAction SilentlyContinue\nStart-Sleep -Milliseconds 500\nCopy-Item -Path $new -Destination $old -Force -ErrorAction SilentlyContinue\nRemove-Item $new -Force -ErrorAction SilentlyContinue\nStart-Process -FilePath $old\nRemove-Item $PSCommandPath -Force -ErrorAction SilentlyContinue\n",
            cur_exe.display(), new_exe.display(), std::process::id()
        );
        if std::fs::write(&script_path, &script).is_err() {
            self.toast("Could not prepare the updater script".into());
            return;
        }
        let spawned = std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", &script_path.display().to_string()])
            .spawn();
        if spawned.is_err() {
            self.toast("Could not launch the updater".into());
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn load_home(&mut self) {
        if self.home_loading { return; }
        self.home_loading = true;
        self.home_fill_tried = false;
        self.home_error = None;
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let r = ytm::home_feed();
            let _ = tx.send(Msg::HomeDone(r));
        });
        // in parallel: prefetch search-based mixes so Song mixes is ready when the feed lands
        self.spawn_home_fill();
    }

    pub fn spawn_home_fill(&mut self) {
        if self.home_fill_tried { return; }
        if let Some(t) = self.last_home_fill_at {
            if t.elapsed() < Duration::from_secs(12) { return; }
        }
        self.home_fill_tried = true;
        self.last_home_fill_at = Some(Instant::now());
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let mut tracks = Vec::new();
            if let Ok(res) = ytm::search("top hits 2026") {
                tracks = res.tracks.into_iter().take(24).collect();
            }
            let _ = tx.send(Msg::HomeTracksDone(tracks));
        });
    }

    pub fn load_explore(&mut self) {
        if self.explore_loading || self.explore.is_some() { return; }
        self.explore_loading = true;
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let r = ytm::explore_feed();
            let _ = tx.send(Msg::ExploreDone(r));
        });
    }

    pub fn do_search(&mut self, query: String) {
        let q = query.trim().to_string();
        if q.is_empty() { return; }
        self.search_query = q.clone();
        self.search_loading = true;
        self.search_error = None;
        self.page = Page::Search;
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            match ytm::search(&q) {
                Ok(r) => { let _ = tx.send(Msg::SearchDone { query: q, results: r }); }
                Err(e) => { let _ = tx.send(Msg::Toast(format!("Search failed: {}", e))); let _ = tx.send(Msg::SearchDone { query: q, results: ytm::SearchResults::default() }); }
            }
        });
    }

    pub fn open_browse(&mut self, id: &str, is_artist: bool) {
        let id = id.to_string();
        if let Some(p) = self.browse_cache.get(&id).cloned() {
            self.current_browse = Some(p);
            self.browse_loading = false;
        } else {
            self.browse_loading = true;
            self.current_browse = None;
            let tx = self.msg_tx.clone();
            let id2 = id.clone();
            std::thread::spawn(move || {
                let r = ytm::browse(&id2);
                let _ = tx.send(Msg::BrowseDone { id: id2, is_artist, page: r });
            });
        }
        self.page = Page::Browse { id, is_artist };
    }

    pub fn scan_local(&mut self) {
        if self.local_loading { return; }
        self.local_loading = true;
        let dirs = self.db.settings.local_music_dirs.clone();
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let tracks = store::scan_local_dirs(&dirs);
            let _ = tx.send(Msg::LocalScanDone(tracks));
        });
    }

    pub fn ensure_ytdlp(&mut self) {
        if let Some(p) = ytm::find_ytdlp() {
            self.ytdlp_status = format!("Ready ({})", p.display());
            return;
        }
        self.toast("Downloading yt-dlp helper (one-time, ~18 MB)…".into());
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            let r = ytm::download_ytdlp();
            let _ = tx.send(Msg::YtDlpDone(r));
        });
    }

    fn spawn_resolve(&self, track: Track, play_when_ready: bool) {
        let key = track.key();
        let tx = self.msg_tx.clone();
        let auto_ytdlp = self.db.settings.auto_ytdlp;
        std::thread::spawn(move || {
            let send_prog = |frac: f32, phase: &str| {
                let _ = tx.send(Msg::StreamProgress { key: key.clone(), frac, phase: phase.to_string() });
            };
            send_prog(0.05, "Finding stream…");
            let video_id = track.id.clone();
            // Fast reliable path first: yt-dlp helper (handles YouTube's signed player).
            // Direct Innertube player clients are only a fallback — they rarely return
            // unsigned URLs anymore and each attempt costs seconds.
            let mut url: Result<String, String> = Err("no resolver tried".into());
            let helper = ytm::find_ytdlp().or_else(|| {
                if auto_ytdlp {
                    send_prog(0.08, "Downloading yt-dlp helper (one-time)…");
                    ytm::download_ytdlp().ok()
                } else { None }
            });
            if let Some(h) = &helper {
                send_prog(0.12, "Finding stream via yt-dlp…");
                url = ytm::ytdlp_stream_url(h, &video_id);
            }
            if url.is_err() {
                send_prog(0.16, "Trying direct stream…");
                url = ytm::resolve_stream_url(&video_id);
            }
            let url = match url {
                Ok(u) => u,
                Err(e) => {
                    let hint = if ytm::find_ytdlp().is_none() {
                        format!("{} Tip: open Settings → Download yt-dlp helper, then try again.", e)
                    } else { e };
                    let _ = tx.send(Msg::StreamError { key: key.clone(), error: hint });
                    return;
                }
            };
            let ext = ytm::ext_for_url(&url);
            let dest = store::cache_file_for(&video_id, ext);
            if dest.exists() && cache_looks_complete(&dest, track.duration_secs) {
                if play_when_ready {
                    let _ = tx.send(Msg::StreamReady { key: key.clone(), track, path: dest });
                } else {
                    let _ = tx.send(Msg::Preloaded { key: key.clone(), path: dest });
                }
                return;
            }
            send_prog(0.2, "Buffering audio…");
            let tx2 = tx.clone();
            let key2 = key.clone();
            let r = ytm::download_url_to(&url, &dest, &move |f: f32| {
                let _ = tx2.send(Msg::StreamProgress { key: key2.clone(), frac: 0.2 + f * 0.75, phase: "Buffering audio…".into() });
            });
            match r {
                Ok(_) => {
                    if play_when_ready {
                        let _ = tx.send(Msg::StreamReady { key: key.clone(), track, path: dest });
                    } else {
                        let _ = tx.send(Msg::Preloaded { key: key.clone(), path: dest });
                    }
                }
                Err(e) => { let _ = tx.send(Msg::StreamError { key: key.clone(), error: format!("Download failed: {}", e) }); }
            }
        });
    }

    pub fn start_download(&mut self, track: Track) {
        let key = track.key();
        if self.download_progress.contains_key(&key) { return; }
        if let Some(p) = self.db.downloads.get(&key).cloned() {
            if p.exists() { self.toast("Already downloaded".into()); return; }
        }
        if track.is_local_only() { self.toast("Local files are already on your device".into()); return; }
        self.download_progress.insert(key.clone(), 0.0);
        let tx = self.msg_tx.clone();
        let dl_dir = store::download_dir(&self.db);
        let _ = std::fs::create_dir_all(&dl_dir);
        let auto_ytdlp = self.db.settings.auto_ytdlp;
        std::thread::spawn(move || {
            let send = |m: Msg| { let _ = tx.send(m); };
            let video_id = track.id.clone();
            // Prefer yt-dlp MP3 when available (tagged), else direct m4a download.
            let dest_base = dl_dir.join(format!("{} - {}", sanitize(&track.artist), sanitize(&track.title)));
            let helper = ytm::find_ytdlp().or_else(|| if auto_ytdlp { ytm::download_ytdlp().ok() } else { None });
            if let Some(h) = &helper {
                // yt-dlp -o with %(ext)s template
                let tmpl = format!("{}.%(ext)s", dest_base.display());
                let url = format!("https://music.youtube.com/watch?v={}", video_id);
                let out = std::process::Command::new(h)
                    .args(["-x", "--audio-format", "mp3", "--audio-quality", "0", "--no-playlist", "--embed-thumbnail", "--add-metadata", "-o", &tmpl, &url])
                    .output();
                if let Ok(out) = out {
                    if out.status.success() {
                        // find the produced file (name = dest_base + "." + ext)
                        let stem = dest_base.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                        let found = std::fs::read_dir(&dl_dir).ok()
                            .and_then(|rd| rd.flatten().find_map(|e| {
                                let p = e.path();
                                let is_mp3 = p.extension().map(|x| x == "mp3").unwrap_or(false);
                                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                                if is_mp3 && fname.starts_with(&stem) { Some(p) } else { None }
                            }));
                        if let Some(p) = found {
                            send(Msg::DownloadDone { key: key.clone(), track: track.clone(), path: p });
                            return;
                        }
                    }
                }
            }
            // direct stream download
            let mut url = ytm::resolve_stream_url(&video_id);
            if url.is_err() {
                if let Some(h) = ytm::find_ytdlp() {
                    url = ytm::ytdlp_stream_url(&h, &video_id);
                }
            }
            match url {
                Ok(u) => {
                    let ext = ytm::ext_for_url(&u);
                    let dest = dl_dir.join(format!("{} - {}.{}", sanitize(&track.artist), sanitize(&track.title), ext));
                    let tx2 = tx.clone();
                    let k2 = key.clone();
                    match ytm::download_url_to(&u, &dest, &move |f| {
                        let _ = tx2.send(Msg::DownloadProgress { key: k2.clone(), frac: f });
                    }) {
                        Ok(_) => send(Msg::DownloadDone { key, track, path: dest }),
                        Err(e) => send(Msg::DownloadError { key: key.clone(), error: e }),
                    }
                }
                Err(e) => send(Msg::DownloadError { key, error: format!("{} (install the yt-dlp helper in Settings for reliable downloads)", e) }),
            }
        });
    }

    // ---------- playback ----------
    pub fn playable_path(&self, track: &Track) -> Option<PathBuf> {
        if let Some(p) = &track.local_path {
            if p.exists() { return Some(p.clone()); }
        }
        if let Some(p) = self.db.downloads.get(&track.key()) {
            if p.exists() { return Some(p.clone()); }
        }
        if !track.id.is_empty() {
            for ext in ["m4a", "webm", "opus", "mp3"] {
                let p = store::cache_file_for(&track.id, ext);
                if p.exists() && cache_looks_complete(&p, track.duration_secs) {
                    return Some(p);
                }
            }
        }
        None
    }

    fn finalize_history(&mut self, completed: bool) {
        let Some(track) = self.current.clone() else { return };
        if self.accum_listen_secs > 3.0 {
            let pos_ratio = if self.engine_dur > 0.0 { self.engine_pos / self.engine_dur } else { 0.0 };
            let ev = models::PlayEvent {
                key: track.key(), title: track.title.clone(), artist: track.artist.clone(),
                album: track.album.clone(), thumb: track.thumb.clone(), started_at: self.play_started_unix,
                listened_secs: self.accum_listen_secs as u64,
                completed: completed || pos_ratio > 0.8,
            };
            let was_completed = ev.completed;
            self.db.history.push(ev);
            if self.db.history.len() > 5000 {
                let excess = self.db.history.len() - 5000;
                self.db.history.drain(0..excess);
            }
            // Last.fm scrobble when we've actually listened
            if self.db.settings.lastfm_enabled && (self.accum_listen_secs > 30.0 || was_completed) {
                let (u, k, s) = (self.db.settings.lastfm_username.clone(), self.db.settings.lastfm_api_key.clone(), self.db.settings.lastfm_shared_secret.clone());
                let t2 = track.clone();
                let tx = self.msg_tx.clone();
                let ts = self.play_started_unix;
                std::thread::spawn(move || {
                    let r = ytm::lastfm_scrobble(&u, &k, &s, &t2, ts)
                        .map_err(|e| format!("Last.fm: {}", e));
                    let _ = tx.send(Msg::ScrobbleDone(r));
                });
            }
            // ListenBrainz (token-based, no OAuth dance)
            if self.db.settings.listenbrainz_enabled && !self.db.settings.listenbrainz_token.is_empty()
                && (self.accum_listen_secs > 30.0 || was_completed)
            {
                let token = self.db.settings.listenbrainz_token.clone();
                let t2 = track.clone();
                let tx = self.msg_tx.clone();
                let ts = self.play_started_unix;
                std::thread::spawn(move || {
                    let r = ytm::listenbrainz_scrobble(&token, &t2, ts)
                        .map_err(|e| format!("ListenBrainz: {}", e));
                    let _ = tx.send(Msg::ScrobbleDone(r));
                });
            }
        }
        self.accum_listen_secs = 0.0;
        self.last_pos_poll = 0.0;
        self.save();
    }

    pub fn play_track(&mut self, track: Track, queue_context: Option<Vec<Track>>) {
        // finalize previous
        let prev_key = self.current.as_ref().map(|t| t.key());
        if prev_key.as_deref() != Some(track.key().as_str()) {
            self.finalize_history(false);
        }
        if let Some(q) = queue_context {
            self.queue = q;
        }
        if self.queue.is_empty() {
            self.queue = vec![track.clone()];
        }
        if let Some(pos) = self.queue.iter().position(|t| t.key() == track.key()) {
            self.queue_index = Some(pos);
        }
        self.current = Some(track.clone());
        if track.duration_secs > 0 { self.engine_dur = track.duration_secs as f32; }
        self.pending_play_key = Some(track.key());
        self.pending_seek = None;
        self.lyrics = Vec::new();
        self.translations = Vec::new();
        self.lyrics_error = None;
        self.lyric_offset = 0.0;
        self.last_scrolled_line = -1;
        self.finished_handled_for.clear();
        self.ab_a = None; self.ab_b = None;
        if let Some(e) = &self.engine { e.set_ab_loop(None); }

        if let Some(path) = self.playable_path(&track) {
            self.start_engine_play(&track, path);
        } else if track.is_local_only() {
            self.toast("File not found (moved or deleted?)".into());
        } else {
            self.resolve_frac = 0.05;
            self.resolve_phase = "Finding stream…".into();
            self.spawn_resolve(track.clone(), true);
        }
        self.fetch_lyrics_for(&track);
        self.update_discord(true);
    }

    fn start_engine_play(&mut self, track: &Track, path: PathBuf) {
        self.pending_play_key = None;
        self.play_started_unix = store::u64_now();
        self.accum_listen_secs = 0.0;
        self.last_pos_poll = 0.0;
        self.engine_error = None;
        let dur = track.duration_secs as f32;
        if let Some(e) = &self.engine {
            e.load(path, dur, true);
        } else {
            self.toast("No audio engine available".into());
        }
        if let Some(seek) = self.pending_seek.take() {
            if let Some(e) = &self.engine { e.seek(seek); }
        }
        self.engine_dur = dur;
        self.engine_pos = 0.0;
    }

    pub fn toggle_play_pause(&mut self) {
        if self.current.is_none() {
            if let Some(first) = self.queue.first().cloned() {
                self.play_track(first, None);
                return;
            }
            if let Some(t) = self.db.liked.first().cloned() {
                self.play_track(t, Some(self.db.liked.clone()));
                return;
            }
            self.toast("Pick a song to start playing".into());
            return;
        }
        if let Some(e) = &self.engine {
            // if still resolving and nothing loaded yet, just wait
            if e.snapshot().2 == 0.0 && self.pending_play_key.is_some() && self.playable_path(self.current.as_ref().unwrap()).is_none() {
                return;
            }
            e.toggle_play();
        }
        self.update_discord(true);
    }

    pub fn next_track(&mut self, manual: bool) {
        if self.queue.is_empty() { return; }
        if manual {
            if self.accum_listen_secs > 5.0 && self.engine_dur > 0.0 && (self.engine_pos / self.engine_dur) < 0.5 {
                self.db.skips += 1;
                self.save();
            }
        } else if self.repeat == RepeatMode::One && self.current.is_some() {
            if let Some(e) = &self.engine { e.seek(0.0); e.play(); }
            self.finished_handled_for.clear();
            return;
        }
        let cur = self.queue_index.unwrap_or(0);
        let next_idx = if (self.shuffle || self.smart_shuffle) && self.queue.len() > 1 {
            use rand::Rng;
            let mut rng = rand::thread_rng();
            let mut n = rng.gen_range(0..self.queue.len());
            if self.smart_shuffle {
                // Smart shuffle: mostly pick songs like the current one (same artist)
                if let Some(cur_track) = self.queue.get(cur) {
                    let same: Vec<usize> = self.queue.iter().enumerate()
                        .filter(|(i, t)| *i != cur && !cur_track.artist.is_empty() && t.artist == cur_track.artist)
                        .map(|(i, _)| i)
                        .collect();
                    if !same.is_empty() && rng.gen_bool(0.65) {
                        n = same[rng.gen_range(0..same.len())];
                    }
                }
            }
            if n == cur { n = (n + 1) % self.queue.len(); }
            n
        } else {
            cur + 1
        };
        if next_idx >= self.queue.len() {
            if manual || self.repeat == RepeatMode::All {
                if self.repeat == RepeatMode::All || manual {
                    let t = self.queue[0].clone();
                    self.play_track(t, None);
                    return;
                }
            }
            // autoplay radio
            if let Some(seed) = self.current.clone() {
                self.toast("Autoplay: finding related songs…".into());
                let tx = self.msg_tx.clone();
                std::thread::spawn(move || {
                    let q = format!("{} {} radio", seed.artist, seed.title);
                    let mut tracks = Vec::new();
                    if let Ok(r) = ytm::search(&q) {
                        tracks = r.tracks.into_iter().filter(|t| t.key() != seed.key()).take(12).collect();
                    }
                    let _ = tx.send(Msg::RadioDone(tracks));
                });
                return;
            }
            if let Some(e) = &self.engine { e.stop(); }
            return;
        }
        let t = self.queue[next_idx].clone();
        self.play_track(t, None);
    }

    pub fn prev_track(&mut self) {
        if self.engine_pos > 3.0 {
            if let Some(e) = &self.engine { e.seek(0.0); }
            return;
        }
        let cur = self.queue_index.unwrap_or(0);
        if cur == 0 { return; }
        let t = self.queue[cur - 1].clone();
        self.play_track(t, None);
    }

    /// Shuffle button cycles: off -> shuffle -> smart shuffle -> off.
    pub fn cycle_shuffle(&mut self) {
        if self.smart_shuffle {
            self.smart_shuffle = false;
            self.shuffle = false;
        } else if self.shuffle {
            self.shuffle = false;
            self.smart_shuffle = true;
        } else {
            self.shuffle = true;
        }
    }

    pub fn play_queue_index(&mut self, idx: usize) {
        if let Some(t) = self.queue.get(idx).cloned() {
            self.play_track(t, None);
        }
    }

    pub fn add_to_queue(&mut self, track: Track, next: bool) {
        if next {
            let idx = self.queue_index.map(|i| i + 1).unwrap_or(0);
            self.queue.insert(idx, track);
        } else {
            self.queue.push(track);
        }
        self.toast("Added to queue".into());
    }

    pub fn fetch_lyrics_for(&mut self, track: &Track) {
        let key = track.key();
        self.lyrics_key = key.clone();
        self.lyrics_loading = true;
        self.lyrics_error = None;
        let tx = self.msg_tx.clone();
        let track2 = track.clone();
        std::thread::spawn(move || {
            // local embedded lyrics first
            if let Some(path) = &track2.local_path {
                if let Ok(tagged) = lofty::read_from_path(path) {
                    use lofty::file::TaggedFileExt as _;
                    if let Some(tag) = tagged.primary_tag() {
                        if let Some(text) = tag.get_string(&lofty::tag::ItemKey::Lyrics) {
                            if !text.trim().is_empty() {
                                let parsed = ytm::parse_lrc(text);
                                let lines = if !parsed.is_empty() {
                                    parsed
                                } else {
                                    text.lines().enumerate().map(|(i, l)| ytm::LyricLine { time: i as f32 * 4.0, text: l.to_string() }).collect()
                                };
                                let _ = tx.send(Msg::LyricsDone { key: key.clone(), lines });
                                return;
                            }
                        }
                    }
                }
            }
            match ytm::fetch_lyrics(&track2.title, &track2.artist, &track2.album, track2.duration_secs) {
                Ok(lines) => { let _ = tx.send(Msg::LyricsDone { key: key.clone(), lines }); }
                Err(e) => { let _ = tx.send(Msg::LyricsError { key: key.clone(), error: e }); }
            }
        });
    }

    pub fn maybe_fetch_translations(&mut self) {
        if !self.db.settings.show_lyrics_translation { return; }
        if !self.translations.is_empty() || self.lyrics.is_empty() { return; }
        let texts: Vec<String> = self.lyrics.iter().map(|l| l.text.clone()).collect();
        if !texts.iter().any(|t| ytm::has_non_latin(t)) { return; }
        let key = self.lyrics_key.clone();
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            if let Ok(lines) = ytm::translate_lines(&texts) {
                let _ = tx.send(Msg::TranslationsDone { key, lines });
            }
        });
    }

    // ---------- art ----------
    pub fn texture_for_url(&mut self, ctx: &egui::Context, url: &str) -> Option<egui::TextureHandle> {
        self.texture_for_url_sized(ctx, url, 544)
    }

    pub fn texture_for_url_sized(&mut self, ctx: &egui::Context, url: &str, size: u32) -> Option<egui::TextureHandle> {
        if url.is_empty() { return None; }
        let big = crate::models::upgrade_thumb(url, size);
        if let Some(t) = self.textures.get(&big) { return Some(t.clone()); }
        if self.art_pending.contains(&big) { return None; }
        if self.art_pending.len() >= 10 { return None; } // throttle: retry next frame as slots free up
        self.art_pending.insert(big.clone());
        let tx = self.msg_tx.clone();
        let url2 = big.clone();
        std::thread::spawn(move || {
            let done = (|| -> Option<egui::ColorImage> {
                let resp = ytm::client().get(&url2).send().ok()?;
                let bytes = resp.bytes().ok()?;
                let img = image::load_from_memory(&bytes).ok()?;
                let img = img.thumbnail(size, size).to_rgba8();
                let (w, h) = (img.width() as usize, img.height() as usize);
                Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &img.into_raw()))
            })();
            match done {
                Some(image) => { let _ = tx.send(Msg::ArtDone { key: url2, image }); }
                None => { let _ = tx.send(Msg::ArtFailed { key: url2 }); }
            }
        });
        let _ = ctx;
        None
    }

    pub fn art_key_for_track(track: &Track) -> Option<String> {
        if !track.thumb.is_empty() {
            return Some(crate::models::upgrade_thumb(&track.thumb, 544));
        }
        if let Some(p) = &track.local_path {
            return Some(format!("cover:{}", make_fnv(&p.display().to_string())));
        }
        None
    }

    /// Ambient gradient colours (top, mid, bottom) derived from the current
    /// track's artwork, darkened toward the theme background — like the
    /// pink/red wash in the reference UI.
    pub fn ambient_colors(&self) -> Option<(egui::Color32, egui::Color32, egui::Color32)> {
        let track = self.current.as_ref()?;
        let key = Self::art_key_for_track(track)?;
        let base = key.split("=w").next().unwrap_or(&key).to_string();
        let c = *self.ambient_by_key.get(&key).or_else(|| self.ambient_by_key.get(&base))?;
        let bg = self.theme.bg;
        let top = widgets::lerp_rgb(c, [10, 6, 12], 0.26);
        let mid = widgets::lerp_rgb(c, bg, 0.64);
        let bottom = widgets::accent(bg);
        Some((top, mid, bottom))
    }

    pub fn texture_for_track_sized(&mut self, ctx: &egui::Context, track: &Track, size: u32) -> Option<egui::TextureHandle> {
        if !track.thumb.is_empty() {
            return self.texture_for_url_sized(ctx, &track.thumb, size);
        }
        self.texture_for_track(ctx, track)
    }

    pub fn texture_for_track(&mut self, ctx: &egui::Context, track: &Track) -> Option<egui::TextureHandle> {
        if !track.thumb.is_empty() {
            return self.texture_for_url(ctx, &track.thumb);
        }
        if let Some(path) = &track.local_path {
            let key = format!("cover:{}", make_fnv(&path.display().to_string()));
            if let Some(t) = self.textures.get(&key) { return Some(t.clone()); }
            if self.art_pending.contains(&key) { return None; }
            if self.art_pending.len() >= 10 { return None; }
            self.art_pending.insert(key.clone());
            let tx = self.msg_tx.clone();
            let p = path.clone();
            std::thread::spawn(move || {
                let mut sent = false;
                if let Some(cover) = store::extract_cover(&p) {
                    if let Ok(bytes) = std::fs::read(&cover) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let img = img.thumbnail(544, 544).to_rgba8();
                            let (w, h) = (img.width() as usize, img.height() as usize);
                            let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &img.into_raw());
                            let _ = tx.send(Msg::ArtDone { key: key.clone(), image });
                            sent = true;
                        }
                    }
                }
                if !sent {
                    let _ = tx.send(Msg::ArtFailed { key: key.clone() });
                }
            });
            return None;
        }
        let _ = ctx;
        None
    }

    pub fn update_discord(&mut self, force: bool) {
        if !self.db.settings.discord_enabled { return; }
        let Some(track) = self.current.clone() else { return };
        let key = track.key();
        let now = Instant::now();
        if !force && key == self.last_discord_key && now.duration_since(self.last_discord_update) < Duration::from_secs(15) {
            return;
        }
        self.last_discord_key = key;
        self.last_discord_update = now;
        let paused = self.engine.as_ref().map(|e| e.paused()).unwrap_or(true);
        let state = if track.album.is_empty() { track.kind_label().to_string() } else { track.album.clone() };
        let url = if track.id.is_empty() { String::new() } else { format!("https://music.youtube.com/watch?v={}", track.id) };
        self.discord.update(&track.title, &state, self.engine_pos, self.engine_dur, paused, &url);
    }

    pub fn create_playlist(&mut self, name: String, tracks: Vec<Track>) -> usize {
        let id = format!("pl_{}", store::u64_now());
        self.db.playlists.push(Playlist { id, name, tracks, created_at: store::u64_now() });
        self.save();
        self.db.playlists.len() - 1
    }

    pub fn toggle_like(&mut self, track: &Track) {
        self.db.toggle_like(track);
        self.save();
    }

    pub fn go_back(&mut self) {
        if self.nav_index > 0 {
            self.nav_index -= 1;
            self.nav_in_progress = true;
            self.page = self.nav_history[self.nav_index].clone();
        }
    }
    pub fn go_forward(&mut self) {
        if self.nav_index + 1 < self.nav_history.len() {
            self.nav_index += 1;
            self.nav_in_progress = true;
            self.page = self.nav_history[self.nav_index].clone();
        }
    }
    pub fn can_back(&self) -> bool { self.nav_index > 0 }
    pub fn can_forward(&self) -> bool { self.nav_index + 1 < self.nav_history.len() }

    pub fn refresh_current(&mut self) {
        match self.page.clone() {
            Page::Home => { self.home = None; self.load_home(); }
            Page::Explore => { self.explore = None; self.load_explore(); }
            Page::Search => {
                let q = self.search_query.clone();
                if !q.trim().is_empty() { self.do_search(q); }
            }
            Page::Browse { id, is_artist } => {
                self.browse_cache.remove(&id);
                self.open_browse(&id, is_artist);
            }
            _ => {}
        }
    }

    // ---------- per-frame tick ----------
    fn tick(&mut self, ctx: &egui::Context) {
        // navigation history tracking (back/forward buttons in the top bar)
        if self.page != self.last_seen_page {
            if self.nav_in_progress {
                self.nav_in_progress = false;
            } else {
                self.nav_history.truncate(self.nav_index + 1);
                if self.nav_history.last() != Some(&self.page) {
                    self.nav_history.push(self.page.clone());
                }
                self.nav_index = self.nav_history.len().saturating_sub(1);
            }
            self.last_seen_page = self.page.clone();
        }
        // messages
        loop {
            match self.msg_rx.try_recv() {
                Ok(Msg::SearchDone { query: _, results }) => {
                    self.search_results = Some(results);
                    self.search_loading = false;
                }
                Ok(Msg::HomeDone(r)) => {
                    self.home_loading = false;
                    match r {
                        Ok(mut p) => {
                            if p.tracks.is_empty() && !self.home_fill_buffer.is_empty() {
                                p.tracks = std::mem::take(&mut self.home_fill_buffer);
                            }
                            let needs_fill = p.tracks.is_empty()
                                && p.shelves.iter().all(|s| s.tracks.is_empty());
                            self.home = Some(p);
                            self.home_error = None;
                            if needs_fill {
                                self.spawn_home_fill();
                            }
                        }
                        Err(e) => { self.home_error = Some(e); }
                    }
                }
                Ok(Msg::HomeTracksDone(tracks)) => {
                    if tracks.is_empty() {
                        // allow a later retry (cooldown is enforced in spawn_home_fill)
                        self.home_fill_tried = false;
                    }
                    if !tracks.is_empty() {
                        let mut applied = false;
                        if let Some(h) = &mut self.home {
                            if h.tracks.is_empty() {
                                h.tracks = tracks.clone();
                                applied = true;
                            }
                        }
                        if !applied {
                            self.home_fill_buffer = tracks;
                        }
                    }
                }
                Ok(Msg::ExploreDone(r)) => {
                    self.explore_loading = false;
                    if let Ok(p) = r { self.explore = Some(p); }
                }
                Ok(Msg::BrowseDone { id, page, is_artist: _ }) => {
                    self.browse_loading = false;
                    match page {
                        Ok(p) => {
                            self.browse_cache.insert(id.clone(), p.clone());
                            if matches!(self.page, Page::Browse { id: ref pid, .. } if *pid == id) {
                                self.current_browse = Some(p);
                            }
                        }
                        Err(e) => {
                            self.toast(format!("Could not load page: {}", e));
                            self.current_browse = None;
                        }
                    }
                }
                Ok(Msg::RadioDone(tracks)) => {
                    if tracks.is_empty() {
                        if let Some(e) = &self.engine { e.stop(); }
                    } else {
                        let cur_key = self.current.as_ref().map(|t| t.key());
                        for t in &tracks {
                            if !self.queue.iter().any(|x| x.key() == t.key()) {
                                self.queue.push(t.clone());
                            }
                        }
                        if let Some(next) = self.queue.iter().find(|t| Some(t.key()) != cur_key).cloned() {
                            // find the first radio track in queue order after current index
                            let start = self.queue_index.map(|i| i + 1).unwrap_or(0);
                            if let Some(t) = self.queue.get(start).cloned() {
                                self.play_track(t, None);
                            } else if let Some(t) = self.queue.iter().find(|x| tracks.iter().any(|r| r.key() == x.key())).cloned() {
                                self.play_track(t, None);
                            } else {
                                self.play_track(next, None);
                            }
                        }
                    }
                }
                Ok(Msg::LyricsDone { key, lines }) => {
                    if key == self.lyrics_key {
                        self.lyrics = lines;
                        self.lyrics_loading = false;
                        self.lyrics_error = None;
                        self.translations = Vec::new();
                        self.last_scrolled_line = -1;
                        self.maybe_fetch_translations();
                    }
                }
                Ok(Msg::LyricsError { key, error }) => {
                    if key == self.lyrics_key {
                        self.lyrics_loading = false;
                        self.lyrics_error = Some(error);
                    }
                }
                Ok(Msg::TranslationsDone { key, lines }) => {
                    if key == self.lyrics_key { self.translations = lines; }
                }
                Ok(Msg::ArtFailed { key }) => {
                    self.art_pending.remove(&key);
                }
                Ok(Msg::ArtDone { key, image }) => {
                    self.art_pending.remove(&key);
                    // compute dominant/vibrant colour for the ambient gradient background
                    {
                        let mut sum = [0u64; 3];
                        let mut vsum = [0f32; 3];
                        let mut vw = 0f32;
                        let mut cnt = 0u64;
                        for px in image.pixels.iter().step_by(16) {
                            let c = [px.r(), px.g(), px.b()];
                            for i in 0..3 { sum[i] += c[i] as u64; }
                            cnt += 1;
                            let mx = *c.iter().max().unwrap_or(&0) as f32;
                            let mn = *c.iter().min().unwrap_or(&0) as f32;
                            let sat = mx - mn;
                            let w = sat * sat * (1.0 + mx / 255.0);
                            for i in 0..3 { vsum[i] += c[i] as f32 * w; }
                            vw += w;
                        }
                        if cnt > 0 {
                            let avg = [ (sum[0]/cnt) as u8, (sum[1]/cnt) as u8, (sum[2]/cnt) as u8 ];
                            let chosen = if vw > 1.0 {
                                let vib = [ (vsum[0]/vw) as u8, (vsum[1]/vw) as u8, (vsum[2]/vw) as u8 ];
                                let mx = *vib.iter().max().unwrap();
                                let mn = *vib.iter().min().unwrap();
                                if mx - mn > 36 { vib } else { avg }
                            } else { avg };
                            if self.ambient_by_key.len() > 60 {
                                if let Some(k) = self.ambient_by_key.keys().next().cloned() {
                                    self.ambient_by_key.remove(&k);
                                }
                            }
                            self.ambient_by_key.insert(key.clone(), chosen);
                            let base = key.split("=w").next().unwrap_or(&key).to_string();
                            self.ambient_by_key.insert(base, chosen);
                        }
                    }
                    let tex = ctx.load_texture(key.clone(), image, egui::TextureOptions::default());
                    self.textures.insert(key, tex);
                    if self.textures.len() > 120 {
                        // evict oldest-ish (arbitrary) to bound memory
                        if let Some(k) = self.textures.keys().next().cloned() { self.textures.remove(&k); }
                    }
                }
                Ok(Msg::StreamProgress { key, frac, phase }) => {
                    if self.pending_play_key.as_deref() == Some(key.as_str()) {
                        self.resolve_frac = frac;
                        self.resolve_phase = phase;
                    }
                }
                Ok(Msg::StreamReady { key, track, path }) => {
                    if self.pending_play_key.as_deref() == Some(key.as_str()) {
                        self.resolve_frac = 1.0;
                        self.pending_play_key = None;
                        self.start_engine_play(&track, path);
                        self.update_discord(true);
                    }
                }
                Ok(Msg::Preloaded { key, path: _ }) => {
                    self.preloading_for.remove(&key);
                }
                Ok(Msg::StreamError { key, error }) => {
                    self.preloading_for.remove(&key);
                    if self.pending_play_key.as_deref() == Some(key.as_str()) {
                        self.pending_play_key = None;
                        self.resolve_phase.clear();
                        self.toast(error);
                    }
                }
                Ok(Msg::DownloadProgress { key, frac }) => {
                    self.download_progress.insert(key, frac);
                }
                Ok(Msg::DownloadDone { key, track, path }) => {
                    self.db.downloads.insert(key.clone(), path.clone());
                    self.download_progress.remove(&key);
                    // refresh track local path in liked/queue copies
                    for t in self.db.liked.iter_mut() { if t.key() == key { t.local_path = Some(path.clone()); } }
                    let _ = &track;
                    self.save();
                    self.toast(format!("Downloaded: {}", track.title));
                }
                Ok(Msg::DownloadError { key, error }) => {
                    self.download_progress.remove(&key);
                    self.toast(format!("Download failed: {}", error));
                }
                Ok(Msg::YtDlpDone(r)) => {
                    match r {
                        Ok(p) => {
                            self.ytdlp_status = format!("Ready ({})", p.display());
                            self.toast("yt-dlp helper installed".into());
                        }
                        Err(e) => {
                            self.ytdlp_status = format!("Failed: {}", e);
                            self.toast(format!("yt-dlp download failed: {}", e));
                        }
                    }
                }
                Ok(Msg::SpotifyDone { matched, failed }) => {
                    self.spotify_loading = false;
                    let name = format!("Spotify Import ({})", matched.len());
                    let idx = self.create_playlist(name, matched.clone());
                    self.toast(format!("Imported {} songs from Spotify ({} could not be matched)", matched.len(), failed));
                    self.page = Page::Playlist(idx);
                }
                Ok(Msg::LocalScanDone(tracks)) => {
                    self.local_loading = false;
                    self.local_tracks = tracks;
                }
                Ok(Msg::Toast(m)) => self.toast(m),
                Ok(Msg::ScrobbleDone(r)) => {
                    if let Err(e) = r {
                        self.toast(e);
                    }
                }
                Ok(Msg::UpdateCheckDone(r)) => {
                    self.update_checking = false;
                    match r {
                        Ok(Some((tag, url))) => {
                            self.update_available = Some((tag.clone(), url));
                            self.toast(format!("Wave Music {} is available — see Settings › About", tag));
                        }
                        Ok(None) => {
                            if self.update_check_manual {
                                self.toast(format!("Wave Music is up to date (v{})", env!("CARGO_PKG_VERSION")));
                            }
                        }
                        Err(e) => {
                            if self.update_check_manual {
                                self.toast(format!("Update check failed: {}", e));
                            }
                        }
                    }
                    self.update_check_manual = false;
                }
                Ok(Msg::UpdateDownloadProgress(f)) => {
                    self.update_progress = Some(f);
                }
                Ok(Msg::UpdateDownloadDone(path)) => {
                    self.update_progress = None;
                    self.update_downloaded = Some(path);
                    self.toast("Update downloaded — click Restart to update".into());
                }
                Ok(Msg::UpdateDownloadFailed(e)) => {
                    self.update_progress = None;
                    self.toast(format!("Update download failed: {}", e));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }

        // engine snapshot + listen accounting
        let mut finished_now = false;
        let mut new_engine_error: Option<String> = None;
        if let Some(e) = &self.engine {
            let (state, pos, dur, finished) = e.snapshot();
            self.engine_state = state;
            if !self.scrubbing {
                self.engine_pos = pos;
            }
            if dur > 0.0 { self.engine_dur = dur; }
            if let Ok(g) = e.shared.lock() {
                if let Some(s) = &g.error {
                    if self.engine_error.as_deref() != Some(s.as_str()) {
                        new_engine_error = Some(s.clone());
                    }
                }
            }
            let playing = state == PlayState::Playing || (state == PlayState::Loading && !e.paused());
            if playing && self.current.is_some() {
                let delta = pos - self.last_pos_poll;
                if delta > 0.0 && delta < 5.0 {
                    self.accum_listen_secs += delta;
                    self.db.total_listened_secs += delta as u64;
                }
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            self.last_pos_poll = pos;
            finished_now = finished;
            // spectrum smoothing is consumed by visualizer draw
            let _ = playing;
        }
        if let Some(s) = new_engine_error {
            self.engine_error = Some(s.clone());
            self.toast(s);
        }

        // track finished?
        if finished_now {
            if let Some(track) = self.current.clone() {
                let marker = format!("{}@{}", track.key(), self.play_started_unix);
                if self.finished_handled_for != marker {
                    self.finished_handled_for = marker;
                    let end_sleep = self.sleep_at_track_end;
                    self.finalize_history(true);
                    if end_sleep {
                        self.sleep_at_track_end = false;
                        if let Some(e) = &self.engine { e.pause(); }
                        self.toast("Sleep timer: paused at end of track".into());
                    } else {
                        self.next_track(false);
                    }
                }
            }
        }

        // preload next
        if self.db.settings.gapless_preload {
            if let (Some(idx), Some(_cur)) = (self.queue_index, self.current.clone()) {
                let next_idx = idx + 1;
                if next_idx < self.queue.len() {
                    let remaining = self.engine_dur - self.engine_pos;
                    if self.engine_dur > 0.0 && (remaining < 25.0 || self.engine_pos > self.engine_dur * 0.6) {
                        let nt = self.queue[next_idx].clone();
                        let k = nt.key();
                        if self.playable_path(&nt).is_none() && !self.preloading_for.contains(&k) && !nt.id.is_empty() {
                            self.preloading_for.insert(k);
                            self.spawn_resolve(nt, false);
                        }
                    }
                }
            }
        }

        // home feed fill retry: if the feed arrived without song rows and the
        // search-fill hasn't been tried (or raced), trigger it once per load
        if !self.home_loading {
            let needs = self.home.as_ref().map(|h| {
                h.tracks.is_empty() && h.shelves.iter().all(|s| s.tracks.is_empty())
            }).unwrap_or(false);
            if needs {
                self.spawn_home_fill();
            }
        }

        // sleep timer
        if let Some(deadline) = self.sleep_deadline {
            if Instant::now() >= deadline {
                self.sleep_deadline = None;
                if let Some(e) = &self.engine { e.pause(); }
                self.toast("Sleep timer finished".into());
            }
        }

        // discord periodic
        if self.db.settings.discord_enabled {
            if self.last_discord_update.elapsed() > Duration::from_secs(15) {
                self.update_discord(false);
            }
        }

        // toasts expiry
        self.toasts.retain(|(_, t)| t.elapsed() < Duration::from_secs(5));

        // keyboard shortcuts (not while typing)
        if !ctx.wants_keyboard_input() {
            let (space, next_k, prev_k, vol_up, vol_down, l_key, esc) = ctx.input(|i| (
                i.key_pressed(egui::Key::Space),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowUp),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::Escape),
            ));
            if space {
                // avoid toggling when a button has focus activation via space on same press? egui buttons use click, fine.
                self.toggle_play_pause();
            } else if next_k {
                self.next_track(true);
            } else if prev_k {
                self.prev_track();
            } else if vol_up {
                self.db.settings.volume = (self.db.settings.volume + 0.05).min(1.0);
                self.sync_engine_fx(); self.save();
            } else if vol_down {
                self.db.settings.volume = (self.db.settings.volume - 0.05).max(0.0);
                self.sync_engine_fx(); self.save();
            } else if l_key && self.page != Page::Settings {
                self.page = if self.page == Page::NowPlaying { Page::Home } else { Page::NowPlaying };
            } else if esc {
                if self.page == Page::NowPlaying { self.page = Page::Home; }
            }
        }

        // drag & drop files
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect()
        });
        if !dropped.is_empty() {
            let mut added = Vec::new();
            for p in dropped {
                if p.is_dir() {
                    if !self.db.settings.local_music_dirs.contains(&p) {
                        self.db.settings.local_music_dirs.push(p.clone());
                    }
                } else {
                    added.push(store::track_from_file(&p));
                    if let Some(parent) = p.parent() {
                        let pb = parent.to_path_buf();
                        if !self.db.settings.local_music_dirs.contains(&pb) {
                            self.db.settings.local_music_dirs.push(pb);
                        }
                    }
                }
            }
            self.local_dirs_text = self.db.settings.local_music_dirs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
            self.save();
            self.scan_local();
            if !added.is_empty() {
                self.local_tracks.extend(added.iter().cloned());
                self.toast(format!("Added {} local file(s). Drop MP3/FLAC/M4A onto the app anytime.", added.len()));
                let first = added[0].clone();
                let q = self.local_tracks.clone();
                self.play_track(first, Some(q));
            } else {
                self.toast("Folder added to local library".into());
            }
        }
    }

    fn import_spotify(&mut self) {
        let url = self.spotify_url.trim().to_string();
        if !url.contains("spotify.com") {
            self.toast("Paste a public Spotify playlist, album or track link".into());
            return;
        }
        self.spotify_loading = true;
        let tx = self.msg_tx.clone();
        std::thread::spawn(move || {
            match ytm::spotify_tracks(&url) {
                Ok(placeholders) => {
                    let mut matched = Vec::new();
                    let mut failed = 0usize;
                    for ph in &placeholders {
                        let q = format!("{} {}", ph.artist, ph.title);
                        match ytm::search(&q) {
                            Ok(r) => {
                                if let Some(t) = r.tracks.into_iter().find(|t| t.kind == TrackKind::Song || t.kind == TrackKind::Video) {
                                    matched.push(t);
                                } else { failed += 1; }
                            }
                            Err(_) => failed += 1,
                        }
                        if matched.len() + failed >= 200 { break; }
                    }
                    let _ = tx.send(Msg::SpotifyDone { matched, failed });
                }
                Err(e) => {
                    let _ = tx.send(Msg::Toast(format!("Spotify import failed: {}", e)));
                    let _ = tx.send(Msg::SpotifyDone { matched: Vec::new(), failed: 0 });
                }
            }
        });
    }
}

pub fn cache_looks_complete(path: &PathBuf, duration_secs: u64) -> bool {
    let len = path.metadata().map(|m| m.len()).unwrap_or(0);
    if len < 10_000 { return false; }
    if duration_secs > 0 {
        // complete audio at >=48 kbps is at least duration*6000 bytes; partial downloads fall below this
        len >= duration_secs.saturating_mul(6000)
    } else {
        true
    }
}

/// Paint the album-art ambient background (blurred oversized artwork under a
/// darkening gradient) into the current Ui's clip rect. No-op when nothing plays.
pub fn paint_ambient_bg(ui: &mut egui::Ui, app: &mut WaveApp) {
    let Some(track) = app.current.clone() else { return };
    let rect = ui.clip_rect();
    if let Some(tex) = app.texture_for_track(ui.ctx(), &track) {
        let t = ui.ctx().input(|i| i.time) as f32;
        let expand = 90.0 + (t * 0.45).sin() * 16.0;
        let big = rect.expand(expand.max(40.0));
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().with_clip_rect(rect).image(tex.id(), big, uv, egui::Color32::from_white_alpha(150));
    }
    if let Some((top, mid, bottom)) = app.ambient_colors() {
        widgets::paint_gradient_alpha(ui.painter(), rect, top, mid, bottom, 92, 176, 246);
    }
}

pub fn sanitize(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' || c == '.' { c } else { '_' }).collect();
    let t = cleaned.trim();
    if t.is_empty() { "track".to_string() } else { t.to_string() }
}

impl Track {
    pub fn kind_label(&self) -> String {
        match self.kind {
            TrackKind::Song => "Song".to_string(),
            TrackKind::Video => "Video".to_string(),
            TrackKind::Podcast => "Podcast".to_string(),
        }
    }
}

impl eframe::App for WaveApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // record the final song's listening time before shutdown
        self.finalize_history(false);
        store::save_db(&self.db);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);

        if self.db.settings.mini_player {
            playerbar::render_mini(self, ctx);
            self.render_toasts(ctx);
            return;
        }

        // ambient gradient (from current artwork) shows through transparent panels
        let ambient = self.ambient_colors();
        let panel_frame = if ambient.is_some() {
            egui::Frame { fill: egui::Color32::TRANSPARENT, ..Default::default() }
        } else {
            egui::Frame::default()
        };

        // top bar (logo, back/forward/refresh, search pill, account)
        egui::TopBottomPanel::top("topbar")
            .exact_height(56.0)
            .frame(panel_frame.clone())
            .show(ctx, |ui| {
                topbar::render(self, ui);
            });

        // left sidebar
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(if self.sidebar_collapsed { 78.0 } else { 232.0 })
            .frame(panel_frame.clone())
            .show(ctx, |ui| {
                pages::render_sidebar(self, ui);
            });

        // bottom player
        egui::TopBottomPanel::bottom("playerbar")
            .exact_height(78.0)
            .frame(panel_frame.clone())
            .show(ctx, |ui| {
                playerbar::render(self, ui);
            });

        if self.show_queue {
            egui::SidePanel::right("queue")
                .resizable(true)
                .default_width(320.0)
                .show(ctx, |ui| {
                    playerbar::render_queue(self, ui);
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame {
                fill: if ambient.is_some() { egui::Color32::TRANSPARENT } else { widgets::accent(self.theme.bg) },
                inner_margin: egui::Margin::same(18.0),
                ..Default::default()
            })
            .show(ctx, |ui| {
                // album-art ambient background behind browse pages (like the reference)
                if self.page != Page::NowPlaying {
                    paint_ambient_bg(ui, self);
                }
                match &self.page.clone() {
                    Page::Home => pages::render_home(self, ui),
                    Page::Explore => pages::render_explore(self, ui),
                    Page::Search => pages::render_search(self, ui),
                    Page::Library => pages::render_library(self, ui),
                    Page::Stats => pages::render_stats(self, ui),
                    Page::Settings => pages::render_settings(self, ui),
                    Page::NowPlaying => nowplaying::render(self, ui),
                    Page::Playlist(idx) => pages::render_playlist(self, ui, *idx),
                    Page::Browse { .. } => pages::render_browse(self, ui),
                }
            });

        self.render_toasts(ctx);
    }
}

impl WaveApp {
    fn render_toasts(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() { return; }
        let accent = widgets::accent(self.theme.accent);
        let panel = widgets::accent(self.theme.panel2);
        let toasts = self.toasts.clone();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -112.0))
            .show(ctx, |ui| {
                for (msg, _) in toasts {
                    let msg = msg.clone();
                    ui.push_id(&msg, |ui| {
                        egui::Frame::default()
                            .fill(panel)
                            .stroke(egui::Stroke::new(1.0, accent))
                            .rounding(10.0)
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(msg.clone()).color(egui::Color32::WHITE).size(13.0));
                            });
                    });
                    ui.add_space(6.0);
                }
            });
    }
}

#[cfg(windows)]
fn attach_parent_console() {
    // GUI-subsystem binary launched from a terminal: re-attach to the parent
    // console so --test-* println! output is visible. Harmless if there is none.
    unsafe {
        extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        let _ = AttachConsole(u32::MAX); // ATTACH_PARENT_PROCESS
    }
}
#[cfg(not(windows))]
fn attach_parent_console() {}

fn cli_test_search() -> eframe::Result<()> {
    attach_parent_console();
    let args: Vec<String> = std::env::args().collect();
    let query = args.get(2).map(|s| s.as_str()).unwrap_or("Billie Eilish Ocean Eyes");
    println!("== SEARCH: {} ==", query);
    match ytm::search(query) {
        Ok(r) => {
            println!("tracks={} cards={}", r.tracks.len(), r.cards.len());
            for t in r.tracks.iter().take(5) {
                println!("TRACK id={} kind={:?} dur={} title={:?} artist={:?} thumb={}", t.id, t.kind, t.duration_secs, t.title, t.artist, &t.thumb.chars().take(60).collect::<String>());
            }
            for c in r.cards.iter().take(3) {
                println!("CARD browse={} artist={} title={:?} sub={:?}", c.browse_id, c.is_artist, c.title, c.subtitle);
            }
            if let Some(first) = r.tracks.first() {
                println!("== LYRICS for {:?} ==", first.title);
                match ytm::fetch_lyrics(&first.title, &first.artist, &first.album, first.duration_secs) {
                    Ok(lines) => {
                        println!("lyric lines={}", lines.len());
                        for l in lines.iter().take(3) { println!("  [{:.2}] {}", l.time, l.text); }
                    }
                    Err(e) => println!("lyrics failed: {}", e),
                }
                println!("== STREAM resolve (Innertube) ==");
                match ytm::resolve_stream_url(&first.id) {
                    Ok(u) => println!("innertube url ok: {}", &u.chars().take(100).collect::<String>()),
                    Err(e) => println!("innertube failed (expected on some IPs): {}", e),
                }
            }
        }
        Err(e) => println!("SEARCH FAILED: {}", e),
    }
    println!("== HOME ==");
    match ytm::home_feed() {
        Ok(h) => {
            println!("home tracks={} shelves={} cards_total={}", h.tracks.len(), h.shelves.len(), h.shelves.iter().map(|s| s.cards.len()).sum::<usize>());
            for (i, s) in h.shelves.iter().enumerate() {
                println!("SHELF {} title={:?} tracks={} cards={} first_card={:?}", i, s.title, s.tracks.len(), s.cards.len(), s.cards.first().map(|c| c.title.clone()));
            }
        }
        Err(e) => println!("home failed: {}", e),
    }
    println!("== YT-DLP ==");
    match ytm::find_ytdlp() {
        Some(p) => {
            println!("found: {}", p.display());
            if let Some(first_id) = std::env::args().nth(3) {
                match ytm::ytdlp_stream_url(&p, &first_id) {
                    Ok(u) => println!("yt-dlp url ok: {}", &u.chars().take(100).collect::<String>()),
                    Err(e) => println!("yt-dlp failed: {}", e),
                }
            }
        }
        None => println!("not installed (app can auto-download it)"),
    }
    Ok(())
}

fn cli_test_update() -> eframe::Result<()> {
    attach_parent_console();
    let mut out = String::new();
    out.push_str(&format!("current version: v{}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!("checking https://api.github.com/repos/{}/releases/latest ...\n", UPDATE_REPO));
    match fetch_latest_release() {
        Ok(Some((tag, url))) => out.push_str(&format!("UPDATE AVAILABLE: {} -> {}\n", tag, url)),
        Ok(None) => out.push_str("up to date (or no releases published yet)\n"),
        Err(e) => out.push_str(&format!("check failed: {}\n", e)),
    }
    print!("{}", out);
    // also mirror to a file: with the GUI subsystem, stdout may go to the attached console instead of a pipe
    let _ = std::fs::write(std::env::temp_dir().join("wave-update-test.txt"), &out);
    Ok(())
}

fn cli_test_audio() -> eframe::Result<()> {
    attach_parent_console();
    let args: Vec<String> = std::env::args().collect();
    let path = PathBuf::from(args.get(2).cloned().unwrap_or_default());
    println!("== AUDIO TEST {} ==", path.display());
    let engine = match EngineHandle::new() {
        Ok(e) => e,
        Err(e) => { println!("ENGINE FAILED: {}", e); return Ok(()); }
    };
    engine.load(path.clone(), 0.0, true);
    let start = std::time::Instant::now();
    let mut seeked = false;
    let mut paused_once = false;
    let mut max_pos = 0.0f32;
    while start.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let (state, pos, dur, finished) = engine.snapshot();
        max_pos = max_pos.max(pos);
        let bands = engine.spectrum.lock().map(|b| audio::spectrum_bands(&b, 8)).unwrap_or_default();
        let peak = bands.iter().copied().fold(0.0f32, f32::max);
        println!("t={:.1}s state={:?} pos={:.2} dur={:.2} finished={} peak={:.3}", start.elapsed().as_secs_f32(), state, pos, dur, finished, peak);
        if let Some(s) = engine.shared.lock().ok().and_then(|g| g.error.clone()) {
            println!("ENGINE ERROR: {}", s);
            break;
        }
        if !seeked && pos > 2.0 {
            println!("-- seeking to 1.0s --");
            engine.seek(1.0);
            seeked = true;
        }
        if seeked && !paused_once && pos > 2.5 {
            println!("-- pausing --");
            engine.pause();
            paused_once = true;
            std::thread::sleep(std::time::Duration::from_secs(1));
            engine.play();
            println!("-- resumed --");
        }
        if finished { break; }
    }
    println!("RESULT max_pos={:.2} seeked={} paused={}", max_pos, seeked, paused_once);
    println!("{}", if max_pos > 2.0 && seeked { "AUDIO TEST PASS" } else { "AUDIO TEST CHECK" });
    Ok(())
}

fn main() -> eframe::Result<()> {
    let _first_arg = std::env::args().nth(1).unwrap_or_default();
    if _first_arg == "--test-search" { return cli_test_search(); }
    if _first_arg == "--test-update" { return cli_test_update(); }
    if _first_arg == "--test-audio" { return cli_test_audio(); }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 840.0])
            .with_min_inner_size([900.0, 600.0])
            .with_decorations(false)
            .with_title("Wave Music — YouTube Music, without the browser")
            .with_icon(std::sync::Arc::new(eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).expect("icon"))),
        ..Default::default()
    };
    eframe::run_native(
        "Wave Music",
        options,
        Box::new(|cc| {
            let mut app = WaveApp::new(cc);
            // Hidden smoke-test/demo entry points (also handy for screenshots):
            //   --demo-play "<query>" | --demo-search "<query>" | --demo-settings | --demo-stats | --demo-library
            match _first_arg.as_str() {
                "--demo-play" | "--demo-play-home" => {
                    let q = std::env::args().nth(2).unwrap_or_else(|| "Billie Eilish Ocean Eyes".to_string());
                    if let Ok(results) = ytm::search(&q) {
                        if let Some(t) = results.tracks.first().cloned() {
                            let queue = results.tracks.clone();
                            app.play_track(t, Some(queue));
                            if _first_arg != "--demo-play-home" {
                                app.page = Page::NowPlaying;
                            }
                        }
                    }
                }
                "--demo-search" => {
                    let q = std::env::args().nth(2).unwrap_or_else(|| "Billie Eilish Ocean Eyes".to_string());
                    app.do_search(q);
                }
                "--demo-collapsed" => app.sidebar_collapsed = true,
                "--demo-settings" => app.page = Page::Settings,
                "--demo-stats" => app.page = Page::Stats,
                "--demo-library" => app.page = Page::Library,
                _ => {}
            }
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )
}
