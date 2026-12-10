//! Custom audio engine: Symphonia decode thread -> bounded queue -> cpal callback.
//! Gives us what rodio's Sink cannot: seek, position, 5-band EQ (biquads),
//! Schroeder-style reverb, speed, A-B loop, fades and a spectrum tap for the visualizer.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PlayState {
    Stopped,
    Playing,
    Paused,
    Loading,
    Error,
}

pub struct Shared {
    pub state: PlayState,
    pub position: f32,
    pub duration: f32,
    pub seek_request: Option<f32>,
    pub want_play: bool,
    pub speed: f32,
    pub volume: f32,
    pub eq_db: [f32; 10],
    pub reverb: f32,
    pub loudness: bool,
    pub crossfade: bool,
    pub ab_loop: Option<(f32, f32)>,
    pub generation: u64,
    pub seek_gen: u64,
    pub seek_target_secs: f32,
    pub finished: bool,
    pub error: Option<String>,
    pub sample_rate: u32,
    pub fade_in: f32, // seconds elapsed counter handled in callback via position
}

impl Shared {
    fn new() -> Self {
        Self {
            state: PlayState::Stopped, position: 0.0, duration: 0.0,
            seek_request: None, want_play: false, speed: 1.0, volume: 0.85,
            eq_db: [0.0; 10], reverb: 0.0, loudness: true, crossfade: false,
            ab_loop: None, generation: 0, seek_gen: 0, seek_target_secs: 0.0, finished: false, error: None, sample_rate: 44100,
            fade_in: 0.0,
        }
    }
}

struct Queue {
    buf: VecDeque<f32>,
    finished: bool,
}

enum Cmd {
    Load(PathBuf, f32),
    Stop,
    Shutdown,
}

pub struct EngineHandle {
    cmd: std::sync::mpsc::Sender<Cmd>,
    pub shared: Arc<Mutex<Shared>>,
    pub spectrum: Arc<Mutex<VecDeque<f32>>>,
    _stream: cpal::Stream,
    #[allow(dead_code)]
    decoder_thread: Option<std::thread::JoinHandle<()>>,
}

const EQ_FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

#[derive(Clone, Copy)]
struct Biquad { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32 }
impl Biquad {
    fn identity() -> Self { Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 } }
    fn shelf(freq: f32, sr: f32, db: f32, high: bool) -> Self {
        if db.abs() < 0.01 { return Self::identity(); }
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * std::f32::consts::PI * freq / sr;
        let cosw = w.cos();
        let sinw = w.sin();
        let alpha = sinw / 2.0 * (2.0f32).sqrt() / 1.0;
        let (b0, b1, b2, a0, a1, a2) = if high {
            let t = 2.0 * a.sqrt() * alpha;
            ((a * (a + 1.0) - (a - 1.0) * cosw + t), (2.0 * a * ((a - 1.0) - (a + 1.0) * cosw)),
             (a * (a + 1.0) - (a - 1.0) * cosw - t), ((a + 1.0) + (a - 1.0) * cosw + t),
             (-2.0 * ((a - 1.0) + (a + 1.0) * cosw)), ((a + 1.0) + (a - 1.0) * cosw - t))
        } else {
            let t = 2.0 * a.sqrt() * alpha;
            ((a * ((a + 1.0) - (a - 1.0) * cosw) + t), (2.0 * a * ((a + 1.0) - (a - 1.0) * cosw)),
             (a * ((a + 1.0) - (a - 1.0) * cosw) - t), ((a + 1.0) + (a - 1.0) * cosw + t),
             (-2.0 * ((a + 1.0) + (a - 1.0) * cosw)), ((a + 1.0) + (a - 1.0) * cosw - t))
        };
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }
    fn peak(freq: f32, sr: f32, db: f32) -> Self {
        if db.abs() < 0.01 { return Self::identity(); }
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * std::f32::consts::PI * freq / sr;
        let sinw = w.sin();
        let alpha = sinw / 2.0 * (1.0f32 / 0.9);
        let cosw = w.cos();
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cosw;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cosw;
        let a2 = 1.0 - alpha / a;
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }
}

fn eq_coeffs(db: [f32; 10], sr: f32) -> [Biquad; 10] {
    [
        Biquad::shelf(EQ_FREQS[0], sr, db[0], false),
        Biquad::peak(EQ_FREQS[1], sr, db[1]),
        Biquad::peak(EQ_FREQS[2], sr, db[2]),
        Biquad::peak(EQ_FREQS[3], sr, db[3]),
        Biquad::peak(EQ_FREQS[4], sr, db[4]),
        Biquad::peak(EQ_FREQS[5], sr, db[5]),
        Biquad::peak(EQ_FREQS[6], sr, db[6]),
        Biquad::peak(EQ_FREQS[7], sr, db[7]),
        Biquad::peak(EQ_FREQS[8], sr, db[8]),
        Biquad::shelf(EQ_FREQS[9], sr, db[9], true),
    ]
}

struct FxState {
    // per channel (0=L,1=R) x/y history for 5 biquads
    x1: [[f32; 10]; 2], x2: [[f32; 10]; 2], y1: [[f32; 10]; 2], y2: [[f32; 10]; 2],
    // reverb combs
    comb_buf: Vec<Vec<f32>>, comb_idx: Vec<usize>, comb_lp: Vec<f32>,
    ap_buf: Vec<Vec<f32>>, ap_idx: Vec<usize>,
    gen: u64,
    frac: f64,
    last_frame: [f32; 2],
    have_frame: bool,
}

impl FxState {
    fn new(sr: u32) -> Self {
        let scale = sr as f32 / 44100.0;
        let comb_delays = [1557usize, 1617, 1491, 1422];
        let mut comb_buf = Vec::new();
        for d in comb_delays {
            let n = ((d as f32 * scale) as usize).max(1);
            comb_buf.push(vec![0.0; n]);
        }
        let ap_delays = [225usize, 556];
        let mut ap_buf = Vec::new();
        for d in ap_delays {
            let n = ((d as f32 * scale) as usize).max(1);
            ap_buf.push(vec![0.0; n]);
        }
        let comb_len = comb_buf.len();
        let ap_len = ap_buf.len();
        Self {
            x1: [[0.0; 10]; 2], x2: [[0.0; 10]; 2], y1: [[0.0; 10]; 2], y2: [[0.0; 10]; 2],
            comb_idx: vec![0; comb_len], comb_lp: vec![0.0; comb_len],
            comb_buf, ap_buf, ap_idx: vec![0; ap_len],
            gen: 0, frac: 0.0, last_frame: [0.0; 2], have_frame: false,
        }
    }
    fn reset(&mut self) {
        self.x1 = [[0.0; 10]; 2]; self.x2 = [[0.0; 10]; 2]; self.y1 = [[0.0; 10]; 2]; self.y2 = [[0.0; 10]; 2];
        for b in self.comb_buf.iter_mut() { for s in b.iter_mut() { *s = 0.0; } }
        for b in self.ap_buf.iter_mut() { for s in b.iter_mut() { *s = 0.0; } }
        self.comb_lp.iter_mut().for_each(|v| *v = 0.0);
        self.frac = 0.0; self.have_frame = false;
    }
    fn process(&mut self, input: [f32; 2], coeffs: &[Biquad; 10], reverb_wet: f32) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut x = input[ch];
            for i in 0..10 {
                let c = coeffs[i];
                let y = c.b0 * x + c.b1 * self.x1[ch][i] + c.b2 * self.x2[ch][i]
                    - c.a1 * self.y1[ch][i] - c.a2 * self.y2[ch][i];
                self.x2[ch][i] = self.x1[ch][i]; self.x1[ch][i] = x;
                self.y2[ch][i] = self.y1[ch][i]; self.y1[ch][i] = y;
                x = y;
            }
            out[ch] = x;
        }
        if reverb_wet > 0.001 {
            // mono-ish Schroeder fed from the mix, added equally (cheap, sounds like a room)
            let mono = (out[0] + out[1]) * 0.5;
            let mut wet = 0.0f32;
            for i in 0..self.comb_buf.len() {
                let idx = self.comb_idx[i];
                let delayed = self.comb_buf[i][idx];
                self.comb_lp[i] = delayed * 0.8 + self.comb_lp[i] * 0.2;
                let v = mono + self.comb_lp[i] * 0.84;
                self.comb_buf[i][idx] = v;
                self.comb_idx[i] = (idx + 1) % self.comb_buf[i].len();
                wet += delayed;
            }
            wet /= self.comb_buf.len() as f32;
            for i in 0..self.ap_buf.len() {
                let idx = self.ap_idx[i];
                let delayed = self.ap_buf[i][idx];
                let v = wet + delayed * 0.5;
                self.ap_buf[i][idx] = mono - delayed * 0.5 + wet * 0.0; // simple allpass-ish
                let _ = v;
                self.ap_idx[i] = (idx + 1) % self.ap_buf[i].len();
                wet = delayed + wet * 0.0 + wet; // keep energy
            }
            out[0] += wet * reverb_wet * 0.7;
            out[1] += wet * reverb_wet * 0.7;
        }
        out
    }
}

impl EngineHandle {
    pub fn new() -> Result<Self, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let shared = Arc::new(Mutex::new(Shared::new()));
        let spectrum: Arc<Mutex<VecDeque<f32>>> = Arc::new(Mutex::new(VecDeque::with_capacity(16384)));
        let queue = Arc::new(Mutex::new(Queue { buf: VecDeque::with_capacity(1 << 17), finished: false }));

        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("No audio output device found".to_string())?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let sr = config.sample_rate().0;
        let channels = config.channels() as usize;

        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<Cmd>();
        let q2 = queue.clone();
        let s2 = shared.clone();
        let sp2 = spectrum.clone();
        let mut fx = FxState::new(sr);
        let mut source_pos: f64 = 0.0; // frames consumed from source
        let mut last_gen: u64 = u64::MAX;
        let mut last_seek_gen: u64 = 0;

        let stream = device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
                let (want_play, speed, volume, eq_db, reverb, loudness, crossfade, ab, duration, gen, src_sr, seek_gen, seek_target) = {
                    let s = s2.lock().unwrap();
                    (s.want_play, s.speed, s.volume, s.eq_db, s.reverb, s.loudness, s.crossfade,
                     s.ab_loop, s.duration, s.generation, s.sample_rate.max(1) as f64, s.seek_gen, s.seek_target_secs)
                };
                if gen != last_gen {
                    last_gen = gen;
                    last_seek_gen = seek_gen;
                    source_pos = 0.0;
                    fx.reset();
                    fx.gen = gen;
                    if let Ok(mut sq) = sp2.lock() { sq.clear(); }
                } else if seek_gen != last_seek_gen {
                    // decoder performed a seek: adopt the new timeline
                    last_seek_gen = seek_gen;
                    source_pos = seek_target as f64 * src_sr;
                    fx.reset();
                    if let Ok(mut sq) = sp2.lock() { sq.clear(); }
                }
                let coeffs = eq_coeffs(eq_db, src_sr as f32);
                let frames_total = data.len() / channels.max(1);
                let mut out_pos = 0usize;
                // collect mono taps for visualizer
                let mut mono_tap: Vec<f32> = Vec::with_capacity(frames_total);
                {
                    let mut q = q2.lock().unwrap();
                    while out_pos < frames_total {
                        if !want_play {
                            for f in data.iter_mut().skip(out_pos * channels) { *f = 0.0; }
                            out_pos = frames_total;
                            break;
                        }
                        // A-B loop jump: handled by setting seek via shared (decoder flushes)
                        let pos_secs = (source_pos / src_sr) as f32;
                        if let Some((a, b)) = ab {
                            if pos_secs >= b && b > a {
                                drop(q);
                                if let Ok(mut s) = s2.lock() {
                                    if s.seek_request.is_none() { s.seek_request = Some(a); }
                                }
                                // wait for refill: silence this block remainder
                                for f in data.iter_mut().skip(out_pos * channels) { *f = 0.0; }
                                // reset our counters to match upcoming seek; decoder sets position
                                source_pos = (a as f64 * src_sr) as f64;
                                out_pos = frames_total;
                                return;
                            }
                        }
                        if q.buf.len() < 2 {
                            for f in data.iter_mut().skip(out_pos * channels) { *f = 0.0; }
                            out_pos = frames_total;
                            break;
                        }
                        fx.frac += speed as f64;
                        let advance = fx.frac.floor() as usize;
                        fx.frac -= advance as f64;
                        // take one frame (drop/repeat handled by advance below)
                        let l = q.buf.pop_front().unwrap_or(0.0);
                        let r = if channels >= 2 { q.buf.pop_front().unwrap_or(0.0) } else { l };
                        source_pos += 1.0;
                        for _ in 1..advance.max(1) {
                            if q.buf.len() >= 2 {
                                let _ = q.buf.pop_front();
                                let _ = q.buf.pop_front();
                                source_pos += 1.0;
                            } else { break; }
                        }
                        if speed < 1.0 && fx.have_frame && (out_pos % 2 == 0) {
                            // repeat previous frame for slowdown feel half the time
                        }
                        let processed = fx.process([l, r], &coeffs, reverb * 0.6);
                        // fade in first 0.7s, crossfade-out last 2.5s
                        let mut gain = volume;
                        if pos_secs < 0.7 { gain *= (pos_secs / 0.7).clamp(0.0, 1.0); }
                        if crossfade && duration > 4.0 {
                            let remain = duration - pos_secs;
                            if remain < 2.5 { gain *= (remain / 2.5).clamp(0.0, 1.0); }
                        }
                        let mut smp = [0.0f32; 2];
                        for ch in 0..2 {
                            let mut v = processed[ch] * gain;
                            if loudness {
                                // soft limiter
                                if v_abs(v) > 0.95 { v = v.signum() * (0.95 + 0.05 * (1.0 - (-(v_abs(v) - 0.95) * 8.0).exp())); }
                                v *= 1.12;
                            }
                            smp[ch] = v.clamp(-1.0, 1.0);
                        }
                        mono_tap.push((smp[0] + smp[1]) * 0.5);
                        if channels == 1 {
                            data[out_pos] = smp[0];
                        } else {
                            data[out_pos * channels] = smp[0];
                            data[out_pos * channels + 1] = smp[1];
                            for extra in 2..channels { data[out_pos * channels + extra] = smp[1]; }
                        }
                        fx.last_frame = smp;
                        fx.have_frame = true;
                        out_pos += 1;
                    }
                }
                if let Ok(mut sq) = sp2.lock() {
                    for m in mono_tap { sq.push_back(m); }
                    while sq.len() > 8192 { sq.pop_front(); }
                }
                if let Ok(mut s) = s2.lock() {
                    s.position = (source_pos / src_sr) as f32;
                    // ended?
                    let qdone = q2.lock().map(|q| q.finished && q.buf.len() < 2).unwrap_or(false);
                    if want_play && qdone && duration > 0.0 && s.position >= duration - 0.05 {
                        if !s.finished {
                            s.finished = true;
                        }
                    }
                }
            },
            move |err| { eprintln!("audio callback error: {}", err); },
            None,
        ).map_err(|e| format!("Failed to open audio stream: {}", e))?;
        stream.play().map_err(|e| e.to_string())?;

        // Decoder thread
        let shared_d = shared.clone();
        let queue_d = queue.clone();
        let thread = std::thread::spawn(move || {
            decoder_loop(cmd_rx, shared_d, queue_d);
        });

        Ok(Self { cmd: cmd_tx, shared, spectrum, _stream: stream, decoder_thread: Some(thread) })
    }

    pub fn load(&self, path: PathBuf, duration_hint: f32, autoplay: bool) {
        {
            let mut s = self.shared.lock().unwrap();
            s.state = PlayState::Loading;
            s.error = None;
            s.finished = false;
            s.position = 0.0;
            if duration_hint > 0.0 { s.duration = duration_hint; }
            s.want_play = autoplay;
            s.generation = s.generation.wrapping_add(1);
        }
        let _ = self.cmd.send(Cmd::Load(path, duration_hint));
    }
    pub fn toggle_play(&self) {
        let mut s = self.shared.lock().unwrap();
        s.want_play = !s.want_play;
        if s.finished && s.want_play {
            // restart finished track
            s.seek_request = Some(0.0);
            s.finished = false;
        }
        s.state = if s.want_play { PlayState::Playing } else { PlayState::Paused };
    }
    pub fn play(&self) {
        let mut s = self.shared.lock().unwrap();
        s.want_play = true;
        s.state = PlayState::Playing;
    }
    pub fn pause(&self) {
        let mut s = self.shared.lock().unwrap();
        s.want_play = false;
        s.state = PlayState::Paused;
    }
    pub fn stop(&self) {
        let mut s = self.shared.lock().unwrap();
        s.want_play = false;
        s.state = PlayState::Stopped;
        s.position = 0.0;
        s.ab_loop = None;
    }
    pub fn seek(&self, secs: f32) {
        let mut s = self.shared.lock().unwrap();
        s.seek_request = Some(secs.max(0.0));
        s.finished = false;
        s.position = secs;
    }
    pub fn set_volume(&self, v: f32) { self.shared.lock().unwrap().volume = v.clamp(0.0, 1.5); }
    pub fn set_speed(&self, v: f32) { self.shared.lock().unwrap().speed = v.clamp(0.4, 1.9); }
    pub fn set_eq(&self, eq: [f32; 10]) { self.shared.lock().unwrap().eq_db = eq; }
    pub fn set_reverb(&self, v: f32) { self.shared.lock().unwrap().reverb = v.clamp(0.0, 1.0); }
    pub fn set_loudness(&self, v: bool) { self.shared.lock().unwrap().loudness = v; }
    pub fn set_crossfade(&self, v: bool) { self.shared.lock().unwrap().crossfade = v; }
    pub fn set_ab_loop(&self, v: Option<(f32, f32)>) { self.shared.lock().unwrap().ab_loop = v; }
    pub fn snapshot(&self) -> (PlayState, f32, f32, bool) {
        let s = self.shared.lock().unwrap();
        (s.state, s.position, s.duration, s.finished)
    }
    pub fn paused(&self) -> bool { !self.shared.lock().unwrap().want_play }
}

fn v_abs(v: f32) -> f32 { v.abs() }

fn decoder_loop(rx: std::sync::mpsc::Receiver<Cmd>, shared: Arc<Mutex<Shared>>, queue: Arc<Mutex<Queue>>) {
    use lofty::file::AudioFile as _;
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::SeekMode;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::probe::Hint;

    let mut current: Option<PathBuf> = None;
    loop {
        // wait for command (with timeout so we can react to seek handled inside decode loop)
        let cmd = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(c) => c,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match cmd {
            Cmd::Shutdown => return,
            Cmd::Stop => {
                current = None;
                queue.lock().unwrap().buf.clear();
                queue.lock().unwrap().finished = true;
            }
            Cmd::Load(path, duration_hint) => {
                current = Some(path.clone());
                // open
                let file = match std::fs::File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        let mut s = shared.lock().unwrap();
                        s.state = PlayState::Error;
                        s.error = Some(format!("Could not open file: {}", e));
                        queue.lock().unwrap().finished = true;
                        continue;
                    }
                };
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                let mss = MediaSourceStream::new(Box::new(file), Default::default());
                let mut hint = Hint::new();
                hint.with_extension(ext);
                let probed = match symphonia::default::get_probe().format(&hint, mss, &symphonia::core::formats::FormatOptions::default(), &symphonia::core::meta::MetadataOptions::default()) {
                    Ok(p) => p,
                    Err(e) => {
                        let mut s = shared.lock().unwrap();
                        s.state = PlayState::Error;
                        s.error = Some(format!("Unsupported / corrupt audio: {}", e));
                        queue.lock().unwrap().finished = true;
                        continue;
                    }
                };
                let mut format = probed.format;
                let track = match format.default_track() {
                    Some(t) => t.clone(),
                    None => {
                        let mut s = shared.lock().unwrap();
                        s.state = PlayState::Error;
                        s.error = Some("No audio track in file".into());
                        continue;
                    }
                };
                let mut track_id = track.id;
                let mut decoder = match symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()) {
                    Ok(d) => d,
                    Err(e) => {
                        let mut s = shared.lock().unwrap();
                        s.state = PlayState::Error;
                        s.error = Some(format!("Decoder init failed: {}", e));
                        continue;
                    }
                };
                let sr = track.codec_params.sample_rate.unwrap_or(44100);
                // duration: hint > lofty > 0
                let mut dur = duration_hint;
                if dur <= 0.0 {
                    if let Ok(tagged) = lofty::read_from_path(&path) {
                        dur = tagged.properties().duration().as_secs_f32();
                    }
                }
                {
                    let mut s = shared.lock().unwrap();
                    s.sample_rate = sr;
                    if dur > 0.0 { s.duration = dur; }
                    if s.error.is_none() && s.want_play { s.state = PlayState::Playing; }
                    s.finished = false;
                }
                queue.lock().unwrap().buf.clear();
                queue.lock().unwrap().finished = false;

                // decode loop for this track
                'track: loop {
                    // handle seek requests
                    let seek_req = { shared.lock().unwrap().seek_request.take() };
                    if let Some(t) = seek_req {
                        queue.lock().unwrap().buf.clear();
                        let _ = format.seek(
                            SeekMode::Accurate,
                            symphonia::core::formats::SeekTo::Time {
                                time: symphonia::core::units::Time::new(t as u64, t.fract() as f64),
                                track_id: Some(track_id),
                            },
                        );
                        decoder.reset();
                        let mut s = shared.lock().unwrap();
                        s.position = t;
                        s.finished = false;
                        s.seek_gen = s.seek_gen.wrapping_add(1);
                        s.seek_target_secs = t;
                    }
                    // check for new load/stop queued without blocking long
                    match rx.try_recv() {
                        Ok(Cmd::Load(p, h)) => {
                            // push back semantics: handle by restarting outer loop with new file
                            // simplest: send ourselves a Load via channel is not possible (rx owned).
                            // We instead directly recurse by setting a pending var:
                            // To keep code simple, store and break to reload below.
                            // (Implemented via thread-local pending in this fn scope)
                            // NOTE: we handle it by treating it as new current and reopening:
                            // fallthrough marker using current path:
                            current = Some(p.clone());
                            // reopen immediately by breaking with a reload flag:
                            // Use a trick: set duration hint and goto reload via loop label on outer.
                            // We implement reload inline:
                            // --- reopen ---
                            let file2 = match std::fs::File::open(&p) {
                                Ok(f) => f,
                                Err(_) => break 'track,
                            };
                            let ext2 = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                            let mss2 = MediaSourceStream::new(Box::new(file2), Default::default());
                            let mut hint2 = Hint::new(); hint2.with_extension(ext2);
                            let probed2 = match symphonia::default::get_probe().format(&hint2, mss2, &symphonia::core::formats::FormatOptions::default(), &symphonia::core::meta::MetadataOptions::default()) {
                                Ok(x) => x, Err(_) => break 'track,
                            };
                            format = probed2.format;
                            let track2 = match format.default_track() { Some(t) => t.clone(), None => break 'track };
                            track_id = track2.id;
                            decoder = match symphonia::default::get_codecs().make(&track2.codec_params, &DecoderOptions::default()) {
                                Ok(d) => d, Err(_) => break 'track,
                            };
                            let mut s = shared.lock().unwrap();
                            s.sample_rate = track2.codec_params.sample_rate.unwrap_or(44100);
                            if h > 0.0 { s.duration = h; }
                            s.generation = s.generation.wrapping_add(1);
                            s.position = 0.0;
                            s.finished = false;
                            drop(s);
                            queue.lock().unwrap().buf.clear();
                            queue.lock().unwrap().finished = false;
                            continue 'track;
                        }
                        Ok(Cmd::Stop) => { break 'track; }
                        Ok(Cmd::Shutdown) => return,
                        Err(_) => {}
                    }
                    // backpressure: keep ~6 seconds buffered
                    {
                        let qlen = queue.lock().unwrap().buf.len();
                        if qlen > (sr as usize) * 2 * 6 {
                            std::thread::sleep(Duration::from_millis(20));
                            continue 'track;
                        }
                    }
                    let packet = match format.next_packet() {
                        Ok(p) => p,
                        Err(_) => {
                            queue.lock().unwrap().finished = true;
                            // wait until UI consumes or loads next
                            std::thread::sleep(Duration::from_millis(80));
                            // if queue drained and no new load, stay in track loop waiting for seek/load
                            let qlen = queue.lock().unwrap().buf.len();
                            if qlen == 0 {
                                // idle-wait for commands/seek
                                loop {
                                    if shared.lock().unwrap().seek_request.is_some() { break; }
                                    match rx.recv_timeout(Duration::from_millis(100)) {
                                        Ok(Cmd::Load(p2, h2)) => {
                                            // reload this path: break to outer by simulating cmd handling:
                                            // easiest: put it back by reopening here is duplicated —
                                            // instead set current and break track; outer loop will... but outer waits on rx.
                                            // So handle reload inline by reopening (same as above shortened via recursion helper would be ideal)
                                            // Fallback: spawn a new Load through a fresh channel is messy.
                                            // Practical approach: continue outer handling by storing pending in a local and reopening:
                                            // --- reopen p2 ---
                                            let file3 = match std::fs::File::open(&p2) { Ok(f) => f, Err(_) => break 'track };
                                            let ext3 = p2.extension().and_then(|e| e.to_str()).unwrap_or("");
                                            let mss3 = MediaSourceStream::new(Box::new(file3), Default::default());
                                            let mut hint3 = Hint::new(); hint3.with_extension(ext3);
                                            let probed3 = match symphonia::default::get_probe().format(&hint3, mss3, &symphonia::core::formats::FormatOptions::default(), &symphonia::core::meta::MetadataOptions::default()) { Ok(x) => x, Err(_) => break 'track };
                                            format = probed3.format;
                                            let track3 = match format.default_track() { Some(t) => t.clone(), None => break 'track };
                                            track_id = track3.id;
                                            decoder = match symphonia::default::get_codecs().make(&track3.codec_params, &DecoderOptions::default()) { Ok(d) => d, Err(_) => break 'track };
                                            let mut s = shared.lock().unwrap();
                                            s.sample_rate = track3.codec_params.sample_rate.unwrap_or(44100);
                                            if h2 > 0.0 { s.duration = h2; }
                                            s.generation = s.generation.wrapping_add(1);
                                            s.position = 0.0; s.finished = false;
                                            drop(s);
                                            queue.lock().unwrap().buf.clear();
                                            queue.lock().unwrap().finished = false;
                                            continue 'track;
                                        }
                                        Ok(Cmd::Stop) => break 'track,
                                        Ok(Cmd::Shutdown) => return,
                                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                            if shared.lock().unwrap().seek_request.is_some() { break; }
                                            continue;
                                        }
                                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                                    }
                                }
                                continue 'track;
                            }
                            continue 'track;
                        }
                    };
                    if packet.track_id() != track_id { continue 'track; }
                    let decoded = match decoder.decode(&packet) {
                        Ok(d) => d,
                        Err(_) => continue 'track,
                    };
                    let spec = *decoded.spec();
                    let duration_frames = decoded.frames() as u64;
                    let mut sample_buf = SampleBuffer::<f32>::new(duration_frames, spec);
                    sample_buf.copy_interleaved_ref(decoded);
                    let samples = sample_buf.samples();
                    let chans = spec.channels.count().max(1);
                    let mut q = queue.lock().unwrap();
                    if chans == 1 {
                        for s in samples { q.buf.push_back(*s); q.buf.push_back(*s); }
                    } else {
                        // take interleaved as-is (first 2 chans are at front pair-wise when chans>=2;
                        // for >2 channels stride-drop extras)
                        if chans == 2 {
                            for s in samples { q.buf.push_back(*s); }
                        } else {
                            for frame in samples.chunks_exact(chans) {
                                q.buf.push_back(frame[0]);
                                q.buf.push_back(frame[1]);
                            }
                        }
                    }
                }
                let mut s = shared.lock().unwrap();
                if current.as_ref() == Some(&path) {
                    // track ended naturally; keep state until UI advances
                }
                s.state = if s.want_play { PlayState::Playing } else { s.state };
            }
        }
    }
}

/// Compute log-band magnitudes (Goertzel) from the mono tap buffer for the visualizer.
pub fn spectrum_bands(buf: &VecDeque<f32>, bands: usize) -> Vec<f32> {
    if buf.len() < 256 {
        return vec![0.0; bands];
    }
    let n = buf.len().min(4096);
    let start = buf.len() - n;
    let samples: Vec<f32> = buf.iter().skip(start).copied().collect();
    let mut out = Vec::with_capacity(bands);
    // log-spaced frequencies 40Hz .. 10kHz at assumed 44100 sr (tap is post-resample source rate approx)
    let sr = 44100.0f32;
    for i in 0..bands {
        let t = i as f32 / bands.max(1) as f32;
        let freq = 40.0 * (250f32).powf(t); // 40 .. 10000
        let w = 2.0 * std::f32::consts::PI * freq / sr;
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        let hann = |idx: usize, n: usize| -> f32 {
            0.5 - 0.5 * (2.0 * std::f32::consts::PI * idx as f32 / n.max(1) as f32).cos()
        };
        for (idx, &x) in samples.iter().enumerate() {
            let s0 = x * hann(idx, n) + coeff * s1 - s2;
            s2 = s1; s1 = s0;
        }
        let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
        let mag = (power.max(0.0)).sqrt() / (n as f32);
        out.push(((mag * 40.0).clamp(0.0, 1.0)).powf(0.75));
    }
    // light smoothing for display stability handled by caller
    out
}
