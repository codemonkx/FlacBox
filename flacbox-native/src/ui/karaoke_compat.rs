//! Compatibility & adapter layer for `.lrc` lyrics parsing and typography.

pub mod lyrics {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub enum Sync {
        None,
        Line,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Line {
        pub start: i32,
        pub text: String,
    }

    #[derive(Clone, Debug)]
    pub struct Lyrics {
        pub lines: Vec<Line>,
        pub sync: Sync,
    }

    /// Convert FlacBox raw `.lrc` / plain lyrics text into `Lyrics`.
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
                .map(|(i, (_, text))| Line {
                    start: i as i32 * step,
                    text,
                })
                .collect();
            return Some(Lyrics {
                lines,
                sync: Sync::None,
            });
        }

        let lines = parsed
            .into_iter()
            .filter_map(|(ts, text)| ts.map(|start| Line { start, text }))
            .collect();

        Some(Lyrics {
            lines,
            sync: Sync::Line,
        })
    }

    fn parse_lrc_ms(tag: &str) -> Option<i32> {
        let (min_s, sec_s) = tag.split_once(':')?;
        let mins: i64 = min_s.trim().parse().ok()?;
        let secs: f64 = sec_s.trim().parse().ok()?;
        Some((mins * 60_000 + (secs * 1000.0).round() as i64) as i32)
    }
}

pub mod preset {
    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub enum Weight {
        #[default]
        Bold,
    }
}

pub mod theme {
    use egui::{FontFamily, FontId};

    use super::preset::Weight;

    pub fn lyric_font_for(font: &str, weight: Weight, size: f32, _sample: &str) -> FontId {
        let fam = if font.eq_ignore_ascii_case("sfpro") {
            match weight {
                Weight::Bold => FontFamily::Name("sfpro-bold".into()),
            }
        } else {
            match weight {
                Weight::Bold => FontFamily::Name("bold".into()),
            }
        };
        FontId::new(size, fam)
    }
}
