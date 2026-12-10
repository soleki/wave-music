use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TrackKind {
    Song,
    Video,
    Podcast,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    /// YouTube video id (empty for purely local files).
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: u64,
    pub thumb: String,
    pub kind: TrackKind,
    /// Local file path (local files, downloads, or stream cache).
    pub local_path: Option<PathBuf>,
    /// Artist browse id (UC...) when known, for the artist page.
    pub artist_id: String,
    /// Album / playlist browse id (MPRE..., VL...) when known.
    pub browse_id: String,
    pub explicit: bool,
}

impl Track {
    pub fn new_yt(id: impl Into<String>, title: impl Into<String>, artist: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            duration_secs: 0,
            thumb: String::new(),
            kind: TrackKind::Song,
            local_path: None,
            artist_id: String::new(),
            browse_id: String::new(),
            explicit: false,
        }
    }
    pub fn display_artist(&self) -> &str {
        if self.artist.is_empty() { "Unknown artist" } else { &self.artist }
    }
    pub fn key(&self) -> String {
        if !self.id.is_empty() {
            format!("yt:{}", self.id)
        } else if let Some(p) = &self.local_path {
            format!("file:{}", p.display())
        } else {
            format!("t:{}|{}", self.title, self.artist)
        }
    }
    pub fn is_local_only(&self) -> bool {
        self.id.is_empty() && self.local_path.is_some()
    }
    /// Bigger, square thumbnail for YouTube image URLs.
    pub fn big_thumb(&self) -> String {
        upgrade_thumb(&self.thumb, 544)
    }
}

pub fn upgrade_thumb(url: &str, size: u32) -> String {
    if url.contains("=w") && url.contains("-h") {
        let mut out = String::new();
        let mut chars = url.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '=' {
                out.push('=');
                break;
            }
            out.push(c);
        }
        // skip until 'l' suffix or end: keep trailing -..-rj style flags roughly
        // YouTube URLs look like ...=w60-h60-l90-rj — rebuild cleanly.
        let base = out.trim_end_matches('=').to_string();
        format!("{}=w{}-h{}-l90-rj", base, size, size)
    } else if url.contains("i.ytimg.com") && url.contains("/default.") {
        url.replace("/default.", "/hqdefault.")
    } else {
        url.to_string()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub theme_id: String,
    pub custom_accent: Option<[u8; 3]>,
    pub volume: f32,
    /// 10-band EQ gains in dB (31Hz..16kHz). Vec so older 5-band saves still load (padded at use).
    pub eq: Vec<f32>,
    pub eq_preset: String,
    pub reverb: f32, // 0..1
    pub speed: f32,  // 0.5 .. 1.75
    pub loudness: bool,
    pub crossfade: bool,
    pub gapless_preload: bool,
    pub sleep_timer_mins: u32, // 0 = off
    pub download_dir: String,
    pub local_music_dirs: Vec<PathBuf>,
    pub discord_enabled: bool,
    pub discord_client_id: String,
    pub lastfm_enabled: bool,
    pub lastfm_username: String,
    pub lastfm_api_key: String,
    pub lastfm_shared_secret: String,
    #[serde(default)]
    pub listenbrainz_enabled: bool,
    #[serde(default)]
    pub listenbrainz_token: String,
    #[serde(default)]
    pub hide_explicit: bool,
    #[serde(default)]
    pub prevent_clipping: bool,
    pub mini_player: bool,
    pub show_lyrics_translation: bool,
    pub romanization: bool,
    pub visualizer_style: String, // "bars" | "wave" | "orb"
    /// Auto-download the yt-dlp helper on first stream failure.
    pub auto_ytdlp: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_id: "classic".into(),
            custom_accent: None,
            volume: 0.85,
            eq: vec![0.0; 10],
            eq_preset: "Flat".into(),
            reverb: 0.0,
            speed: 1.0,
            loudness: true,
            crossfade: false,
            gapless_preload: true,
            sleep_timer_mins: 0,
            download_dir: String::new(),
            local_music_dirs: Vec::new(),
            discord_enabled: false,
            discord_client_id: String::new(),
            lastfm_enabled: false,
            lastfm_username: String::new(),
            lastfm_api_key: String::new(),
            lastfm_shared_secret: String::new(),
            listenbrainz_enabled: false,
            listenbrainz_token: String::new(),
            hide_explicit: false,
            prevent_clipping: true,
            mini_player: false,
            show_lyrics_translation: false,
            romanization: true,
            visualizer_style: "bars".into(),
            auto_ytdlp: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayEvent {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(default)]
    pub thumb: String,
    pub started_at: i64,     // unix
    pub listened_secs: u64,  // accumulated while it was current
    pub completed: bool,     // reached >80% or ended naturally
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Db {
    pub liked: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub history: Vec<PlayEvent>,
    /// key -> local downloaded file path
    pub downloads: HashMap<String, PathBuf>,
    pub followed_artists: Vec<(String, String)>, // (browse_id, name)
    #[serde(default)]
    pub disliked: Vec<String>, // track keys the user disliked
    pub total_listened_secs: u64,
    pub skips: u64,
    pub settings: Settings,
    #[serde(default)]
    pub custom_themes: Vec<crate::themes::Theme>,
}

impl Db {
    pub fn liked_keys(&self) -> Vec<String> {
        self.liked.iter().map(|t| t.key()).collect()
    }
    pub fn is_liked(&self, t: &Track) -> bool {
        let k = t.key();
        self.liked.iter().any(|x| x.key() == k)
    }
    pub fn toggle_like(&mut self, t: &Track) {
        let k = t.key();
        if let Some(pos) = self.liked.iter().position(|x| x.key() == k) {
            self.liked.remove(pos);
        } else {
            self.liked.insert(0, t.clone());
        }
    }
}
