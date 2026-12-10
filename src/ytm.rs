//! YouTube Music Innertube client (search/browse), stream resolution
//! (Innertube player clients, then yt-dlp helper), LRCLib synced lyrics,
//! downloads, Last.fm scrobbling and Spotify-embed playlist import.

use crate::models::{Track, TrackKind};
use serde_json::Value;
use std::io::Read as _;
use std::path::PathBuf;
use std::time::Duration;

pub const API_KEY: &str = "AIzaSyC9XL3ZjWdwXeqylWv9-m6tb_29JKc9bU9";
pub const ANDROID_KEY: &str = "AIzaSyA8eiZmM1FaDVjRy-df2KTyQ_vz_yYM39w";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";

#[derive(Clone, Debug, Default)]
pub struct ResultCard {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub thumb: String,
    pub is_artist: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub cards: Vec<ResultCard>,
}

#[derive(Clone, Debug, Default)]
pub struct Shelf {
    pub title: String,
    pub tracks: Vec<Track>,
    pub cards: Vec<ResultCard>,
}

#[derive(Clone, Debug, Default)]
pub struct BrowsePage {
    pub title: String,
    pub subtitle: String,
    pub thumb: String,
    pub shelves: Vec<Shelf>,
    pub tracks: Vec<Track>,
}

pub fn client() -> reqwest::blocking::Client {
    // Shared client: connection pooling/reuse across all requests (search, art, streams).
    // Building a new Client per request meant a fresh TLS handshake for every thumbnail.
    static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(35))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new())
    }).clone()
}

fn web_context() -> Value {
    serde_json::json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20250618.01.00",
            "hl": "en", "gl": "US",
            "platform": "DESKTOP",
            "originalUrl": "https://music.youtube.com"
        }
    })
}

fn post(path: &str, body: Value, key: &str) -> Result<Value, String> {
    let url = format!("https://music.youtube.com/youtubei/v1/{}?key={}&prettyPrint=false", path, key);
    let resp = client().post(&url)
        .header("Content-Type", "application/json")
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&body)
        .send()
        .map_err(|e| format!("Network error: {}", e))?;
    let status = resp.status();
    let text = resp.text().map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("YouTube Music returned HTTP {}: {}", status, truncate(&text, 160)));
    }
    serde_json::from_str(&text).map_err(|e| format!("Bad response: {}", e))
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

// ---------- JSON walking helpers ----------

pub fn runs_text(v: &Value) -> String {
    // Deep-search for the first "runs" array (flex columns wrap it two levels down),
    // falling back to the first "simpleText".
    fn find_runs(v: &Value) -> Option<String> {
        match v {
            Value::Object(m) => {
                if let Some(arr) = m.get("runs").and_then(|x| x.as_array()) {
                    let mut s = String::new();
                    for r in arr {
                        if let Some(t) = r.get("text").and_then(|x| x.as_str()) { s.push_str(t); }
                    }
                    if !s.trim().is_empty() { return Some(s.trim().to_string()); }
                }
                for x in m.values() {
                    if let Some(r) = find_runs(x) { return Some(r); }
                }
                None
            }
            Value::Array(a) => a.iter().find_map(find_runs),
            _ => None,
        }
    }
    if let Value::String(s) = v { return s.trim().to_string(); }
    fn find_simple(v: &Value) -> Option<String> {
        match v {
            Value::Object(m) => {
                if let Some(s) = m.get("simpleText").and_then(|x| x.as_str()) {
                    return Some(s.trim().to_string());
                }
                for x in m.values() {
                    if let Some(r) = find_simple(x) { return Some(r); }
                }
                None
            }
            Value::Array(a) => a.iter().find_map(find_simple),
            _ => None,
        }
    }
    find_runs(v).or_else(|| find_simple(v)).unwrap_or_default()
}

fn find_string_deep(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(m) => {
            if let Some(s) = m.get(key).and_then(|x| x.as_str()) { return Some(s.to_string()); }
            for x in m.values() {
                if let Some(s) = find_string_deep(x, key) { return Some(s); }
            }
            None
        }
        Value::Array(a) => a.iter().find_map(|x| find_string_deep(x, key)),
        _ => None,
    }
}

fn thumb_url(v: &Value) -> String {
    // deepest thumbnails array -> last url
    fn walk(v: &Value, best: &mut Option<String>) {
        match v {
            Value::Object(m) => {
                if let Some(arr) = m.get("thumbnails").and_then(|x| x.as_array()) {
                    if let Some(last) = arr.last().and_then(|x| x.get("url")).and_then(|x| x.as_str()) {
                        *best = Some(last.to_string());
                    }
                }
                for x in m.values() { walk(x, best); }
            }
            Value::Array(a) => for x in a { walk(x, best); },
            _ => {}
        }
    }
    let mut best = None;
    walk(v, &mut best);
    best.unwrap_or_default()
}

fn is_stats_run(s: &str) -> bool {
    // runs like "2.5B plays", "1.6M views" that ride along as metadata, not names
    let t = s.trim();
    let first_is_digit = t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
    first_is_digit && (t.contains("plays") || t.contains("views") || t.contains("view"))
}

fn is_duration_text(s: &str) -> bool {
    let t = s.trim();
    let parts: Vec<&str> = t.split(':').collect();
    (parts.len() == 2 || parts.len() == 3)
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && parts[parts.len() - 1].len() == 2
}

fn find_duration_in_item(item: &Value) -> u64 {
    // walk all "text" values; last run matching m:ss style wins
    let mut found = 0u64;
    fn walk(v: &Value, found: &mut u64) {
        match v {
            Value::Object(m) => {
                if let Some(t) = m.get("text").and_then(|x| x.as_str()) {
                    if is_duration_text(t) { *found = parse_duration(t); }
                }
                for x in m.values() { walk(x, found); }
            }
            Value::Array(a) => for x in a { walk(x, found); },
            _ => {}
        }
    }
    walk(item, &mut found);
    found
}

fn parse_duration(s: &str) -> u64 {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() == 2 {
        parts[0].parse::<u64>().unwrap_or(0) * 60 + parts[1].parse::<u64>().unwrap_or(0)
    } else if parts.len() == 3 {
        parts[0].parse::<u64>().unwrap_or(0) * 3600 + parts[1].parse::<u64>().unwrap_or(0) * 60 + parts[2].parse::<u64>().unwrap_or(0)
    } else { 0 }
}

/// Parse one musicResponsiveListItemRenderer into a Track (if it has a videoId).
fn parse_list_item(item: &Value) -> Option<Track> {
    let video_id = find_string_deep(item, "videoId")?;
    let flex = item.get("flexColumns")?.as_array()?;
    let title = flex.first().map(runs_text).unwrap_or_default();
    if title.is_empty() { return None; }
    let mut artist = String::new();
    let mut album = String::new();
    let mut stats_text: Option<String> = None;
    let mut kind = TrackKind::Song;
    let mut artist_id = String::new();
    if let Some(col) = flex.get(1) {
        if let Some(runs) = col.get("musicResponsiveListItemFlexColumnRenderer").and_then(|r| r.get("text")).and_then(|t| t.get("runs")).and_then(|r| r.as_array()) {
            let mut texts: Vec<String> = Vec::new();
            for r in runs {
                if let Some(t) = r.get("text").and_then(|x| x.as_str()) {
                    texts.push(t.to_string());
                    if artist_id.is_empty() {
                        if let Some(id) = find_string_deep(r, "browseId") { artist_id = id; }
                    }
                }
            }
            // e.g. ["Song", " • ", "Billie Eilish", " • ", "Album"]
            let joined: Vec<&String> = texts.iter().filter(|t| t.trim() != "•" && !t.trim().is_empty()).collect();
            if let Some(first) = joined.first() {
                match first.as_str() {
                    "Video" => kind = TrackKind::Video,
                    "Podcast" | "Episode" => kind = TrackKind::Podcast,
                    _ => {}
                }
            }
            let skip = if matches!(joined.first().map(|s| s.as_str()), Some("Song") | Some("Video") | Some("Podcast") | Some("Episode")) { 1 } else { 0 };
            // drop duration ("3:40") and view-count ("1.6M views") runs — they ride along in this column for videos
            let names: Vec<&String> = joined.iter().copied().skip(skip)
                .filter(|t| !is_duration_text(t) && !is_stats_run(t))
                .collect();
            if let Some(a) = names.first() { artist = (*a).clone(); }
            if names.len() > 1 { album = names[1].clone(); }
            // play counts ("250M plays") ride along as metadata — keep them as the
            // subtitle suffix when there's no real album, like YouTube Music shows
            stats_text = joined.iter().find(|t| is_stats_run(t)).map(|s| (*s).clone());
        }
    }
    let mut duration = 0u64;
    if let Some(col) = flex.get(2) {
        let col2 = runs_text(col);
        duration = parse_duration(&col2);
        if stats_text.is_none() && is_stats_run(&col2) {
            stats_text = Some(col2);
        }
    }
    if album.is_empty() {
        if let Some(s) = stats_text { album = s; }
    }
    if duration == 0 {
        // duration is often the last run of column 1 (videos / top results have only 2 columns)
        duration = find_duration_in_item(item);
    }
    let explicit = item.get("badges").is_some();
    Some(Track {
        id: video_id, title, artist, album, duration_secs: duration,
        thumb: thumb_url(item), kind, local_path: None, artist_id,
        browse_id: String::new(), explicit,
    })
}

fn parse_card(item: &Value) -> Option<ResultCard> {
    // musicTwoRowItemRenderer / musicResponsiveListItemRenderer album-artist-playlist cards
    let browse_id = find_string_deep(item, "browseId")
        .or_else(|| find_string_deep(item, "playlistId").map(|p| format!("VL{}", p)))?;
    if browse_id.starts_with("UC") && item.get("fixedColumns").is_none() && find_string_deep(item, "videoId").is_some() {
        return None;
    }
    let title = item.get("title").map(runs_text).unwrap_or_default();
    let title = if title.is_empty() {
        item.get("flexColumns").and_then(|f| f.as_array()).and_then(|a| a.first()).map(runs_text).unwrap_or_default()
    } else { title };
    if title.is_empty() { return None; }
    let subtitle = item.get("subtitle").map(runs_text).unwrap_or_default();
    let is_artist = browse_id.starts_with("UC") || subtitle.to_lowercase().contains("artist");
    Some(ResultCard { browse_id, title, subtitle, thumb: thumb_url(item), is_artist })
}

fn collect_items(v: &Value, tracks: &mut Vec<Track>, cards: &mut Vec<ResultCard>) {
    match v {
        Value::Object(m) => {
            if let Some(item) = m.get("musicResponsiveListItemRenderer") {
                if let Some(t) = parse_list_item(item) {
                    if !tracks.iter().any(|x| x.id == t.id && !t.id.is_empty()) { tracks.push(t); }
                } else if let Some(c) = parse_card(item) {
                    if !cards.iter().any(|x| x.browse_id == c.browse_id) { cards.push(c); }
                }
            }
            if let Some(item) = m.get("musicTwoRowItemRenderer") {
                if let Some(c) = parse_card(item) {
                    if !cards.iter().any(|x| x.browse_id == c.browse_id) { cards.push(c); }
                }
            }
            for x in m.values() { collect_items(x, tracks, cards); }
        }
        Value::Array(a) => for x in a { collect_items(x, tracks, cards); },
        _ => {}
    }
}

pub fn search(query: &str) -> Result<SearchResults, String> {
    let body = serde_json::json!({
        "context": web_context(),
        "query": query,
        "params": "EgWKAQIIAw%3D%3D"
    });
    let v = post("search", body, API_KEY)?;
    let mut out = SearchResults::default();
    collect_items(&v, &mut out.tracks, &mut out.cards);
    if out.tracks.is_empty() && out.cards.is_empty() {
        // retry without filter params
        let body2 = serde_json::json!({ "context": web_context(), "query": query });
        let v2 = post("search", body2, API_KEY)?;
        collect_items(&v2, &mut out.tracks, &mut out.cards);
    }
    Ok(out)
}

pub fn browse(browse_id: &str) -> Result<BrowsePage, String> {
    let body = serde_json::json!({
        "context": web_context(),
        "browseId": browse_id,
    });
    let v = post("browse", body, API_KEY)?;
    let mut page = BrowsePage::default();
    // header
    if let Some(h) = find_deep_key(&v, "musicPageHeaderRenderer")
        .or_else(|| find_deep_key(&v, "pageHeaderRenderer")) {
        page.title = h.get("title").map(runs_text).unwrap_or_default();
        page.subtitle = h.get("subtitle").map(runs_text).unwrap_or_default();
        page.thumb = thumb_url(h);
    }
    if let Some(h) = find_deep_key(&v, "musicDetailHeaderRenderer") {
        if page.title.is_empty() { page.title = h.get("title").map(runs_text).unwrap_or_default(); }
        if page.subtitle.is_empty() { page.subtitle = h.get("subtitle").map(runs_text).unwrap_or_default(); }
        if page.thumb.is_empty() { page.thumb = thumb_url(h); }
    }
    // shelves with titles
    let mut shelves = Vec::new();
    collect_shelves(&v, &mut shelves);
    page.shelves = shelves;
    let mut tracks = Vec::new();
    let mut cards = Vec::new();
    collect_items(&v, &mut tracks, &mut cards);
    page.tracks = tracks;
    if page.title.is_empty() {
        if let Some(c) = cards.first() { page.title = c.title.clone(); }
    }
    Ok(page)
}

fn find_deep_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if let Some(x) = m.get(key) { return Some(x); }
            for x in m.values() { if let Some(r) = find_deep_key(x, key) { return Some(r); } }
            None
        }
        Value::Array(a) => a.iter().find_map(|x| find_deep_key(x, key)),
        _ => None,
    }
}

fn collect_shelves(v: &Value, out: &mut Vec<Shelf>) {
    match v {
        Value::Object(m) => {
            for key in ["musicCarouselShelfRenderer", "musicShelfRenderer"] {
                if let Some(shelf) = m.get(key) {
                    let mut sh = Shelf::default();
                    if let Some(hdr) = shelf.get("header") {
                        sh.title = hdr.get("musicCarouselShelfBasicHeaderRenderer")
                            .and_then(|h| h.get("title"))
                            .map(runs_text)
                            .unwrap_or_default();
                        if sh.title.is_empty() {
                            sh.title = hdr.get("title").map(runs_text).unwrap_or_default();
                        }
                    }
                    let mut tracks = Vec::new();
                    let mut cards = Vec::new();
                    if let Some(contents) = shelf.get("contents") {
                        collect_items(contents, &mut tracks, &mut cards);
                    }
                    sh.tracks = tracks;
                    sh.cards = cards;
                    if !sh.tracks.is_empty() || !sh.cards.is_empty() {
                        out.push(sh);
                    }
                }
            }
            for x in m.values() { collect_shelves(x, out); }
        }
        Value::Array(a) => for x in a { collect_shelves(x, out); },
        _ => {}
    }
}

pub fn home_feed() -> Result<BrowsePage, String> {
    browse("FEmusic_home")
}
pub fn explore_feed() -> Result<BrowsePage, String> {
    browse("FEmusic_explore")
}

// ---------- stream resolution ----------

fn player_try(client_ctx: Value, key: &str, video_id: &str) -> Option<String> {
    let body = serde_json::json!({
        "context": { "client": client_ctx },
        "videoId": video_id,
        "playbackContext": { "contentPlaybackContext": { "vis": 0, "splay": false, "qualification": "hd1440" } },
        "params": "2AMB",
        "racyCheckOk": true,
        "contentCheckOk": true,
    });
    let url = format!("https://www.youtube.com/youtubei/v1/player?key={}&prettyPrint=false", key);
    let fast_client = reqwest::blocking::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(8))
        .build()
        .unwrap_or_else(|_| client());
    let resp = fast_client.post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", UA)
        .json(&body)
        .send().ok()?;
    if !resp.status().is_success() { return None; }
    let v: Value = resp.json().ok()?;
    let formats = v.get("streamingData")?.get("adaptiveFormats")?.as_array()?;
    let mut audio: Vec<&Value> = formats.iter().filter(|f| {
        f.get("mimeType").and_then(|m| m.as_str()).map(|m| m.starts_with("audio")).unwrap_or(false)
            && f.get("url").and_then(|u| u.as_str()).is_some()
    }).collect();
    audio.sort_by_key(|f| {
        let mime = f.get("mimeType").and_then(|m| m.as_str()).unwrap_or("");
        let bitrate = f.get("bitrate").and_then(|b| b.as_i64()).unwrap_or(0);
        let pref = if mime.contains("mp4") { 2 } else { 1 };
        -(pref * 10_000_000 + bitrate)
    });
    audio.first().and_then(|f| f.get("url")).and_then(|u| u.as_str()).map(|s| s.to_string())
}

pub fn resolve_stream_url(video_id: &str) -> Result<String, String> {
    let attempts: Vec<(Value, &str)> = vec![
        (serde_json::json!({"clientName":"VISIONOS","clientVersion":"19.09.3","deviceMake":"Apple","deviceModel":"Apple Vision Pro","platform":"MOBILE","osName":"visionOS","osVersion":"2.0","hl":"en","gl":"US"}), API_KEY),
        (serde_json::json!({"clientName":"ANDROID_VR","clientVersion":"1.65.10","deviceMake":"Oculus","deviceModel":"Quest 3","osName":"Android","osVersion":"12L","androidSdkVersion":35,"hl":"en","gl":"US"}), ANDROID_KEY),
        (serde_json::json!({"clientName":"TVHTML5","clientVersion":"7.20250101","deviceMake":"Samsung","deviceModel":"SMART_TV","hl":"en","gl":"US"}), API_KEY),
        (serde_json::json!({"clientName":"IOS","clientVersion":"19.09.3","deviceMake":"Apple","deviceModel":"iPhone16,2","osName":"iPhone OS","osVersion":"17.5.1","hl":"en","gl":"US"}), ANDROID_KEY),
        (serde_json::json!({"clientName":"ANDROID","clientVersion":"19.09.3","deviceMake":"Google","deviceModel":"Pixel 8","osName":"Android","osVersion":"14","androidSdkVersion":34,"hl":"en","gl":"US"}), ANDROID_KEY),
    ];
    for (ctx, key) in attempts {
        if let Some(u) = player_try(ctx, key, video_id) {
            return Ok(u);
        }
    }
    Err("Innertube player returned no direct audio URL (YouTube now requires a signed player session for most clients).".into())
}

// ---------- yt-dlp helper ----------

pub fn bundled_ytdlp() -> PathBuf {
    let name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    crate::store::data_dir().join(name)
}

pub fn find_ytdlp() -> Option<PathBuf> {
    let b = bundled_ytdlp();
    if b.exists() { return Some(b); }
    // PATH lookup via `yt-dlp --version`
    let exe = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    if let Ok(out) = std::process::Command::new("where").arg(exe).output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            if let Some(first) = s.lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() { return Some(p); }
            }
        }
    }
    if std::process::Command::new("yt-dlp").arg("--version").output().map(|o| o.status.success()).unwrap_or(false) {
        return Some(PathBuf::from("yt-dlp"));
    }
    None
}

pub fn download_ytdlp() -> Result<PathBuf, String> {
    let (url, _) = if cfg!(windows) {
        ("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe", "yt-dlp.exe")
    } else if cfg!(target_os = "macos") {
        ("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos", "yt-dlp")
    } else {
        ("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux", "yt-dlp")
    };
    let dest = bundled_ytdlp();
    let mut resp = client().get(url).send().map_err(|e| format!("Download failed: {}", e))?;
    if !resp.status().is_success() { return Err(format!("yt-dlp download HTTP {}", resp.status())); }
    let mut bytes = Vec::new();
    resp.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
    }
    Ok(dest)
}

pub fn ytdlp_stream_url(ytdlp: &PathBuf, video_id: &str) -> Result<String, String> {
    let url = format!("https://music.youtube.com/watch?v={}", video_id);
    let out = std::process::Command::new(ytdlp)
        .args(["-g", "--no-warnings", "--no-playlist", "-f", "bestaudio[ext=m4a]/bestaudio/best", &url])
        .output()
        .map_err(|e| format!("Could not run yt-dlp: {}", e))?;
    if !out.status.success() {
        return Err(format!("yt-dlp failed: {}", truncate(&String::from_utf8_lossy(&out.stderr), 300)));
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().next().map(|l| l.trim().to_string())
        .filter(|l| l.starts_with("http"))
        .ok_or_else(|| "yt-dlp returned no URL".to_string())
}

pub fn ytdlp_download_mp3(ytdlp: &PathBuf, video_id: &str, dest_base: &PathBuf) -> Result<PathBuf, String> {
    let url = format!("https://music.youtube.com/watch?v={}", video_id);
    let out = std::process::Command::new(ytdlp)
        .args(["-x", "--audio-format", "mp3", "--audio-quality", "0", "--no-playlist", "-o", &dest_base.display().to_string(), &url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("yt-dlp download failed: {}", truncate(&String::from_utf8_lossy(&out.stderr), 300)));
    }
    // dest_base is a template like "....%(ext)s" replaced by caller; here caller passes template and we find file by stem
    Ok(dest_base.clone())
}

// ---------- downloads ----------

pub fn download_url_to(url: &str, dest: &PathBuf, progress: &dyn Fn(f32)) -> Result<(), String> {
    // YouTube throttles plain sequential GETs to ~30 KB/s from many IPs, but fresh
    // HTTP Range requests run at full speed (this is what yt-dlp relies on).
    // So: download in 1 MiB ranged chunks, each a fresh request, into a .part file
    // and atomically rename on completion (a killed download never poisons the cache).
    use std::io::Write as _;
    let part = PathBuf::from(format!("{}.part", dest.display()));
    let c = client();
    const CHUNK: u64 = 1_048_576;
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut done: u64 = 0;
    let mut total: u64 = 0;
    let mut start: u64 = 0;
    loop {
        let end = start + CHUNK - 1;
        let mut resp = c.get(url)
            .header("Range", format!("bytes={}-{}", start, end))
            .send()
            .map_err(|e| format!("Download error: {}", e))?;
        let status = resp.status().as_u16();
        if status == 416 && done > 0 {
            break; // range past EOF: complete
        }
        if status != 206 && status != 200 {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Download HTTP {}", resp.status()));
        }
        if status == 200 {
            // server ignored Range: stream the whole body this once, then finish
            let t = resp.content_length().unwrap_or(0);
            let mut buf = [0u8; 65536];
            loop {
                let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                done += n as u64;
                if t > 0 { progress(done as f32 / t as f32); }
            }
            total = done;
            break;
        }
        // 206: parse Content-Range "bytes start-end/total"
        if total == 0 {
            if let Some(cr) = resp.headers().get("content-range").and_then(|v| v.to_str().ok()) {
                if let Some(t) = cr.rsplit('/').next() {
                    total = t.trim().parse::<u64>().unwrap_or(0);
                }
            }
            if total == 0 {
                total = resp.content_length().unwrap_or(0) + start;
            }
        }
        let mut buf = Vec::new();
        resp.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        if buf.is_empty() { break; }
        file.write_all(&buf).map_err(|e| e.to_string())?;
        done += buf.len() as u64;
        if total > 0 { progress(done as f32 / total as f32); }
        if total > 0 && done >= total { break; }
        if (buf.len() as u64) < CHUNK { break; } // short read = EOF
        start = done;
    }
    drop(file);
    if total > 0 && done < total {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Download incomplete ({}/{})", done, total));
    }
    std::fs::rename(&part, dest).map_err(|e| format!("Could not finalize download: {}", e))?;
    Ok(())
}

pub fn ext_for_url(url: &str) -> &'static str {
    let u = url.split('?').next().unwrap_or(url);
    if u.contains("mime=audio%2Fmp4") || u.contains("audio/mp4") || u.contains("/audio/mp4") { "m4a" }
    else if u.contains("webm") || u.contains("opus") { "webm" }
    else if u.contains("mp4") { "m4a" }
    else { "m4a" }
}

// ---------- lyrics (LRCLib) ----------

#[derive(Clone, Debug)]
pub struct LyricLine {
    pub time: f32,
    pub text: String,
}

pub fn parse_lrc(s: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in s.lines() {
        // [mm:ss.xx] text  (also supports [mm:ss] and multiple stamps)
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let stamp = &rest[1..end];
                if let Some(secs) = parse_stamp(stamp) {
                    times.push(secs);
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }
        if times.is_empty() { continue; }
        for t in times {
            lines.push(LyricLine { time: t, text: rest.to_string() });
        }
    }
    lines.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

fn parse_stamp(s: &str) -> Option<f32> {
    let (m, rest) = s.split_once(':')?;
    let mins: f32 = m.parse().ok()?;
    let secs: f32 = rest.parse().ok()?;
    Some(mins * 60.0 + secs)
}

fn clean_artist(a: &str) -> String {
    let cut = a.split(" feat").next().unwrap_or(a)
        .split(" ft.").next().unwrap_or(a)
        .split('(').next().unwrap_or(a);
    cut.trim().to_string()
}

pub fn fetch_lyrics(title: &str, artist: &str, album: &str, duration: u64) -> Result<Vec<LyricLine>, String> {
    let c = client();
    let artist_clean = clean_artist(artist);
    // 1) exact get
    let mut url = format!("https://lrclib.net/api/get?track_name={}&artist_name={}",
        enc(title), enc(&artist_clean));
    if !album.is_empty() { url.push_str(&format!("&album_name={}", enc(album))); }
    if duration > 0 { url.push_str(&format!("&duration={}", duration)); }
    if let Ok(resp) = c.get(&url).header("User-Agent", "wave-music/0.1.0").send() {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>() {
                if let Some(synced) = v.get("syncedLyrics").and_then(|x| x.as_str()) {
                    if !synced.trim().is_empty() { return Ok(parse_lrc(synced)); }
                }
                if let Some(plain) = v.get("plainLyrics").and_then(|x| x.as_str()) {
                    if !plain.trim().is_empty() {
                        return Ok(plain.lines().enumerate().map(|(i, l)| LyricLine { time: i as f32 * 4.0, text: l.to_string() }).collect());
                    }
                }
            }
        }
    }
    // 2) search, pick first with synced lyrics
    let url2 = format!("https://lrclib.net/api/search?track_name={}&artist_name={}", enc(title), enc(&artist_clean));
    let resp = c.get(&url2).header("User-Agent", "wave-music/0.1.0").send().map_err(|e| e.to_string())?;
    let v: Value = resp.json().map_err(|e| e.to_string())?;
    if let Some(arr) = v.as_array() {
        for item in arr {
            if let Some(synced) = item.get("syncedLyrics").and_then(|x| x.as_str()) {
                if !synced.trim().is_empty() { return Ok(parse_lrc(synced)); }
            }
        }
        for item in arr {
            if let Some(plain) = item.get("plainLyrics").and_then(|x| x.as_str()) {
                if !plain.trim().is_empty() {
                    return Ok(plain.lines().enumerate().map(|(i, l)| LyricLine { time: i as f32 * 4.0, text: l.to_string() }).collect());
                }
            }
        }
    }
    Err("No lyrics found on LRCLib for this track.".into())
}

fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// Translate lyric lines to English in one batch request (best-effort).
pub fn translate_lines(lines: &[String]) -> Result<Vec<String>, String> {
    let joined = lines.join("\n");
    if joined.trim().is_empty() { return Ok(vec![]); }
    let url = format!("https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=en&dt=t&q={}", enc(&joined));
    let v: Value = client().get(&url).header("User-Agent", UA).send()
        .map_err(|e| e.to_string())?.json().map_err(|e| e.to_string())?;
    let mut out = String::new();
    if let Some(arr) = v.as_array() {
        if let Some(parts) = arr.first().and_then(|x| x.as_array()) {
            for p in parts {
                if let Some(t) = p.as_array().and_then(|a| a.first()).and_then(|x| x.as_str()) { out.push_str(t); }
            }
        }
    }
    let mut result: Vec<String> = out.lines().map(|s| s.to_string()).collect();
    if result.len() != lines.len() {
        // alignment drifted; return per-line empty so UI falls back gracefully
        result = vec![String::new(); lines.len()];
    }
    Ok(result)
}

pub fn has_non_latin(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c) || ('\u{3040}'..='\u{30FF}').contains(&c)
        || ('\u{3400}'..='\u{9FFF}').contains(&c) || ('\u{AC00}'..='\u{D7AF}').contains(&c)
        || ('\u{0590}'..='\u{05FF}').contains(&c) || ('\u{0600}'..='\u{06FF}').contains(&c))
}

// ---------- Last.fm ----------

pub fn lastfm_scrobble(username: &str, api_key: &str, secret: &str, track: &Track, ts: i64) -> Result<(), String> {
    if username.is_empty() || api_key.is_empty() || secret.is_empty() {
        return Err("Last.fm credentials incomplete (needs username, API key and shared secret).".into());
    }
    let sig_src = format!("api_key{}artist{}track{}timestamp{}{}", api_key, track.artist, track.title, ts, secret);
    let sig = format!("{:x}", md5::compute(sig_src.as_bytes()));
    let form = [
        ("method", "track.scrobble"), ("api_key", api_key), ("sk", ""), ("username", username),
        ("artist", &track.artist), ("track", &track.title), ("timestamp", &ts.to_string()),
        ("api_sig", &sig), ("format", "json"),
    ];
    let resp = client().post("https://ws.audioscrobbler.com/2.0/").form(&form).send()
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() { Ok(()) } else { Err(format!("Last.fm HTTP {}", resp.status())) }
}

pub fn listenbrainz_scrobble(token: &str, track: &Track, ts: i64) -> Result<(), String> {
    if token.trim().is_empty() {
        return Err("ListenBrainz token is empty (paste one from listenbrainz.org/settings).".into());
    }
    let body = serde_json::json!({
        "listen_type": "single",
        "payload": [{
            "listening_now": false,
            "listened_at": ts,
            "track_metadata": {
                "track_name": track.title,
                "artist_name": track.artist,
                "release_name": track.album,
            }
        }]
    });
    let resp = client().post("https://api.listenbrainz.org/1/submit-listens")
        .header("Authorization", format!("Token {}", token.trim()))
        .json(&body)
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("ListenBrainz HTTP {}", resp.status()))
    }
}

// ---------- Spotify embed import (best effort) ----------

pub fn spotify_tracks(url: &str) -> Result<Vec<Track>, String> {
    let embed = url.replace("open.spotify.com/playlist/", "open.spotify.com/embed/playlist/")
        .replace("open.spotify.com/album/", "open.spotify.com/embed/album/")
        .replace("open.spotify.com/track/", "open.spotify.com/embed/track/");
    let html = client().get(&embed).header("User-Agent", UA).send()
        .map_err(|e| e.to_string())?.text().map_err(|e| e.to_string())?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    if let Some(pos) = html.find("__NEXT_DATA__") {
        if let Some(start) = html[pos..].find('>') {
            let json_start = pos + start + 1;
            if let Some(end) = html[json_start..].find("</script>") {
                if let Ok(v) = serde_json::from_str::<Value>(&html[json_start..json_start + end]) {
                    collect_spotify(&v, &mut pairs);
                }
            }
        }
    }
    if pairs.is_empty() {
        // fallback scan for "name":"...","artists":[{"name":"...
        let needle = "\"artists\"";
        let mut from = 0;
        while let Some(p) = html[from..].find(needle) {
            let idx = from + p;
            let window = &html[idx.saturating_sub(220)..idx.min(html.len())];
            if let Some(npos) = window.rfind("\"name\":\"") {
                let rest = &window[npos + 8..];
                if let Some(q) = rest.find('"') {
                    let title = unescape(&rest[..q]);
                    if let Some(apos) = html[idx..].find("\"name\":\"") {
                        let arest = &html[idx + apos + 8..];
                        if let Some(q2) = arest.find('"') {
                            let artist = unescape(&arest[..q2]);
                            pairs.push((title, artist));
                        }
                    }
                }
            }
            from = idx + needle.len();
            if pairs.len() > 300 { break; }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (t, a) in pairs {
        let k = format!("{}|{}", t.to_lowercase(), a.to_lowercase());
        if seen.insert(k) && !t.is_empty() {
            out.push(Track::new_yt("", t, a));
        }
    }
    if out.is_empty() {
        return Err("Could not read tracks from that Spotify link. Make sure it is a public playlist/album link.".into());
    }
    Ok(out)
}

fn unescape(s: &str) -> String {
    s.replace("\\u0026", "&").replace("\\\"", "\"").replace("\\\\", "\\").trim().to_string()
}

fn collect_spotify(v: &Value, out: &mut Vec<(String, String)>) {
    match v {
        Value::Object(m) => {
            if let (Some(name), Some(artists)) = (m.get("name").and_then(|x| x.as_str()), m.get("artists")) {
                let artist = artists.as_array().and_then(|a| a.first())
                    .and_then(|x| x.get("name")).and_then(|x| x.as_str()).unwrap_or("");
                if !name.is_empty() && name.len() < 200 {
                    out.push((name.to_string(), artist.to_string()));
                }
            }
            for x in m.values() { collect_spotify(x, out); }
        }
        Value::Array(a) => for x in a { collect_spotify(x, out); },
        _ => {}
    }
}
