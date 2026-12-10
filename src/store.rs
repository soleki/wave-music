use crate::models::{Db, Track, TrackKind};
use lofty::prelude::*;
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    let base = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("wave-music");
    let _ = std::fs::create_dir_all(&base);
    base
}
pub fn cache_dir() -> PathBuf {
    let base = dirs::cache_dir()
        .unwrap_or_else(|| data_dir())
        .join("wave-music");
    let _ = std::fs::create_dir_all(&base);
    base
}
pub fn db_path() -> PathBuf { data_dir().join("library.json") }
pub fn cache_file_for(video_id: &str, ext: &str) -> PathBuf {
    cache_dir().join(format!("stream_{}.{}", sanitize(video_id), ext))
}
pub fn u64_now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

fn default_download_dir() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join("Music").join("Wave Downloads"))
        .unwrap_or_else(|| data_dir().join("downloads"))
}

pub fn download_dir(db: &Db) -> PathBuf {
    if db.settings.download_dir.is_empty() {
        default_download_dir()
    } else {
        PathBuf::from(&db.settings.download_dir)
    }
}

pub fn load_db() -> Db {
    let p = db_path();
    if let Ok(raw) = std::fs::read_to_string(&p) {
        if let Ok(mut db) = serde_json::from_str::<Db>(&raw) {
            if db.settings.download_dir.is_empty() {
                let _ = std::fs::create_dir_all(default_download_dir());
            }
            return db;
        }
    }
    let mut db = Db::default();
    db.settings.download_dir = default_download_dir().display().to_string();
    let _ = std::fs::create_dir_all(default_download_dir());
    db
}

pub fn save_db(db: &Db) {
    let p = db_path();
    if let Ok(raw) = serde_json::to_string_pretty(db) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, raw).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// Scan folders for playable audio files and read tags/covers (lofty).
pub fn scan_local_dirs(dirs_to_scan: &[PathBuf]) -> Vec<Track> {
    let mut out = Vec::new();
    let exts = ["mp3", "m4a", "aac", "flac", "ogg", "opus", "wav", "wma", "aiff"];
    for dir in dirs_to_scan {
        scan_dir(dir, &exts, &mut out, 0);
    }
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    out
}

fn scan_dir(dir: &Path, exts: &[&str], out: &mut Vec<Track>, depth: u32) {
    if depth > 6 || out.len() > 5000 { return; }
    let rd = match std::fs::read_dir(dir) { Ok(r) => r, Err(_) => return };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path, exts, out, depth + 1);
        } else if path.extension().and_then(|e| e.to_str())
            .map(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e))).unwrap_or(false)
        {
            out.push(track_from_file(&path));
        }
    }
}

pub fn track_from_file(path: &Path) -> Track {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string();
    let (mut title, mut artist, mut album, mut dur) = (stem.clone(), String::new(), String::new(), 0u64);
    if let Ok(tagged) = lofty::read_from_path(path) {
        dur = tagged.properties().duration().as_secs();
        if let Some(tag) = tagged.primary_tag() {
            if let Some(t) = tag.title() { if !t.is_empty() { title = t.to_string(); } }
            if let Some(a) = tag.artist() { artist = a.to_string(); }
            if let Some(a) = tag.album() { album = a.to_string(); }
        }
    }
    if artist.is_empty() {
        if let Some(pos) = title.rfind(" - ") {
            let (a, t) = title.split_at(pos);
            artist = a.to_string();
            title = t[3..].to_string();
        }
    }
    Track {
        id: String::new(), title, artist, album, duration_secs: dur,
        thumb: String::new(), kind: TrackKind::Song,
        local_path: Some(path.to_path_path_buf_fix()), artist_id: String::new(),
        browse_id: String::new(), explicit: false,
    }
}

trait PathFix { fn to_path_path_buf_fix(&self) -> PathBuf; }
impl PathFix for Path {
    fn to_path_path_buf_fix(&self) -> PathBuf { self.to_path_buf() }
}

/// Extract embedded cover art to a cache jpg and return its path (for texture loading).
pub fn extract_cover(path: &Path) -> Option<PathBuf> {
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag()?;
    let pic = tag.pictures().first()?;
    let key = format!("cover_{}", sanitize(&format!("{:x}", md5::compute(path.display().to_string()))));
    let out = cache_dir().join(format!("{}.jpg", key));
    if out.exists() { return Some(out); }
    std::fs::write(&out, pic.data()).ok()?;
    Some(out)
}

pub fn fmt_duration(secs: u64) -> String {
    if secs == 0 { return "—".into(); }
    let m = secs / 60;
    let s = secs % 60;
    if m >= 60 {
        format!("{}:{:02}:{:02}", m / 60, m % 60, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}
pub fn fmt_duration_f(secs: f32) -> String { fmt_duration(secs.max(0.0) as u64) }
