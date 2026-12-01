//! Theme, spacing, and system-font fallback helpers.

use std::{fs, path::PathBuf, sync::Arc};

use eframe::egui;

/// Applies the OS theme, accessible widget colors, and a system CJK font fallback once.
pub fn apply(ctx: &egui::Context) {
    let mut visuals = match ctx.system_theme() {
        Some(egui::Theme::Dark) => egui::Visuals::dark(),
        _ => egui::Visuals::light(),
    };
    let dark = visuals.dark_mode;
    visuals.selection.bg_fill = if dark {
        egui::Color32::from_rgb(48, 91, 135)
    } else {
        egui::Color32::from_rgb(174, 211, 245)
    };
    visuals.selection.stroke = egui::Stroke::new(
        1.0,
        if dark {
            egui::Color32::from_rgb(132, 190, 245)
        } else {
            egui::Color32::from_rgb(31, 95, 157)
        },
    );
    visuals.widgets.hovered.bg_fill = if dark {
        egui::Color32::from_rgb(55, 61, 70)
    } else {
        egui::Color32::from_rgb(220, 232, 245)
    };
    ctx.set_visuals(visuals);
    let spacing = |style: &mut egui::Style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.interact_size = egui::vec2(40.0, 28.0);
    };
    ctx.style_mut_of(egui::Theme::Light, spacing);
    ctx.style_mut_of(egui::Theme::Dark, spacing);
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
