//! Small reusable UI widgets.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, Sense, Stroke, TextFormat,
};
use egui::text::LayoutJob;

use quickhelp_core::Query;

use crate::ui::theme;

/// Builds highlighted text for a field.
pub fn highlighted_job(
    text: &str,
    query: &Query,
    base_color: Color32,
    font_id: FontId,
    underline: bool,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let spans = quickhelp_core::search::spans(text, query);
    let highlight_bg = theme::highlight_bg();
    let highlight_fg = theme::HIGHLIGHT_FG;

    let mut last = 0;
    for (start, end) in spans {
        if start > text.len() || end > text.len() || start > end {
            continue;
        }
        if start > last {
            push_range(
                &mut job,
                &text[last..start],
                base_color,
                font_id.clone(),
                false,
                None,
            );
        }
        push_range(
            &mut job,
            &text[start..end],
            highlight_fg,
            font_id.clone(),
            underline,
            Some(highlight_bg),
        );
        last = end;
    }
    if last < text.len() {
        push_range(&mut job, &text[last..], base_color, font_id, false, None);
    }
    if job.text.is_empty() {
        push_range(&mut job, text, base_color, FontId::default(), false, None);
    }
    job
}

fn push_range(
    job: &mut LayoutJob,
    text: &str,
    color: Color32,
    font_id: FontId,
    underline: bool,
    background: Option<Color32>,
) {
    if text.is_empty() {
        return;
    }
    let mut format = TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    if underline {
        format.underline = Stroke::new(1.0, color);
    }
    if let Some(bg) = background {
        format.background = bg;
    }
    job.append(text, 0.0, format);
}

/// Renders a high-contrast pill badge for `CLI` or `URL` entry types.
pub fn kind_badge(ui: &mut egui::Ui, is_url: bool, label: &str) {
    let (bg, border, fg) = if is_url {
        (
            theme::BADGE_URL_BG,
            theme::BADGE_URL_BORDER,
            theme::BADGE_URL_TEXT,
        )
    } else {
        (
            theme::BADGE_CLI_BG,
            theme::BADGE_CLI_BORDER,
            theme::BADGE_CLI_TEXT,
        )
    };
    pill(ui, label, bg, border, fg);
}

/// Renders a subtle elevated chip for categories, tags, or keyboard shortcuts.
pub fn chip(ui: &mut egui::Ui, text: &str) {
    pill(
        ui,
        text,
        theme::CHIP_BG,
        theme::CHIP_BORDER,
        theme::CHIP_TEXT,
    );
}

/// Renders a compact count pill for category headers and overview rows.
pub fn count_pill(ui: &mut egui::Ui, text: &str, selected: bool) {
    let (bg, border, fg) = if selected {
        (
            Color32::from_rgb(38, 80, 128),
            Color32::from_rgb(98, 162, 232),
            theme::TEXT_STRONG,
        )
    } else {
        (theme::CHIP_BG, theme::BORDER_SUBTLE, theme::TEXT_SECONDARY)
    };
    pill(ui, text, bg, border, fg);
}

fn pill(ui: &mut egui::Ui, text: &str, bg: Color32, border: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(fg));
        });
}

/// Renders a full-width clickable row with distinct selected and hover surfaces.
pub fn interactive_row(
    ui: &mut egui::Ui,
    id: egui::Id,
    margin: Margin,
    selected: bool,
    scroll_into_view: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let mut prepared = egui::Frame::new()
        .inner_margin(margin)
        .corner_radius(CornerRadius::same(6))
        .begin(ui);
    {
        let ui = &mut prepared.content_ui;
        ui.set_width(ui.available_width());
        add_contents(ui);
    }
    let frame_resp = prepared.allocate_space(ui);
    let resp = ui.interact(frame_resp.rect, id, Sense::click());
    if selected {
        prepared.frame.fill = theme::ROW_SELECTED_BG;
        prepared.frame.stroke = Stroke::new(1.0, theme::ROW_SELECTED_BORDER);
    } else if resp.hovered() {
        prepared.frame.fill = theme::ROW_HOVER_BG;
        prepared.frame.stroke = Stroke::new(1.0, theme::ROW_HOVER_BORDER);
    }
    prepared.paint(ui);
    if scroll_into_view {
        resp.scroll_to_me(None);
    }
    resp
}

#[derive(Clone, Copy)]
struct ButtonPalette {
    bg: Color32,
    hover_bg: Color32,
    active_bg: Color32,
    border: Color32,
    fg: Color32,
}

fn styled_button(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    palette: ButtonPalette,
) -> egui::Response {
    if !enabled {
        return ui.add_enabled(false, egui::Button::new(label));
    }
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = palette.bg;
        widgets.inactive.bg_fill = palette.bg;
        widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
        widgets.inactive.fg_stroke = Stroke::new(1.0, palette.fg);

        widgets.hovered.weak_bg_fill = palette.hover_bg;
        widgets.hovered.bg_fill = palette.hover_bg;
        widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border);
        widgets.hovered.fg_stroke = Stroke::new(1.5, palette.fg);

        widgets.active.weak_bg_fill = palette.active_bg;
        widgets.active.bg_fill = palette.active_bg;
        widgets.active.bg_stroke = Stroke::new(1.0, palette.fg);
        widgets.active.fg_stroke = Stroke::new(2.0, palette.fg);

        ui.button(RichText::new(label).strong())
    })
    .inner
}

/// Primary accent button (e.g., Copy Command, Save Changes, Retry).
pub fn accent_button(ui: &mut egui::Ui, enabled: bool, label: &str) -> egui::Response {
    styled_button(
        ui,
        enabled,
        label,
        ButtonPalette {
            bg: theme::ACCENT_BG,
            hover_bg: theme::ACCENT_HOVER_BG,
            active_bg: theme::ACCENT_ACTIVE_BG,
            border: theme::ACCENT_BORDER,
            fg: theme::ACCENT_TEXT,
        },
    )
}

/// Positive confirmation button (e.g., Copied!).
pub fn success_button(ui: &mut egui::Ui, enabled: bool, label: &str) -> egui::Response {
    styled_button(
        ui,
        enabled,
        label,
        ButtonPalette {
            bg: theme::SUCCESS_BG,
            hover_bg: theme::SUCCESS_HOVER_BG,
            active_bg: theme::SUCCESS_ACTIVE_BG,
            border: theme::SUCCESS_BORDER,
            fg: theme::SUCCESS_TEXT,
        },
    )
}

/// Destructive action button (e.g., Delete, Discard).
pub fn danger_button(ui: &mut egui::Ui, enabled: bool, label: &str) -> egui::Response {
    styled_button(
        ui,
        enabled,
        label,
        ButtonPalette {
            bg: theme::DANGER_BG,
            hover_bg: theme::DANGER_HOVER_BG,
            active_bg: theme::DANGER_ACTIVE_BG,
            border: theme::DANGER_BORDER,
            fg: theme::DANGER_TEXT,
        },
    )
}

/// Returns a single-line snippet for list display.
pub fn snippet(command: &str) -> String {
    let trimmed = command.trim();
    let one_line = trimmed.replace('\n', "  ;  ").replace('\r', "");
    truncate(one_line, 90)
}

/// Returns the first non-empty line of a command, truncated for list display.
pub fn first_line(command: &str) -> String {
    let line = command
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    truncate(line.to_string(), 90)
}

fn truncate(text: String, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text;
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push('…');
    out
}
