#[cfg(not(windows))]
use std::path::Path;
use std::sync::{Arc, OnceLock};

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};

static TAMIL_FONT_BYTES: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
static DEVANAGARI_FONT_BYTES: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
const PRIMARY_SANS_BYTES: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

pub fn tamil_font_bytes() -> Option<Arc<Vec<u8>>> {
    TAMIL_FONT_BYTES.get().cloned()
}

pub fn devanagari_font_bytes() -> Option<Arc<Vec<u8>>> {
    DEVANAGARI_FONT_BYTES.get().cloned()
}

pub fn primary_sans_bytes() -> &'static [u8] {
    PRIMARY_SANS_BYTES
}

// Surfaces (from design/FlacBox.figcraft frames 449-3110 & src/index.css)
pub const CANVAS: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x23, 0x23, 0x26);
pub const RAISED: Color32 = Color32::from_rgb(0x34, 0x34, 0x38);
pub const TRACK: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3E);
pub const BADGE: Color32 = Color32::from_rgb(0x32, 0x32, 0x36);

// Ink
pub const INK: Color32 = Color32::WHITE;
pub const INK_SOFT: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
pub const INK_DIM: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xAA);
pub const INK_FAINT: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
pub const CODEC: Color32 = Color32::from_rgb(0xD1, 0xD1, 0xD6);

// Accent
pub const ACCENT: Color32 = Color32::from_rgb(0xD4, 0x1C, 0x3B);
pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(0xFA, 0x24, 0x3C);

// Traffic lights
pub const WIN_CLOSE: Color32 = Color32::from_rgb(0xFF, 0x5F, 0x57);
pub const WIN_MIN: Color32 = Color32::from_rgb(0xFE, 0xBC, 0x2E);
pub const WIN_MAX: Color32 = Color32::from_rgb(0x28, 0xC8, 0x40);

// Hairlines and glass (premultiplied white at alpha 20, 36, 15, 13, 18)
pub const LINE: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
pub const LINE_BRIGHT: Color32 = Color32::from_rgba_premultiplied(36, 36, 36, 36);
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
pub const GLASS_SOFT: Color32 = Color32::from_rgba_premultiplied(13, 13, 13, 13);
pub const GLASS_STRONG: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18);

// Radii
pub const RADIUS_CARD: f32 = 12.0;

// Type scale (Figcraft frames 449 / 2219)
pub const TEXT_PAGE: f32 = 28.0;
pub const TEXT_HERO: f32 = 32.0;
pub const TEXT_SECTION: f32 = 20.0;
pub const TEXT_NAV: f32 = 14.0;
pub const TEXT_BODY: f32 = 13.0;
pub const TEXT_META: f32 = 12.0;

pub fn card_rounding() -> CornerRadius {
    CornerRadius::same(RADIUS_CARD as u8)
}

pub fn apply_figcraft_theme(ctx: &egui::Context) {
    configure_fonts(ctx);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = CANVAS;
    visuals.window_fill = CANVAS;
    visuals.extreme_bg_color = SIDEBAR;
    visuals.faint_bg_color = GLASS_SOFT;
    visuals.selection.bg_fill = ACCENT_BRIGHT.gamma_multiply(0.24);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BRIGHT);

    visuals.widgets.noninteractive.bg_fill = GLASS_SOFT;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK_SOFT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = GLASS;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK_SOFT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = GLASS_STRONG;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, LINE_BRIGHT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = RAISED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, LINE_BRIGHT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 0.0,
        bar_inner_margin: 0.0,
        bar_outer_margin: 0.0,
        ..egui::style::ScrollStyle::solid()
    };
    ctx.set_style(style);
}

#[cfg(not(windows))]
fn try_load_font(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if Path::new(path).exists() {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(bytes);
            }
        }
    }
    None
}

#[cfg(windows)]
fn try_load_windows_font(filenames: &[&str]) -> Option<Vec<u8>> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let windir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    dirs.push(windir.join("Fonts"));
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(
            std::path::PathBuf::from(local)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts"),
        );
    }
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        for name in filenames {
            let candidate = dir.join(name);
            if candidate.exists() {
                if let Ok(bytes) = std::fs::read(&candidate) {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn try_load_system_sf_font(filenames: &[&str]) -> Option<Vec<u8>> {
    let mut dirs: Vec<std::path::PathBuf> = vec![
        std::path::PathBuf::from("/usr/share/fonts"),
        std::path::PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".local/share/fonts"));
    }
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        for name in filenames {
            let direct = dir.join(name);
            if direct.exists() {
                if let Ok(bytes) = std::fs::read(&direct) {
                    return Some(bytes);
                }
            }
            for sub in ["OTF", "TTF", "sf-pro", "SF-Pro", "apple", "SanFrancisco"] {
                let candidate = dir.join(sub).join(name);
                if candidate.exists() {
                    if let Ok(bytes) = std::fs::read(&candidate) {
                        return Some(bytes);
                    }
                }
            }
        }
    }
    None
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Bundled BitChord-PC fonts (Inter + SF Pro Display)
    let bundled: &[(&str, &[u8])] = &[
        ("inter-regular", include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
        ("inter-semibold", PRIMARY_SANS_BYTES),
        ("inter-bold", include_bytes!("../../assets/fonts/Inter-ExtraBold.ttf")),
        ("sfpro-regular", include_bytes!("../../assets/fonts/SFProDisplay-Regular.otf")),
        ("sfpro-semibold", include_bytes!("../../assets/fonts/SFProDisplay-SemiBold.otf")),
        ("sfpro-bold", include_bytes!("../../assets/fonts/SFProDisplay-Bold.otf")),
    ];
    for (name, bytes) in bundled {
        fonts
            .font_data
            .insert((*name).to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    // Prefer locally installed system SF Pro Display fonts when present
    let sf_system_candidates: &[(&str, &[&str])] = &[
        (
            "sfpro-regular",
            &[
                "SF-Pro-Display-Regular.otf",
                "SF-Pro-Display-Regular.ttf",
                "SFProDisplay-Regular.otf",
                "SF-Pro.ttf",
            ],
        ),
        (
            "sfpro-semibold",
            &[
                "SF-Pro-Display-Semibold.otf",
                "SF-Pro-Display-Semibold.ttf",
                "SFProDisplay-SemiBold.otf",
            ],
        ),
        (
            "sfpro-bold",
            &[
                "SF-Pro-Display-Bold.otf",
                "SF-Pro-Display-Bold.ttf",
                "SFProDisplay-Bold.otf",
            ],
        ),
    ];
    for (name, files) in sf_system_candidates {
        if let Some(bytes) = try_load_system_sf_font(files) {
            fonts
                .font_data
                .insert((*name).to_owned(), Arc::new(FontData::from_owned(bytes)));
        }
    }

    // Unicode fallback fonts (Tamil/Indic)
    let mut fallbacks: Vec<String> = Vec::new();
    #[cfg(not(windows))]
    {
        let fallback_candidates: &[(&str, &[&str])] = &[
            (
                "noto_tamil",
                &[
                    "/usr/share/fonts/noto/NotoSansTamil-Bold.ttf",
                    "/usr/share/fonts/noto/NotoSansTamil-Regular.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSansTamil-Bold.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSansTamil-Regular.ttf",
                ],
            ),
            (
                "noto_devanagari",
                &[
                    "/usr/share/fonts/noto/NotoSansDevanagari-Bold.ttf",
                    "/usr/share/fonts/noto/NotoSansDevanagari-Regular.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Bold.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
                ],
            ),
        ];

        for (name, paths) in fallback_candidates {
            if let Some(bytes) = try_load_font(paths) {
                if *name == "noto_tamil" {
                    let _ = TAMIL_FONT_BYTES.set(Arc::new(bytes.clone()));
                } else if *name == "noto_devanagari" {
                    let _ = DEVANAGARI_FONT_BYTES.set(Arc::new(bytes.clone()));
                }
                fonts
                    .font_data
                    .insert((*name).to_owned(), Arc::new(FontData::from_owned(bytes)));
                fallbacks.push((*name).to_owned());
            }
        }
    }
    #[cfg(windows)]
    {
        let win_fallbacks: &[(&str, &[&str])] = &[
            ("win_tamil", &["NirmalaB.ttf", "Nirmala.ttf", "latha.ttf"]),
            ("win_segoe", &["segoeui.ttf", "segoeuib.ttf"]),
        ];
        for (name, files) in win_fallbacks {
            if let Some(bytes) = try_load_windows_font(files) {
                if *name == "win_tamil" {
                    let shared = Arc::new(bytes.clone());
                    let _ = TAMIL_FONT_BYTES.set(Arc::clone(&shared));
                    let _ = DEVANAGARI_FONT_BYTES.set(shared);
                }
                fonts
                    .font_data
                    .insert((*name).to_owned(), Arc::new(FontData::from_owned(bytes)));
                fallbacks.push((*name).to_owned());
            }
        }
    }

    let mut register_family = |family: FontFamily, primary: &[&str]| {
        let mut chain: Vec<String> = primary.iter().map(|s| (*s).to_owned()).collect();
        chain.extend(fallbacks.iter().cloned());
        if let Some(existing) = fonts.families.get(&FontFamily::Proportional) {
            for f in existing {
                if !chain.contains(f) {
                    chain.push(f.clone());
                }
            }
        }
        fonts.families.insert(family, chain);
    };

    register_family(FontFamily::Proportional, &["inter-regular"]);
    register_family(FontFamily::Name("semibold".into()), &["inter-semibold"]);
    register_family(FontFamily::Name("bold".into()), &["inter-bold"]);
    register_family(
        FontFamily::Name("sfpro-regular".into()),
        &["sfpro-regular", "inter-regular"],
    );
    register_family(
        FontFamily::Name("sfpro-semibold".into()),
        &["sfpro-semibold", "inter-semibold"],
    );
    register_family(
        FontFamily::Name("sfpro-bold".into()),
        &["sfpro-bold", "inter-bold"],
    );

    ctx.set_fonts(fonts);
}

