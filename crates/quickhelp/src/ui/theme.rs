//! Runtime dark/light colour palettes, spacing, and system-font fallback helpers.

use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
};

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Visuals};
use quickhelp_core::ThemeMode;

/// Every colour the app paints itself, for one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    // Surface hierarchy
    pub bg_canvas: Color32,
    pub surface_elevated: Color32,
    pub surface_card: Color32,
    pub surface_input: Color32,
    pub surface_code: Color32,
    pub code_inline_bg: Color32,

    // Borders and dividers
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub border_accent: Color32,

    // Text hierarchy
    pub text_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_selected_secondary: Color32,

    // Interactive rows and selections
    pub row_hover_bg: Color32,
    pub row_hover_border: Color32,
    pub row_selected_bg: Color32,
    pub row_selected_border: Color32,

    // Buttons and semantic actions
    pub button_bg: Color32,
    pub button_hover_bg: Color32,
    pub button_active_bg: Color32,

    pub accent_bg: Color32,
    pub accent_hover_bg: Color32,
    pub accent_active_bg: Color32,
    pub accent_border: Color32,
    pub accent_text: Color32,

    pub success_bg: Color32,
    pub success_hover_bg: Color32,
    pub success_active_bg: Color32,
    pub success_border: Color32,
    pub success_text: Color32,

    pub danger_bg: Color32,
    pub danger_hover_bg: Color32,
    pub danger_active_bg: Color32,
    pub danger_border: Color32,
    pub danger_text: Color32,

    // Badges, chips, and search highlights
    pub badge_cli_bg: Color32,
    pub badge_cli_border: Color32,
    pub badge_cli_text: Color32,

    pub badge_url_bg: Color32,
    pub badge_url_border: Color32,
    pub badge_url_text: Color32,

    pub badge_prompt_bg: Color32,
    pub badge_prompt_border: Color32,
    pub badge_prompt_text: Color32,

    pub badge_process_bg: Color32,
    pub badge_process_border: Color32,
    pub badge_process_text: Color32,

    pub chip_bg: Color32,
    pub chip_border: Color32,
    pub chip_text: Color32,

    pub highlight_fg: Color32,
    pub highlight_bg: Color32,

    // Feedback colors
    pub warn_fg: Color32,
    pub error_fg: Color32,
    pub hyperlink_fg: Color32,

    // egui widget details not covered by the semantic colors
    pub widget_inactive_bg: Color32,
    pub widget_hovered_bg: Color32,
    pub widget_active_bg: Color32,
    pub widget_active_border: Color32,
    pub widget_open_bg: Color32,

    // Selected count pills
    pub count_pill_selected_bg: Color32,
    pub count_pill_selected_border: Color32,
}

/// The original dark, high-contrast palette.
pub const DARK: Palette = Palette {
    bg_canvas: Color32::from_rgb(19, 22, 28),
    surface_elevated: Color32::from_rgb(27, 32, 41),
    surface_card: Color32::from_rgb(26, 31, 40),
    surface_input: Color32::from_rgb(13, 16, 21),
    surface_code: Color32::from_rgb(14, 18, 24),
    code_inline_bg: Color32::from_rgb(36, 42, 54),

    border_subtle: Color32::from_rgb(46, 53, 69),
    border_strong: Color32::from_rgb(65, 75, 97),
    border_accent: Color32::from_rgb(95, 163, 240),

    text_strong: Color32::from_rgb(242, 245, 250),
    text_primary: Color32::from_rgb(214, 220, 230),
    text_secondary: Color32::from_rgb(157, 168, 186),
    text_selected_secondary: Color32::from_rgb(196, 208, 226),

    row_hover_bg: Color32::from_rgb(31, 37, 48),
    row_hover_border: Color32::from_rgb(62, 74, 96),
    row_selected_bg: Color32::from_rgb(28, 61, 99),
    row_selected_border: Color32::from_rgb(88, 158, 232),

    button_bg: Color32::from_rgb(38, 45, 59),
    button_hover_bg: Color32::from_rgb(49, 58, 75),
    button_active_bg: Color32::from_rgb(40, 62, 92),

    accent_bg: Color32::from_rgb(35, 88, 153),
    accent_hover_bg: Color32::from_rgb(43, 106, 184),
    accent_active_bg: Color32::from_rgb(30, 75, 130),
    accent_border: Color32::from_rgb(92, 158, 235),
    accent_text: Color32::from_rgb(248, 251, 255),

    success_bg: Color32::from_rgb(30, 92, 66),
    success_hover_bg: Color32::from_rgb(36, 110, 80),
    success_active_bg: Color32::from_rgb(24, 76, 54),
    success_border: Color32::from_rgb(66, 168, 124),
    success_text: Color32::from_rgb(226, 255, 243),

    danger_bg: Color32::from_rgb(92, 35, 40),
    danger_hover_bg: Color32::from_rgb(120, 45, 52),
    danger_active_bg: Color32::from_rgb(76, 28, 33),
    danger_border: Color32::from_rgb(176, 76, 86),
    danger_text: Color32::from_rgb(255, 227, 229),

    badge_cli_bg: Color32::from_rgb(22, 51, 46),
    badge_cli_border: Color32::from_rgb(44, 98, 88),
    badge_cli_text: Color32::from_rgb(124, 229, 202),

    badge_url_bg: Color32::from_rgb(23, 46, 74),
    badge_url_border: Color32::from_rgb(48, 92, 145),
    badge_url_text: Color32::from_rgb(138, 199, 255),

    badge_prompt_bg: Color32::from_rgb(46, 22, 51),
    badge_prompt_border: Color32::from_rgb(98, 44, 108),
    badge_prompt_text: Color32::from_rgb(229, 124, 242),

    badge_process_bg: Color32::from_rgb(22, 51, 22),
    badge_process_border: Color32::from_rgb(44, 98, 44),
    badge_process_text: Color32::from_rgb(124, 229, 124),

    chip_bg: Color32::from_rgb(35, 41, 54),
    chip_border: Color32::from_rgb(58, 68, 88),
    chip_text: Color32::from_rgb(208, 216, 229),

    highlight_fg: Color32::from_rgb(255, 224, 130),
    highlight_bg: Color32::from_rgba_unmultiplied_const(245, 190, 60, 56),

    warn_fg: Color32::from_rgb(255, 188, 92),
    error_fg: Color32::from_rgb(255, 128, 118),
    hyperlink_fg: Color32::from_rgb(116, 188, 255),

    widget_inactive_bg: Color32::from_rgb(45, 52, 67),
    widget_hovered_bg: Color32::from_rgb(56, 66, 86),
    widget_active_bg: Color32::from_rgb(49, 77, 115),
    widget_active_border: Color32::from_rgb(130, 184, 248),
    widget_open_bg: Color32::from_rgb(42, 50, 66),

    count_pill_selected_bg: Color32::from_rgb(38, 80, 128),
    count_pill_selected_border: Color32::from_rgb(98, 162, 232),
};

/// A light palette with the same hierarchy and WCAG-conscious contrast.
pub const LIGHT: Palette = Palette {
    bg_canvas: Color32::from_rgb(244, 246, 249),
    surface_elevated: Color32::from_rgb(255, 255, 255),
    surface_card: Color32::from_rgb(255, 255, 255),
    surface_input: Color32::from_rgb(255, 255, 255),
    surface_code: Color32::from_rgb(241, 244, 248),
    code_inline_bg: Color32::from_rgb(231, 236, 242),

    border_subtle: Color32::from_rgb(217, 223, 231),
    border_strong: Color32::from_rgb(183, 192, 204),
    border_accent: Color32::from_rgb(47, 111, 191),

    text_strong: Color32::from_rgb(18, 22, 28),
    text_primary: Color32::from_rgb(43, 50, 60),
    text_secondary: Color32::from_rgb(89, 99, 114),
    text_selected_secondary: Color32::from_rgb(47, 74, 102),

    row_hover_bg: Color32::from_rgb(237, 242, 248),
    row_hover_border: Color32::from_rgb(199, 211, 225),
    row_selected_bg: Color32::from_rgb(217, 233, 250),
    row_selected_border: Color32::from_rgb(76, 143, 214),

    button_bg: Color32::from_rgb(232, 237, 244),
    button_hover_bg: Color32::from_rgb(220, 229, 239),
    button_active_bg: Color32::from_rgb(203, 220, 239),

    accent_bg: Color32::from_rgb(47, 111, 191),
    accent_hover_bg: Color32::from_rgb(58, 127, 212),
    accent_active_bg: Color32::from_rgb(39, 95, 165),
    accent_border: Color32::from_rgb(42, 103, 178),
    accent_text: Color32::from_rgb(255, 255, 255),

    success_bg: Color32::from_rgb(31, 122, 85),
    success_hover_bg: Color32::from_rgb(38, 137, 99),
    success_active_bg: Color32::from_rgb(23, 100, 68),
    success_border: Color32::from_rgb(28, 110, 76),
    success_text: Color32::from_rgb(255, 255, 255),

    danger_bg: Color32::from_rgb(179, 38, 30),
    danger_hover_bg: Color32::from_rgb(198, 55, 46),
    danger_active_bg: Color32::from_rgb(152, 32, 23),
    danger_border: Color32::from_rgb(158, 33, 26),
    danger_text: Color32::from_rgb(255, 255, 255),

    badge_cli_bg: Color32::from_rgb(224, 245, 238),
    badge_cli_border: Color32::from_rgb(159, 213, 196),
    badge_cli_text: Color32::from_rgb(19, 106, 84),

    badge_url_bg: Color32::from_rgb(230, 240, 252),
    badge_url_border: Color32::from_rgb(169, 201, 236),
    badge_url_text: Color32::from_rgb(27, 90, 155),

    badge_prompt_bg: Color32::from_rgb(245, 224, 248),
    badge_prompt_border: Color32::from_rgb(213, 159, 216),
    badge_prompt_text: Color32::from_rgb(106, 19, 108),

    badge_process_bg: Color32::from_rgb(224, 245, 224),
    badge_process_border: Color32::from_rgb(159, 213, 159),
    badge_process_text: Color32::from_rgb(19, 106, 19),

    chip_bg: Color32::from_rgb(238, 242, 247),
    chip_border: Color32::from_rgb(210, 218, 228),
    chip_text: Color32::from_rgb(51, 59, 70),

    highlight_fg: Color32::from_rgb(107, 68, 0),
    highlight_bg: Color32::from_rgba_unmultiplied_const(255, 205, 70, 110),

    warn_fg: Color32::from_rgb(138, 85, 0),
    error_fg: Color32::from_rgb(179, 38, 30),
    hyperlink_fg: Color32::from_rgb(29, 95, 174),

    widget_inactive_bg: Color32::from_rgb(232, 237, 244),
    widget_hovered_bg: Color32::from_rgb(220, 229, 239),
    widget_active_bg: Color32::from_rgb(202, 219, 239),
    widget_active_border: Color32::from_rgb(42, 103, 178),
    widget_open_bg: Color32::from_rgb(232, 237, 244),

    count_pill_selected_bg: Color32::from_rgb(207, 227, 247),
    count_pill_selected_border: Color32::from_rgb(110, 163, 217),
};

static ACTIVE_MODE: AtomicU8 = AtomicU8::new(0);

fn mode_index(mode: ThemeMode) -> u8 {
    match mode {
        ThemeMode::Dark => 0,
        ThemeMode::Light => 1,
    }
}

/// Stores the mode used by [`palette`] for subsequent draws.
pub fn set_mode(mode: ThemeMode) {
    ACTIVE_MODE.store(mode_index(mode), Ordering::Relaxed);
}

/// The mode currently used by [`palette`].
pub fn mode() -> ThemeMode {
    match ACTIVE_MODE.load(Ordering::Relaxed) {
        1 => ThemeMode::Light,
        _ => ThemeMode::Dark,
    }
}

/// The palette selected for drawing this frame.
pub fn palette() -> &'static Palette {
    palette_for(mode())
}

/// Returns the palette for an explicit mode.
pub fn palette_for(mode: ThemeMode) -> &'static Palette {
    match mode {
        ThemeMode::Dark => &DARK,
        ThemeMode::Light => &LIGHT,
    }
}

/// Builds the egui visuals for a palette.
pub fn visuals_for(mode: ThemeMode) -> Visuals {
    let p = palette_for(mode);
    let dark_mode = matches!(mode, ThemeMode::Dark);
    let mut visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.dark_mode = dark_mode;

    visuals.panel_fill = p.bg_canvas;
    visuals.window_fill = p.surface_elevated;
    visuals.window_stroke = Stroke::new(1.0, p.border_strong);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);

    visuals.faint_bg_color = p.row_hover_bg;
    visuals.extreme_bg_color = p.surface_input;
    visuals.text_edit_bg_color = Some(p.surface_input);
    visuals.code_bg_color = p.code_inline_bg;

    visuals.weak_text_color = Some(p.text_secondary);
    visuals.hyperlink_color = p.hyperlink_fg;
    visuals.warn_fg_color = p.warn_fg;
    visuals.error_fg_color = p.error_fg;

    visuals.selection.bg_fill = p.row_selected_bg;
    visuals.selection.stroke = Stroke::new(1.0, p.border_accent);

    visuals.text_cursor.stroke = Stroke::new(2.0, p.border_accent);

    visuals.widgets.noninteractive.weak_bg_fill = p.bg_canvas;
    visuals.widgets.noninteractive.bg_fill = p.surface_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.weak_bg_fill = p.button_bg;
    visuals.widgets.inactive.bg_fill = p.widget_inactive_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.weak_bg_fill = p.button_hover_bg;
    visuals.widgets.hovered.bg_fill = p.widget_hovered_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border_accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, p.text_strong);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.weak_bg_fill = p.button_active_bg;
    visuals.widgets.active.bg_fill = p.widget_active_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.widget_active_border);
    visuals.widgets.active.fg_stroke = Stroke::new(2.0, p.text_strong);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.weak_bg_fill = p.widget_open_bg;
    visuals.widgets.open.bg_fill = p.surface_elevated;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.border_accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text_strong);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    visuals
}

/// Frame for top and bottom chrome bars (search header, status bar, configure bars).
pub fn bar_frame(_style: &egui::Style) -> egui::Frame {
    egui::Frame::new()
        .fill(palette().surface_elevated)
        .inner_margin(Margin::symmetric(12, 6))
}

/// Frame for the main canvas panels.
pub fn canvas_frame(_style: &egui::Style) -> egui::Frame {
    egui::Frame::new()
        .fill(palette().bg_canvas)
        .inner_margin(Margin::same(10))
}

/// Frame for grouped cards (notes, editor sections, empty states, dialogs).
pub fn card_frame(_style: &egui::Style) -> egui::Frame {
    egui::Frame::new()
        .fill(palette().surface_card)
        .stroke(Stroke::new(1.0, palette().border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
}

/// Applies the selected theme, high-contrast widget colors, and system CJK font fallback.
///
/// Visuals are only reinstalled when the mode changes so drawing does not
/// request a repaint every frame.
pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    set_mode(mode);

    #[allow(deprecated)]
    let applied_id = egui::Id::new("quickhelp_theme_mode");
    let wanted = mode_index(mode);
    if ctx.data(|data| data.get_temp::<u8>(applied_id)) != Some(wanted) {
        ctx.data_mut(|data| data.insert_temp(applied_id, wanted));
        ctx.set_theme(match mode {
            ThemeMode::Dark => egui::Theme::Dark,
            ThemeMode::Light => egui::Theme::Light,
        });
        ctx.set_visuals_of(egui::Theme::Dark, visuals_for(ThemeMode::Dark));
        ctx.set_visuals_of(egui::Theme::Light, visuals_for(ThemeMode::Light));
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
