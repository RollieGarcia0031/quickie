//! Throwaway T1 toolkit spike: a 900x590 fixed, centered, always-on-top window
//! with a text box and a 200-row scroll area.
//!
//! Build one backend at a time:
//!   cargo build --release -p quickhelp --example spike --no-default-features --features glow
//!   cargo build --release -p quickhelp --example spike --no-default-features --features wgpu
//!
//! With `QUICK_HELP_EXIT_AFTER_FIRST_FRAME=1` the window closes after its first
//! painted frame and prints `first_frame_ms=<n>` to stderr (SPEC 8.4).
//! eframe reports frame CPU usage only after painting, so the timing is taken
//! on the next UI pass, with a repaint requested on the first pass.

use std::time::Instant;

use eframe::egui;

fn main() -> eframe::Result {
    let started = Instant::now();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 590.0])
            .with_resizable(false)
            .with_always_on_top()
            .with_title("Quick Help Center"),
        centered: true,
        renderer: selected_renderer(),
        ..Default::default()
    };

    eframe::run_native(
        "quickhelp-spike",
        options,
        Box::new(move |_cc| Ok(Box::new(SpikeApp::new(started)))),
    )
}

/// Pick the renderer for this build, or via `QUICK_HELP_SPIKE_RENDERER` when
/// both backends are compiled in.
fn selected_renderer() -> eframe::Renderer {
    #[cfg(all(feature = "glow", feature = "wgpu"))]
    {
        match std::env::var("QUICK_HELP_SPIKE_RENDERER").as_deref() {
            Ok("glow") => eframe::Renderer::Glow,
            Ok("wgpu") => eframe::Renderer::Wgpu,
            _ => eframe::Renderer::Wgpu,
        }
    }

    #[cfg(all(feature = "glow", not(feature = "wgpu")))]
    {
        eframe::Renderer::Glow
    }

    #[cfg(all(feature = "wgpu", not(feature = "glow")))]
    {
        eframe::Renderer::Wgpu
    }

    #[cfg(not(any(feature = "glow", feature = "wgpu")))]
    {
        compile_error!("Enable the `glow` or `wgpu` feature to build the spike.");
    }
}

struct SpikeApp {
    started: Instant,
    search: String,
    exit_after_first_frame: bool,
    first_paint_confirmed: bool,
    window_level_applied: bool,
}

impl SpikeApp {
    fn new(started: Instant) -> Self {
        let exit_after_first_frame = std::env::var("QUICK_HELP_EXIT_AFTER_FIRST_FRAME")
            .map(|value| value == "1")
            .unwrap_or(false);

        Self {
            started,
            search: String::new(),
            exit_after_first_frame,
            first_paint_confirmed: false,
            window_level_applied: false,
        }
    }
}

impl eframe::App for SpikeApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // winit's creation-time always-on-top request is dropped by some X11
        // window managers (Xfwm4 here). Re-apply it once, after the window is
        // mapped, so the post-map client message is honored.
        if !self.window_level_applied {
            self.window_level_applied = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::viewport::WindowLevel::AlwaysOnTop,
            ));
        }

        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Toolkit spike");

            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search placeholder")
                    .desired_width(f32::INFINITY),
            );

            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for index in 0..200 {
                    ui.label(format!("Row {index:03}"));
                }
            });
        });

        if self.exit_after_first_frame {
            // eframe sets `cpu_usage` after tessellating, painting and showing
            // the window, so `None` means this is still the first UI pass.
            if frame.info().cpu_usage.is_none() {
                // Force the next pass, where the completed paint is observable.
                ctx.request_repaint();
            } else if !self.first_paint_confirmed {
                self.first_paint_confirmed = true;
                eprintln!(
                    "first_frame_ms={}",
                    self.started.elapsed().as_secs_f64() * 1000.0
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
