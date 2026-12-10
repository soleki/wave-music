# Wave Music — YouTube Music, without the browser (plus more)

A fast, native **YouTube Music desktop player written in Rust** (egui + Symphonia/cpal),
inspired by [ytm-rs](https://grapedjuice.github.io/ytm-rs/) and rebuilt with extra features.
No Electron, no browser window — a single ~12 MB executable.

> Unofficial client. Not affiliated with YouTube. Playback uses public stream resolving
> (yt-dlp / Innertube) and can be affected by YouTube-side changes, exactly like other
> third-party players.

## Run it

**Just double-click `WaveMusic.exe`** in this folder (prebuilt release binary), or build:

```bash
cargo run --release
```

The app is a GUI-subsystem binary, so **no console/command window opens** next to it.
(The hidden `--test-*` modes re-attach to your terminal when run from one.)

First time you play a YouTube Music song, Wave downloads the official **yt-dlp**
helper once (~18 MB) into its app-data folder — that is what reliably resolves
signed streams in 2026. It then buffers songs with HTTP Range requests
(YouTube throttles plain sequential downloads to ~30 KB/s; ranged chunks run at full speed)
and caches them, so replays and offline queueing are instant.

Search, browsing and lyrics work without any helper or account.

## Like ytm-rs

- Home feed with mood chips, Song mixes grid and Listen Again cards, Explore,
  search from the top-bar pill (songs / videos / podcasts / albums / artists / playlists),
  artist & album/playlist pages — straight from YouTube Music's Innertube API
- Browser-style top bar: back / forward / refresh history, collapse-to-rail sidebar
  (hamburger), Settings pinned at the foot of the sidebar
- Word-by-word **synced lyrics** from LRCLib (click a line to seek, ±0.5 s nudge,
  follow toggle), translation row for non-Latin lyrics fetched live,
  embedded lyrics for local files, and `.lrc` file loading
- 14 themes (Classic, Apple Music, Lyric Glow, Spotlight, Burn, Opacity Karaoke,
  AMOLED, Material 3…) with per-theme lyric styles, plus a custom accent colour
  and save-your-own themes
- Queue, shuffle, repeat (off/all/one), next-song preload, autoplay **radio**
- Downloads for offline (best-audio MP3 via yt-dlp when available, else direct M4A),
  played from the file afterwards
- **Local files**: scan Music folders, drop MP3/FLAC/M4A/OGG/OPUS/WAV onto the window,
  tags + cover art via lofty
- Liked songs, playlists, history — all stored locally, no sign-in required
- Mini-player mode, keyboard shortcuts, warped album-art Now Playing backdrop

## Extra features added on top

- **Audio FX + Visualizer** — 10-band EQ with presets (Bass Boost, Vocal, Dance, Lo-Fi,
  Vinyl Warmth…), Schroeder-style reverb, speed control (pitch follows tempo),
  loudness normalization, fade transitions, **sleep timer** (+ end-of-track),
  **A–B loop**, Smart Shuffle (shuffle biased toward the current artist), and
  Bars / Wave / Orb spectrum visualizer driven by the real audio tap
- **Social + Import/Export** — Listen Together jam links (self-contained: encodes the
  queue + start position; each device streams its own audio so sync is approximate),
  Spotify public playlist import matched onto YouTube Music, playlist import/export
  in JSON / M3U8 / CSV, Discord Rich Presence (your own Discord app client ID,
  Settings → Social), Last.fm scrobble + ListenBrainz token scrobbling with test buttons
- **Downloads + Podcasts/Video** — podcast & video search filters, “Open in YouTube”
  from Now Playing, offline downloads manager in Library
- **Themes + Stats/Wrapped** — custom themes, and a Wrapped page: listening time,
  top tracks/artists, hour-of-day chart, skips, and a copyable shareable summary

## Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / pause |
| `Ctrl+→` / `Ctrl+←` | Next / previous |
| `Ctrl+↑` / `Ctrl+↓` | Volume |
| `L` | Now Playing / lyrics |
| `Esc` | Back from Now Playing |

Drop audio files anywhere onto the window to play them.

## Where things live

| What | Where |
|---|---|
| Library, likes, playlists, history, settings | `%APPDATA%\wave-music\library.json` |
| yt-dlp helper | `%APPDATA%\wave-music\yt-dlp.exe` |
| Stream cache | `%LOCALAPPDATA%\wave-music\` |
| Song downloads (default) | `~/Music/Wave Downloads/` (changeable in Settings) |

## Build from source

Needs Rust (stable). Optional: `ffmpeg` on PATH improves yt-dlp MP3 downloads;
without it Wave falls back to direct M4A downloads.

```bash
cargo build --release
# binary: target/release/wave-music.exe
```

### Smoke-test flags (no window needed)

```bash
wave-music --test-search "Billie Eilish Ocean Eyes" [videoId]
wave-music --test-audio <local-audio-file>
wave-music --demo-play "<query>"        # opens Now Playing playing the top result
wave-music --demo-search "<query>"      # opens Search prefilled
wave-music --demo-settings | --demo-stats | --demo-library
```

## How it works

- **UI**: egui / eframe (OpenGL, native window)
- **Audio**: custom Symphonia decode thread → bounded queue → cpal callback, which is
  what makes seek, position, EQ biquads, reverb, A–B loops and the spectrum tap possible
  (rodio's `Sink` exposes none of those)
- **Search/browse**: Innertube `WEB_REMIX` client on `music.youtube.com`
- **Streams**: yt-dlp helper `-g` (VISIONOS-signed URLs) first, direct Innertube
  player clients as fallback; downloads use 1 MiB HTTP Range chunks into `.part`
  files renamed atomically (a closed app mid-download can't poison the cache)
- **Lyrics**: [LRCLib](https://lrclib.net) synced lyrics; translations via Google's
  unofficial translate endpoint in one batch request

## Honest limitations

- **No YouTube sign-in / Premium account features** — guest API only. Your home feed is
  the guest feed; likes/history are local to Wave, not synced to your Google account.
- **Listen Together** links are self-contained start-together links, not a live server
  session — guests stream their own audio, so timing is within a second or two.
- **Crossfade** is a fade-out/fade-in transition (single-output engine), not a true overlap.
- **Speed** changes pitch together with tempo (no separate pitch-shift DSP).
- **Discord** needs a client ID from your own app at discord.dev.
  **Last.fm** scrobbling is signed and sent, but a full OAuth session-key flow
  (browser approval) isn't included yet — use the “Test scrobble” button to see the response.
- OS media keys / close-to-tray aren't hooked yet (in-app shortcuts above work).

## License

GPL-3.0-or-later, like ytm-rs. Lyrics via LRCLib contributors; themes credit their
original Better Lyrics authors in Settings.
