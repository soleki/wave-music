use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LyricStyle {
    Classic,
    Apple,
    Glow,
    Spotlight,
    Burn,
    Karaoke,
    Minimal,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub author: String,
    pub bg: [u8; 3],
    pub panel: [u8; 3],
    pub panel2: [u8; 3],
    pub accent: [u8; 3],
    pub accent2: [u8; 3],
    pub text: [u8; 3],
    pub subtext: [u8; 3],
    pub lyric_style: LyricStyle,
    pub roundness: f32,
}

fn t(id: &str, name: &str, author: &str, bg: [u8; 3], panel: [u8; 3], accent: [u8; 3],
     accent2: [u8; 3], lyric_style: LyricStyle, roundness: f32) -> Theme {
    Theme {
        id: id.into(), name: name.into(), author: author.into(),
        bg, panel, panel2: [panel[0].saturating_add(10), panel[1].saturating_add(10), panel[2].saturating_add(10)],
        accent, accent2, text: [242, 242, 245], subtext: [165, 165, 175],
        lyric_style, roundness,
    }
}

pub fn builtin_themes() -> Vec<Theme> {
    vec![
        t("classic", "Classic", "Wave", [12, 12, 14], [24, 24, 28], [255, 45, 45], [255, 120, 90], LyricStyle::Classic, 12.0),
        t("apple", "Apple Music", "tposejank", [18, 8, 12], [34, 20, 26], [250, 45, 72], [120, 80, 255], LyricStyle::Apple, 16.0),
        t("glow", "Lyric Glow", "MatiuxXcd", [10, 6, 20], [22, 16, 40], [168, 85, 247], [56, 189, 248], LyricStyle::Glow, 14.0),
        t("spotlight", "Spotlight", "boidushya", [8, 8, 10], [18, 18, 22], [255, 255, 255], [255, 214, 64], LyricStyle::Spotlight, 8.0),
        t("burn", "Burn", "semicolonhope", [16, 4, 4], [28, 10, 10], [255, 90, 60], [255, 170, 60], LyricStyle::Burn, 10.0),
        t("karaoke", "Opacity Karaoke", "semicolonhope", [6, 14, 18], [14, 28, 34], [45, 212, 191], [96, 165, 250], LyricStyle::Karaoke, 12.0),
        t("amoled", "AMOLED Pure Black", "Wave", [0, 0, 0], [10, 10, 10], [255, 45, 45], [255, 45, 45], LyricStyle::Minimal, 10.0),
        t("material", "Material 3", "adidotzip", [20, 24, 32], [32, 38, 52], [140, 180, 255], [200, 160, 255], LyricStyle::Classic, 20.0),
        t("sunset", "Sunset Drive", "Wave", [24, 10, 18], [40, 20, 34], [255, 122, 89], [255, 59, 105], LyricStyle::Glow, 14.0),
        t("ocean", "Deep Ocean", "Wave", [4, 14, 24], [10, 30, 46], [56, 189, 248], [45, 212, 191], LyricStyle::Apple, 16.0),
        t("forest", "Forest Focus", "Wave", [8, 20, 12], [16, 36, 22], [74, 222, 128], [250, 204, 21], LyricStyle::Minimal, 10.0),
        t("mono", "Minimal Mono", "semicolonhope", [14, 14, 14], [24, 24, 24], [235, 235, 235], [160, 160, 160], LyricStyle::Minimal, 6.0),
        t("spicy", "Spicy", "olafix52", [22, 22, 26], [36, 36, 44], [255, 0, 128], [255, 140, 0], LyricStyle::Karaoke, 18.0),
        t("recovery", "reCover", "mukeenanyafiq", [12, 18, 24], [22, 32, 42], [125, 211, 252], [249, 168, 212], LyricStyle::Apple, 16.0),
    ]
}

/// 10-band presets: 31, 62, 125, 250, 500, 1k, 2k, 4k, 8k, 16k Hz
pub fn eq_presets() -> Vec<(&'static str, [f32; 10])> {
    vec![
        ("Flat", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ("Bass Boost", [8.0, 7.0, 5.0, 3.0, 1.0, 0.0, 0.0, 1.0, 2.0, 3.0]),
        ("Vocal", [-3.0, -1.0, 2.0, 4.0, 5.0, 5.0, 4.0, 3.0, 2.0, 1.0]),
        ("Treble+", [0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]),
        ("Dance", [6.0, 4.0, 1.0, -2.0, -3.0, -1.0, 1.0, 3.0, 4.0, 5.0]),
        ("Lo-Fi", [5.0, 4.0, 2.0, 0.0, -1.0, -2.0, -3.0, -4.0, -5.0, -6.0]),
        ("Classical", [-2.0, 0.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0, -1.0]),
        ("Rock", [5.0, 3.0, -1.0, -3.0, -1.0, 1.0, 2.0, 3.0, 4.0, 6.0]),
        ("Night", [3.0, 2.0, 1.0, 0.0, -1.0, -2.0, -3.0, -4.0, -5.0, -6.0]),
        ("Vinyl Warmth", [6.0, 4.0, 2.0, 0.0, -1.0, 0.0, 1.0, -1.0, -3.0, -5.0]),
    ]
}

impl Theme {
    pub fn all(custom: &[Theme]) -> Vec<Theme> {
        let mut v = builtin_themes();
        v.extend(custom.iter().cloned());
        v
    }
    pub fn by_id(id: &str, custom: &[Theme]) -> Theme {
        Self::all(custom).into_iter().find(|t| t.id == id)
            .unwrap_or_else(|| builtin_themes()[0].clone())
    }
}
