//! Compatibility & adapter layer for BitChord-PC's `karaoke.rs` renderer.

pub mod lyrics {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub enum Sync {
        None,
        Line,
        Word,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Provider {
        LrclibSynced,
        LrclibPlain,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct Part {
        pub start: i32,
        pub dur: i32,
        pub text: String,
        pub bg: bool,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Line {
        pub start: i32,
        pub dur: i32,
        pub text: String,
        pub parts: Vec<Part>,
        pub agent: Option<String>,
        pub instrumental: bool,
        pub translations: Vec<(String, String)>,
        pub romanization: Option<String>,
        pub timed_roman: Vec<Part>,
    }

    impl Line {
        pub fn end(&self) -> i32 {
            self.start + self.dur
        }
    }

    #[derive(Clone, Debug)]
    pub struct Lyrics {
        pub lines: Vec<Line>,
        pub sync: Sync,
        pub provider: Provider,
        pub language: Option<String>,
        pub songwriters: Vec<String>,
    }

    /// Convert FlacBox raw `.lrc` / plain lyrics text into BitChord's `Lyrics` +
    /// character-pro-rated `Part`s so every local track gets full word-by-word
    /// gradient sweeps, held-word glow, staggered scroll, and cached Gaussian blur.
    pub fn from_raw_lrc(raw: &str, track_duration_ms: u64) -> Option<Lyrics> {
        let mut parsed: Vec<(Option<i32>, String)> = Vec::new();
        for raw_line in raw.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix('[') {
                if let Some((tag, text)) = rest.split_once(']') {
                    if let Some(ms) = parse_lrc_ms(tag) {
                        let clean = text.trim();
                        if !clean.is_empty() {
                            parsed.push((Some(ms), clean.to_string()));
                        }
                        continue;
                    }
                }
            }
            parsed.push((None, trimmed.to_string()));
        }

        if parsed.is_empty() {
            return None;
        }

        let has_synced = parsed.iter().any(|(ts, _)| ts.is_some());
        if !has_synced {
            let total_ms = track_duration_ms.max(60_000) as i32;
            let count = parsed.len().max(1) as i32;
            let step = (total_ms / count).max(2_500);
            let lines = parsed
                .into_iter()
                .enumerate()
                .map(|(i, (_, text))| {
                    let start = i as i32 * step;
                    let dur = step;
                    let parts = prorate_words(&text, start, dur);
                    Line {
                        start,
                        dur,
                        text,
                        parts,
                        ..Default::default()
                    }
                })
                .collect();
            return Some(Lyrics {
                lines,
                sync: Sync::None,
                provider: Provider::LrclibPlain,
                language: None,
                songwriters: Vec::new(),
            });
        }

        let timed: Vec<(i32, String)> = parsed
            .into_iter()
            .filter_map(|(ts, text)| ts.map(|ms| (ms, text)))
            .collect();

        let fallback_end = (track_duration_ms as i32).max(
            timed.last().map(|(s, _)| *s + 4_500).unwrap_or(4_500),
        );

        let mut lines = Vec::with_capacity(timed.len());
        for i in 0..timed.len() {
            let (start, ref text) = timed[i];
            let next_start = timed
                .get(i + 1)
                .map(|(s, _)| *s)
                .unwrap_or(fallback_end);
            let dur = (next_start - start).clamp(600, 12_000);
            let parts = prorate_words(text, start, dur);
            lines.push(Line {
                start,
                dur,
                text: text.clone(),
                parts,
                ..Default::default()
            });
        }

        Some(Lyrics {
            lines,
            sync: Sync::Line,
            provider: Provider::LrclibSynced,
            language: None,
            songwriters: Vec::new(),
        })
    }

    fn parse_lrc_ms(tag: &str) -> Option<i32> {
        let (min_s, sec_s) = tag.split_once(':')?;
        let mins: i64 = min_s.trim().parse().ok()?;
        let secs: f64 = sec_s.trim().parse().ok()?;
        Some((mins * 60_000 + (secs * 1000.0).round() as i64) as i32)
    }

    fn prorate_words(text: &str, line_start: i32, line_dur: i32) -> Vec<Part> {
        let tokens: Vec<&str> = text.split_inclusive(char::is_whitespace).collect();
        if tokens.is_empty() {
            return Vec::new();
        }
        tokens
            .into_iter()
            .map(|token| Part {
                start: line_start,
                dur: line_dur,
                text: token.to_string(),
                bg: false,
            })
            .collect()
    }
}

pub mod preset {
    use egui::Color32;

    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub enum Align {
        #[default]
        Left,
        Center,
        Right,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub enum Weight {
        Regular,
        Semibold,
        #[default]
        Bold,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub enum Fill {
        #[default]
        Sweep,
        Word,
        Line,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub enum BlurScope {
        #[default]
        All,
        Past,
        Upcoming,
    }

    #[derive(Clone, Default)]
    pub struct ThemeCss {
        pub font_rem: Vec<[f32; 2]>,
        pub font_weight: Option<u16>,
        pub past: Option<[f32; 2]>,
        pub upcoming: Option<[f32; 2]>,
        pub opacity_transition: Option<[f32; 2]>,
        pub filter_transition: Option<[f32; 2]>,
        pub glow_alpha: Option<f32>,
        pub long_word_glow_alpha: Option<f32>,
        pub no_wobble: bool,
        pub letter_wave: Option<[f32; 4]>,
        pub background_em: Option<f32>,
        pub hover_scale: Option<f32>,
        pub padding_inline: Option<[f32; 2]>,
    }

    #[derive(Clone)]
    pub struct LyricStyle {
        pub align: Align,
        pub weight: Weight,
        pub font: String,
        pub size: f32,
        pub line_gap: f32,
        pub anchor: f32,
        pub fill: Fill,
        pub active_alpha: f32,
        pub inactive_alpha: f32,
        pub falloff: f32,
        pub min_alpha: f32,
        pub past_alpha: Option<f32>,
        pub sung_color: String,
        pub blur: f32,
        pub blur_scope: BlurScope,
        pub glow: f32,
        pub glow_color: String,
        pub active_scale: f32,
        pub lift: f32,
        pub css: Option<ThemeCss>,
    }

    impl Default for LyricStyle {
        fn default() -> Self {
            Self {
                align: Align::Left,
                weight: Weight::Bold,
                font: "sfpro".into(),
                size: 1.42,
                line_gap: 0.6,
                anchor: 0.40,
                fill: Fill::Line,
                active_alpha: 0.30,
                inactive_alpha: 0.30,
                falloff: 0.01,
                min_alpha: 0.22,
                past_alpha: Some(0.28),
                sung_color: "white".into(),
                blur: 2.0,
                blur_scope: BlurScope::All,
                glow: 0.45,
                glow_color: "white".into(),
                active_scale: 1.05,
                lift: 3.0,
                css: None,
            }
        }
    }

    pub fn paint(name: &str, accent: Color32) -> Color32 {
        match name {
            "accent" | "cover" => accent,
            "white" | "" => Color32::WHITE,
            s => hex(s).unwrap_or(Color32::WHITE),
        }
    }

    fn hex(s: &str) -> Option<Color32> {
        let s = s.strip_prefix('#')?;
        if s.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Color32::from_rgb(
            (v >> 16) as u8,
            (v >> 8) as u8,
            v as u8,
        ))
    }
}

pub mod theme {
    use egui::{Color32, FontFamily, FontId};

    use super::preset::Weight;

    pub fn with_alpha(c: Color32, a: f32) -> Color32 {
        let a = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
    }

    pub fn regular(size: f32) -> FontId {
        FontId::new(size, FontFamily::Proportional)
    }

    pub fn semibold(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("semibold".into()))
    }

    pub fn bold(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("bold".into()))
    }

    pub fn effective_font(font: &str) -> String {
        if font.is_empty() {
            "sfpro".to_string()
        } else {
            font.to_string()
        }
    }

    pub fn font_choice() -> String {
        "Inter".to_string()
    }

    pub fn font_choice_is(target: &str) -> bool {
        target == "Inter"
    }

    pub fn lyric_font_for(font: &str, weight: Weight, size: f32, _sample: &str) -> FontId {
        let fam = if font.eq_ignore_ascii_case("sfpro") {
            match weight {
                Weight::Regular => FontFamily::Name("sfpro-regular".into()),
                Weight::Semibold => FontFamily::Name("sfpro-semibold".into()),
                Weight::Bold => FontFamily::Name("sfpro-bold".into()),
            }
        } else {
            match weight {
                Weight::Regular => FontFamily::Proportional,
                Weight::Semibold => FontFamily::Name("semibold".into()),
                Weight::Bold => FontFamily::Name("bold".into()),
            }
        };
        FontId::new(size, fam)
    }

    pub fn install_fonts(_ctx: &egui::Context, _font: &str) {}

    pub fn anim(ctx: &egui::Context, id: impl std::hash::Hash, target: f32, dur_s: f32) -> f32 {
        ctx.animate_value_with_time(egui::Id::new(id), target, dur_s)
    }

    pub fn anim_bool(ctx: &egui::Context, id: impl std::hash::Hash, on: bool, dur_s: f32) -> f32 {
        ctx.animate_bool_with_time(egui::Id::new(id), on, dur_s)
    }
}

pub mod bidi {
    pub fn has_rtl(text: &str) -> bool {
        text.chars().any(|c| {
            let u = c as u32;
            (0x0590..=0x08FF).contains(&u) || (0xFB50..=0xFEFF).contains(&u)
        })
    }

    pub fn rtl_base(text: &str) -> bool {
        has_rtl(text)
    }

    pub fn job(text: &str, font: egui::FontId, color: egui::Color32) -> egui::text::LayoutJob {
        egui::text::LayoutJob::simple(text.to_string(), font, color, f32::INFINITY)
    }
}
