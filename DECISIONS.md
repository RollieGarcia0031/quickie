# Decisions

## T1: GUI toolkit and renderer (2026-11-30)

**Decision: eframe 0.37 with the `glow` (OpenGL) renderer.** The task's
"stop and ask" gate was not triggered: both backends were well under 400 ms
median and every required window behavior worked.

### Environment

- Linux Mint 22.1 (Ubuntu 24.04 base), kernel 6.8.0-151
- X11 session (`:0.0`), Xfce 4.18 / Xfwm4 4.18.0
- Intel HD Graphics 520 (Skylake GT2), Mesa 25.2.8
- Display 1366x768 at egui scale factor 1.0833 (so the requested 900x590
  logical points became 975x639 physical pixels)
- Release build (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`,
  `panic = "abort"`, `strip = true`), `eframe 0.37.0`

### First-frame timing

Ten fresh-process launches per backend with
`QUICK_HELP_EXIT_AFTER_FIRST_FRAME=1`. The hook closes the window after the
first drawn frame and prints `first_frame_ms` to stderr.

| Backend | Min | Median | Mean | Max | Binary size |
|---|---:|---:|---:|---:|---:|
| glow | 137.9 ms | **145.8 ms** | 148.1 ms | 161.1 ms | 10,594,144 B (10.10 MiB) |
| wgpu | 164.9 ms | **172.8 ms** | 174.6 ms | 190.7 ms | 14,524,512 B (13.85 MiB) |

The very first wgpu launch after building had a 530.6 ms outlier while its
shader cache was cold; later launches used the driver cache. glow's first
launch was 236.9 ms. This does not change the medians.

### Window behavior

Verified on X11/Xfwm4 for both backends:

- **Size:** requested 900x590 logical, actual 975x639 physical at 1.0833
  scale, i.e. exactly 900x590 logical.
- **Fixed size:** `WM_NORMAL_HINTS` reports minimum = maximum = 975x639.
- **Centering:** window requested at 196,64 on a 1366x768 screen, the exact
  center for a 975x639 window ((1366-975)/2, (768-639)/2).
- **Esc:** synthetic Escape key closed the window with exit status 0.
- **Always on top:** eframe's creation-time `with_always_on_top()` request is
  dropped by Xfwm4 (the window showed only `_NET_WM_STATE_FOCUSED`). Re-applying
  `egui::ViewportCommand::WindowLevel(AlwaysOnTop)` once after the window is
  mapped works: both backends then report `_NET_WM_STATE_ABOVE`. The spike
  implements this workaround, and the real app will do the same on its first
  frame. Wayland was not tested; per SPEC 11.4 it remains best-effort there.

### Why glow

glow has the faster median (145.8 ms vs 172.8 ms), about 27% smaller binary,
and lower run-to-run spread. Both satisfy the startup target and all window
requirements. `quickhelp` therefore defaults to the `glow` feature; the `wgpu`
feature is kept for the comparison build only.
