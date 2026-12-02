//! Dark-first theme, high-contrast color palette, spacing, and system-font fallback helpers.

use std::{fs, path::PathBuf, sync::Arc};

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Visuals};

// Surface hierarchy (deep slate-charcoal base with subtle cool elevation)
pub const BG_CANVAS: Color32 = Color32::from_rgb(19, 22, 28);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(27, 32, 41);
pub const SURFACE_CARD: Color32 = Color32::from_rgb(26, 31, 40);
pub const SURFACE_INPUT: Color32 = Color32::from_rgb(13, 16, 21);
pub const SURFACE_CODE: Color32 = Color32::from_rgb(14, 18, 24);
pub const CODE_INLINE_BG: Color32 = Color32::from_rgb(36, 42, 54);

// Borders and dividers
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(46, 53, 69);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(65, 75, 97);
pub const BORDER_ACCENT: Color32 = Color32::from_rgb(95, 163, 240);

// Text hierarchy (tuned for WCAG AA/AAA legibility on dark surfaces)
pub const TEXT_STRONG: Color32 = Color32::from_rgb(242, 245, 250);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(214, 220, 230);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(157, 168, 186);
pub const TEXT_SELECTED_SECONDARY: Color32 = Color32::from_rgb(196, 208, 226);

// Interactive rows and selections
pub const ROW_HOVER_BG: Color32 = Color32::from_rgb(31, 37, 48);
pub const ROW_HOVER_BORDER: Color32 = Color32::from_rgb(62, 74, 96);
pub const ROW_SELECTED_BG: Color32 = Color32::from_rgb(28, 61, 99);
pub const ROW_SELECTED_BORDER: Color32 = Color32::from_rgb(88, 158, 232);

// Buttons and semantic actions
pub const BUTTON_BG: Color32 = Color32::from_rgb(38, 45, 59);
pub const BUTTON_HOVER_BG: Color32 = Color32::from_rgb(49, 58, 75);
pub const BUTTON_ACTIVE_BG: Color32 = Color32::from_rgb(40, 62, 92);

pub const ACCENT_BG: Color32 = Color32::from_rgb(35, 88, 153);
pub const ACCENT_HOVER_BG: Color32 = Color32::from_rgb(43, 106, 184);
pub const ACCENT_ACTIVE_BG: Color32 = Color32::from_rgb(30, 75, 130);
pub const ACCENT_BORDER: Color32 = Color32::from_rgb(92, 158, 235);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(248, 251, 255);

pub const SUCCESS_BG: Color32 = Color32::from_rgb(30, 92, 66);
pub const SUCCESS_HOVER_BG: Color32 = Color32::from_rgb(36, 110, 80);
pub const SUCCESS_ACTIVE_BG: Color32 = Color32::from_rgb(24, 76, 54);
pub const SUCCESS_BORDER: Color32 = Color32::from_rgb(66, 168, 124);
pub const SUCCESS_TEXT: Color32 = Color32::from_rgb(226, 255, 243);

pub const DANGER_BG: Color32 = Color32::from_rgb(92, 35, 40);
pub const DANGER_HOVER_BG: Color32 = Color32::from_rgb(120, 45, 52);
pub const DANGER_ACTIVE_BG: Color32 = Color32::from_rgb(76, 28, 33);
pub const DANGER_BORDER: Color32 = Color32::from_rgb(176, 76, 86);
pub const DANGER_TEXT: Color32 = Color32::from_rgb(255, 227, 229);

// Badges, chips, and search highlights
pub const BADGE_CLI_BG: Color32 = Color32::from_rgb(22, 51, 46);
pub const BADGE_CLI_BORDER: Color32 = Color32::from_rgb(44, 98, 88);
pub const BADGE_CLI_TEXT: Color32 = Color32::from_rgb(124, 229, 202);

pub const BADGE_URL_BG: Color32 = Color32::from_rgb(23, 46, 74);
pub const BADGE_URL_BORDER: Color32 = Color32::from_rgb(48, 92, 145);
pub const BADGE_URL_TEXT: Color32 = Color32::from_rgb(138, 199, 255);

pub const CHIP_BG: Color32 = Color32::from_rgb(35, 41, 54);
pub const CHIP_BORDER: Color32 = Color32::from_rgb(58, 68, 88);
pub const CHIP_TEXT: Color32 = Color32::from_rgb(208, 216, 229);

pub const HIGHLIGHT_FG: Color32 = Color32::from_rgb(255, 224, 130);

/// Translucent amber tint behind matched search spans.
pub fn highlight_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(245, 190, 60, 56)
}

// Feedback colors
pub const WARN_FG: Color32 = Color32::from_rgb(255, 188, 92);
pub const ERROR_FG: Color32 = Color32::from_rgb(255, 128, 118);
pub const HYPERLINK_FG: Color32 = Color32::from_rgb(116, 188, 255);

/// Builds the high-contrast dark visuals used by the app.
pub fn dark_visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;

    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = SURFACE_ELEVATED;
    visuals.window_stroke = Stroke::new(1.0, BORDER_STRONG);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);

    visuals.faint_bg_color = ROW_HOVER_BG;
    visuals.extreme_bg_color = SURFACE_INPUT;
    visuals.text_edit_bg_color = Some(SURFACE_INPUT);
    visuals.code_bg_color = CODE_INLINE_BG;

    visuals.weak_text_color = Some(TEXT_SECONDARY);
    visuals.hyperlink_color = HYPERLINK_FG;
    visuals.warn_fg_color = WARN_FG;
    visuals.error_fg_color = ERROR_FG;

    visuals.selection.bg_fill = ROW_SELECTED_BG;
    visuals.selection.stroke = Stroke::new(1.0, BORDER_ACCENT);

    visuals.text_cursor.stroke = Stroke::new(2.0, BORDER_ACCENT);

    visuals.widgets.noninteractive.weak_bg_fill = BG_CANVAS;
    visuals.widgets.noninteractive.bg_fill = SURFACE_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.weak_bg_fill = BUTTON_BG;
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(45, 52, 67);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.weak_bg_fill = BUTTON_HOVER_BG;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(56, 66, 86);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT_STRONG);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.weak_bg_fill = BUTTON_ACTIVE_BG;
    visuals.widgets.active.bg_fill = Color32::from_rgb(49, 77, 115);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(130, 184, 248));
    visuals.widgets.active.fg_stroke = Stroke::new(2.0, TEXT_STRONG);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(42, 50, 66);
    visuals.widgets.open.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    visuals
}

/// Frame for top and bottom chrome bars (search header, status bar, configure bars).
pub fn bar_frame(_style: &egui::Style) -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE_ELEVATED)
        .inner_margin(Margin::symmetric(12, 6))
}

/// Frame for the main canvas panels.
pub fn canvas_frame(_style: &egui::Style) -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CANVAS)
        .inner_margin(Margin::same(10))
}

/// Frame for grouped cards (notes, editor sections, empty states, dialogs).
pub fn card_frame(_style: &egui::Style) -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
}

/// Applies the default dark theme, high-contrast widget colors, and system CJK font fallback once.
pub fn apply(ctx: &egui::Context) {
    #[allow(deprecated)]
    let applied_id = egui::Id::new("quickhelp_theme_applied");
    if !ctx.data(|data| data.get_temp::<bool>(applied_id).unwrap_or(false)) {
        ctx.data_mut(|data| data.insert_temp(applied_id, true));
        ctx.set_theme(egui::Theme::Dark);
        ctx.set_visuals_of(egui::Theme::Dark, dark_visuals());
        let spacing = |style: &mut egui::Style| {
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.interact_size = egui::vec2(40.0, 28.0);
        };
        ctx.style_mut_of(egui::Theme::Dark, spacing);
        ctx.style_mut_of(egui::Theme::Light, spacing);
    }
    load_system_fallback(ctx);
}

fn load_system_fallback(ctx: &egui::Context) {
    #[allow(deprecated)]
    let attempted_id = egui::Id::new("quickhelp_system_font_fallback_attempted");
    if ctx.data(|data| data.get_temp::<bool>(attempted_id).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(attempted_id, true));

    let Some(path) = fallback_font_path() else {
        return;
    };
    let Ok(bytes) = fs::read(path) else {
        return;
    };

    let mut fonts = ctx.fonts(|fonts| fonts.definitions().clone());
    let name = "quickhelp_system_cjk_fallback".to_owned();
    fonts
        .font_data
        .insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let fallbacks = fonts.families.entry(family).or_default();
        if !fallbacks.contains(&name) {
            fallbacks.push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
}

fn fallback_font_path() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let mut candidates = Vec::new();
        collect_noto_fonts(std::path::Path::new("/usr/share/fonts"), 6, &mut candidates);
        candidates.sort_by_key(|path| {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            (
                !name.contains("Regular"),
                !name.ends_with(".ttc"),
                name.to_owned(),
            )
        });
        return candidates.into_iter().next();
    }
    #[cfg(target_os = "windows")]
    {
        return [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\YuGothM.ttc",
        ]
        .into_iter()
        .map(PathBuf::from)
        .find(|path| path.is_file());
    }
    #[cfg(target_os = "macos")]
    {
        return ["/System/Library/Fonts/PingFang.ttc"]
            .into_iter()
            .map(PathBuf::from)
            .find(|path| path.is_file());
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(target_os = "linux")]
fn collect_noto_fonts(dir: &std::path::Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_noto_fonts(&path, depth - 1, found);
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("NotoSansCJK"))
        {
            found.push(path);
        }
    }
}
