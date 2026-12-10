//! Discord Rich Presence over the local Discord IPC pipe (Windows named pipe).
//! Protocol: 8-byte LE header (opcode, len) + JSON payload.
//!   opcode 0 = handshake {v:1, client_id} -> server replies READY (opcode 1)
//!   opcode 1 = SET_ACTIVITY (only sent after READY)
//! Set WAVE_DISCORD_DEBUG=1 to log pipe traffic to %TEMP%\wave-discord.log.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Duration;

pub enum DiscordMsg {
    SetActivity {
        details: String,
        state: String,
        start_unix: i64,
        end_unix: i64,
        paused: bool,
        youtube_url: String,
    },
    Disconnect,
}

fn dlog(msg: &str) {
    if std::env::var("WAVE_DISCORD_DEBUG").is_err() {
        return;
    }
    let path = std::env::temp_dir().join("wave-discord.log");
    let line = format!("{} {}\n", crate::store::u64_now(), msg);
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).map(|mut f| {
        use std::io::Write as _;
        let _ = f.write_all(line.as_bytes());
    });
}

pub struct DiscordHandle {
    tx: Option<Sender<DiscordMsg>>,
    client_id: String,
    connected: Arc<AtomicBool>,
}

impl DiscordHandle {
    pub fn new() -> Self {
        Self { tx: None, client_id: String::new(), connected: Arc::new(AtomicBool::new(false)) }
    }

    pub fn set_enabled(&mut self, enabled: bool, client_id: &str) {
        if !enabled || client_id.trim().is_empty() {
            self.disconnect();
            return;
        }
        if self.tx.is_some() && self.client_id == client_id {
            return;
        }
        self.disconnect();
        self.client_id = client_id.trim().to_string();
        self.connected.store(false, Ordering::SeqCst);
        let (tx, rx) = channel::<DiscordMsg>();
        let cid = self.client_id.clone();
        let connected = self.connected.clone();
        std::thread::spawn(move || discord_thread(cid, rx, connected));
        self.tx = Some(tx);
        dlog("enabled, thread spawned");
    }

    pub fn update(&self, details: &str, state: &str, position: f32, duration: f32, paused: bool, youtube_url: &str) {
        if let Some(tx) = &self.tx {
            let now = crate::store::u64_now();
            let _ = tx.send(DiscordMsg::SetActivity {
                details: details.to_string(),
                state: state.to_string(),
                start_unix: now - position as i64,
                end_unix: if duration > 0.0 { now + (duration - position) as i64 } else { 0 },
                paused,
                youtube_url: youtube_url.to_string(),
            });
        }
    }

    pub fn disconnect(&mut self) {
        self.connected.store(false, Ordering::SeqCst);
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(DiscordMsg::Disconnect);
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}

fn send_frame(w: &mut dyn Write, opcode: i32, payload: &str) -> bool {
    let mut frame = Vec::with_capacity(8 + payload.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as i32).to_le_bytes());
    frame.extend_from_slice(payload.as_bytes());
    match w.write_all(&frame).and_then(|()| w.flush()) {
        Ok(_) => true,
        Err(e) => {
            dlog(&format!("write failed opcode={}: {}", opcode, e));
            false
        }
    }
}

#[cfg(windows)]
fn discord_thread(client_id: String, rx: std::sync::mpsc::Receiver<DiscordMsg>, connected: Arc<AtomicBool>) {
    use std::fs::OpenOptions;
    let ready = Arc::new(AtomicBool::new(false));
    let mut writer: Option<std::fs::File> = None;
    let mut pending: Option<String> = None;
    let mut nonce: u64 = 0;

    let mut connect = |writer: &mut Option<std::fs::File>| -> bool {
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{}", i);
            if let Ok(f) = OpenOptions::new().read(true).write(true).open(&path) {
                dlog(&format!("connected to {}", path));
                // reader thread on a cloned handle: parses frames, watches for READY / EOF
                if let Ok(mut reader) = f.try_clone() {
                    let ready2 = ready.clone();
                    let conn2 = connected.clone();
                    std::thread::spawn(move || {
                        let mut header = [0u8; 8];
                        loop {
                            match reader.read_exact(&mut header) {
                                Ok(_) => {}
                                Err(e) => {
                                    dlog(&format!("reader EOF/error: {}", e));
                                    break;
                                }
                            }
                            let opcode = i32::from_le_bytes([header[0], header[1], header[2], header[3]]);
                            let len = i32::from_le_bytes([header[4], header[5], header[6], header[7]]);
                            if len < 0 || len > 1_000_000 {
                                dlog(&format!("reader bad frame len={}", len));
                                break;
                            }
                            let mut payload = vec![0u8; len as usize];
                            if reader.read_exact(&mut payload).is_err() {
                                break;
                            }
                            let text = String::from_utf8_lossy(&payload).to_string();
                            dlog(&format!("recv opcode={} {}", opcode, truncate(&text, 200)));
                            if text.contains("\"READY\"") || text.contains("READY") {
                                ready2.store(true, Ordering::SeqCst);
                                conn2.store(true, Ordering::SeqCst);
                                dlog("READY received -> connected");
                            }
                        }
                        ready2.store(false, Ordering::SeqCst);
                        conn2.store(false, Ordering::SeqCst);
                    });
                }
                *writer = Some(f);
                return true;
            }
        }
        false
    };

    loop {
        // flush pending activity once READY arrived
        if ready.load(Ordering::SeqCst) {
            if let Some(payload) = pending.take() {
                if let Some(w) = writer.as_mut() {
                    if !send_frame(w, 1, &payload) {
                        writer = None;
                        ready.store(false, Ordering::SeqCst);
                        connected.store(false, Ordering::SeqCst);
                        pending = Some(payload);
                    } else {
                        dlog("SET_ACTIVITY sent");
                    }
                }
            }
        }
        let msg = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(m) => m,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match msg {
            DiscordMsg::Disconnect => {
                if let Some(w) = writer.as_mut() {
                    let _ = send_frame(w, 1, r#"{"cmd":"SET_ACTIVITY","args":{"pid":0,"activity":null},"nonce":"0"}"#);
                }
                dlog("disconnect requested, thread exiting");
                return;
            }
            DiscordMsg::SetActivity { details, state, start_unix, end_unix, paused: _, youtube_url } => {
                // ensure pipe + handshake
                if writer.is_none() {
                    if !connect(&mut writer) {
                        dlog("no Discord pipe found (is Discord desktop running?)");
                        pending = None;
                        continue;
                    }
                    let handshake = format!(r#"{{"v":1,"client_id":"{}"}}"#, client_id);
                    let ok = writer.as_mut().map(|w| send_frame(w, 0, &handshake)).unwrap_or(false);
                    dlog(&format!("handshake sent ok={}", ok));
                    if !ok {
                        writer = None;
                        continue;
                    }
                }
                nonce += 1;
                let mut activity = format!(
                    r#""details":{},"state":{}"#,
                    json_str(&details), json_str(&state)
                );
                if start_unix > 0 && end_unix > start_unix {
                    activity.push_str(&format!(r#","timestamps":{{"start":{},"end":{}}}"#, start_unix * 1000, end_unix * 1000));
                }
                activity.push_str(r#","assets":{"large_image":"wave_logo","large_text":"Wave Music"}"#);
                if !youtube_url.is_empty() {
                    activity.push_str(&format!(
                        r#","buttons":[{{"label":"Listen on YouTube Music","url":{}}}]"#,
                        json_str(&youtube_url)
                    ));
                }
                pending = Some(format!(
                    r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{{{}}}}},"nonce":"{}"}}"#,
                    std::process::id(), activity, nonce
                ));
                dlog("activity queued (waiting for READY if needed)");
            }
        }
    }
}

#[cfg(not(windows))]
fn discord_thread(_client_id: String, rx: std::sync::mpsc::Receiver<DiscordMsg>, connected: Arc<AtomicBool>) {
    while let Ok(msg) = rx.recv() {
        if matches!(msg, DiscordMsg::Disconnect) { break; }
    }
    connected.store(false, Ordering::SeqCst);
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
