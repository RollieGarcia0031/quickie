//! Small reusable UI widgets.

use eframe::egui::{self, Color32, FontId, Stroke, TextFormat};
use egui::text::LayoutJob;

use quickhelp_core::Query;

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
    let highlight_bg = Color32::from_rgba_unmultiplied(255, 230, 120, 90);
    let highlight_fg = base_color;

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
