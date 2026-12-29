//! The window: winit event loop, softbuffer presentation, input mapping.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use crate::runtime::{Options, Runtime, ev_key, ev_lifecycle, ev_pointer};
use crate::{STAGE_H, STAGE_W, TICK_HZ};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / TICK_HZ);
const AUTOSAVE: Duration = Duration::from_secs(30);
const STATS_EVERY: Duration = Duration::from_secs(5);
/// Logical units of display height left for the title bar and a menu bar, dock or shelf.
const BARS: f64 = 90.0;

/// Where the stage sits in a window of `w` x `h` pixels: (x, y, width, height), aspect kept.
pub fn letterbox(w: u32, h: u32) -> (u32, u32, u32, u32) {
    if w == 0 || h == 0 {
        return (0, 0, 0, 0);
    }
    let s = (w as f64 / STAGE_W as f64).min(h as f64 / STAGE_H as f64);
    let dw = ((STAGE_W as f64 * s).round() as u32).clamp(1, w);
    let dh = ((STAGE_H as f64 * s).round() as u32).clamp(1, h);
    ((w - dw) / 2, (h - dh) / 2, dw, dh)
}

/// The part of the stage's 1280x800 logical units the first window gets, at most 1, on a
/// display of `w` x `h` pixels, with `BARS` kept free.
pub fn first_fit(w: u32, h: u32, scale_factor: f64) -> f64 {
    if w == 0 || h == 0 || scale_factor <= 0.0 {
        return 1.0; // the display is not known
    }
    let (w, h) = (w as f64 / scale_factor, h as f64 / scale_factor);
    (w / STAGE_W as f64).min((h - BARS) / STAGE_H as f64).clamp(0.25, 1.0)
}

/// A window pixel position as stage units (origin bottom left, y up), clamped to the stage.
pub fn to_stage(px: f64, py: f64, win: (u32, u32)) -> (f64, f64) {
    let (ox, oy, dw, dh) = letterbox(win.0, win.1);
    if dw == 0 || dh == 0 {
        return (0.0, 0.0);
    }
    let x = (px - ox as f64) / dw as f64 * STAGE_W as f64;
    let y = STAGE_H as f64 - (py - oy as f64) / dh as f64 * STAGE_H as f64;
    (x.clamp(0.0, STAGE_W as f64), y.clamp(0.0, STAGE_H as f64))
}

/// Copy an opaque RGBA frame of `fw` x `fh` into a `0RGB` buffer of `w` x `h`,
/// letterboxed; resampled (bilinear) when the sizes differ.
pub fn blit(frame: &[u8], fw: u32, fh: u32, out: &mut [u32], w: u32, h: u32) {
    let (ox, oy, dw, dh) = letterbox(w, h);
    let (w, h, fw, fh) = (w as usize, h as usize, fw as usize, fh as usize);
    let (ox, oy, dw, dh) = (ox as usize, oy as usize, dw as usize, dh as usize);
    if out.len() < w * h || frame.len() < fw * fh * 4 || dw == 0 {
        return;
    }
    let exact = dw == fw && dh == fh;
    if !(exact && ox == 0 && oy == 0 && dw == w && dh == h) {
        // bars
        for (y, row) in out.chunks_exact_mut(w).enumerate().take(h) {
            if y < oy || y >= oy + dh {
                row.fill(0);
            } else {
                row[..ox].fill(0);
                row[ox + dw..].fill(0);
            }
        }
    }
    if exact {
        for y in 0..dh {
            let src = &frame[y * fw * 4..(y + 1) * fw * 4];
            let dst = &mut out[(y + oy) * w + ox..(y + oy) * w + ox + dw];
            for (d, s) in dst.iter_mut().zip(src.chunks_exact(4)) {
                *d = (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32;
            }
        }
        return;
    }
    // Bilinear with 8-bit weights; column positions are the same for every row.
    let cols: Vec<(usize, usize, u32)> = (0..dw)
        .map(|x| {
            let sx = ((x as f64 + 0.5) * fw as f64 / dw as f64 - 0.5).clamp(0.0, (fw - 1) as f64);
            let x0 = sx.floor() as usize;
            (x0 * 4, (x0 + 1).min(fw - 1) * 4, ((sx - x0 as f64) * 256.0) as u32)
        })
        .collect();
    for y in 0..dh {
        let sy = ((y as f64 + 0.5) * fh as f64 / dh as f64 - 0.5).clamp(0.0, (fh - 1) as f64);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(fh - 1);
        let wy = ((sy - y0 as f64) * 256.0) as u32;
        let r0 = &frame[y0 * fw * 4..(y0 + 1) * fw * 4];
        let r1 = &frame[y1 * fw * 4..(y1 + 1) * fw * 4];
        let dst = &mut out[(y + oy) * w + ox..(y + oy) * w + ox + dw];
        for (d, &(a, b, wx)) in dst.iter_mut().zip(&cols) {
            let mut px = 0u32;
            for c in 0..3 {
                let top = r0[a + c] as u32 * (256 - wx) + r0[b + c] as u32 * wx;
                let bot = r1[a + c] as u32 * (256 - wx) + r1[b + c] as u32 * wx;
                px = px << 8 | ((top * (256 - wy) + bot * wy) >> 16);
            }
            *d = px;
        }
    }
}

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    opts: Options,
    stats: bool,
    quit_after: Option<u64>,
    gfx: Option<Gfx>,
    rt: Option<Runtime>,
    failed: Option<anyhow::Error>,
    cursor: (f64, f64),
    moved: bool,
    mods: ModifiersState,
    last_tick: u64,
    next_frame: Instant,
    last_save: Instant,
    last_stats: Instant,
    presented: u64,
    needs_present: bool,
    finished: bool,
}

impl App {
    fn win_size(&self) -> (u32, u32) {
        self.gfx.as_ref().map(|g| g.window.inner_size()).map(|s| (s.width, s.height)).unwrap_or((0, 0))
    }

    fn mods(&self) -> Vec<&'static str> {
        let mut m = vec![];
        if self.mods.shift_key() {
            m.push("shift");
        }
        if self.mods.control_key() {
            m.push("ctrl");
        }
        if self.mods.alt_key() {
            m.push("alt");
        }
        if self.mods.super_key() {
            m.push("cmd");
        }
        m
    }

    fn present(&mut self) {
        let (Some(gfx), Some(rt)) = (self.gfx.as_mut(), self.rt.as_ref()) else { return };
        let size = gfx.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if gfx.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = gfx.surface.buffer_mut() else { return };
        let (fw, fh) = rt.size();
        blit(rt.frame(), fw, fh, &mut buffer, size.width, size.height);
        gfx.window.pre_present_notify();
        if buffer.present().is_ok() {
            self.presented += 1;
            self.needs_present = false;
        }
    }

    /// One 30 Hz frame: service results, coalesced pointer move, tick, paint, present.
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let win = self.win_size();
        let Some(rt) = self.rt.as_mut() else { return };
        rt.pump_services();
        if std::mem::take(&mut self.moved) {
            let (x, y) = to_stage(self.cursor.0, self.cursor.1, win);
            rt.dispatch(&ev_pointer("Move", x, y));
        }
        let tick = rt.now() * TICK_HZ / 1000;
        if tick > self.last_tick {
            rt.tick(tick - self.last_tick);
            self.last_tick = tick;
        }
        if rt.paint() {
            rt.composite();
            self.needs_present = true;
        }
        if self.needs_present {
            self.present();
        }
        let Some(rt) = self.rt.as_mut() else { return };
        if self.last_save.elapsed() >= AUTOSAVE {
            self.last_save = Instant::now();
            if let Err(e) = rt.save_snapshot() {
                rt.host_log(&format!("autosave failed: {e:#}"));
            }
        }
        if self.stats && self.last_stats.elapsed() >= STATS_EVERY {
            let secs = self.last_stats.elapsed().as_secs_f64();
            self.last_stats = Instant::now();
            let line = format!("stats: {} | presented {:.1}/s", rt.stats.report(), self.presented as f64 / secs);
            rt.host_log(&line);
            rt.stats = Default::default();
            self.presented = 0;
        }
        if let Some(p) = rt.poisoned() {
            rt.host_log(&format!("the interpreter panicked ({p}); the host cannot continue"));
            self.failed = Some(anyhow!("interpreter panic: {p}"));
            self.finish(event_loop, false);
            return;
        }
        let timed_out = self.quit_after.is_some_and(|ms| rt.now() >= ms);
        if rt.quit_requested() || timed_out {
            self.finish(event_loop, false);
        }
    }

    /// Save, unload and leave. `by_user`: the window was closed, so the app is told first.
    fn finish(&mut self, event_loop: &ActiveEventLoop, by_user: bool) {
        if std::mem::replace(&mut self.finished, true) {
            return;
        }
        if let Some(rt) = self.rt.as_mut() {
            if rt.poisoned().is_none() {
                if by_user {
                    rt.dispatch(&ev_lifecycle("quit-requested"));
                }
                match rt.save_snapshot() {
                    Ok(_) => {}
                    Err(e) => rt.host_log(&format!("snapshot not saved: {e:#}")),
                }
            }
            rt.shutdown();
        }
        event_loop.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            if let Some(rt) = self.rt.as_mut() {
                rt.dispatch(&ev_lifecycle("resume"));
            }
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("GamingDen")
            .with_inner_size(LogicalSize::new(STAGE_W as f64, STAGE_H as f64))
            .with_min_inner_size(LogicalSize::new(STAGE_W as f64 / 4.0, STAGE_H as f64 / 4.0));
        let made = event_loop
            .create_window(attrs)
            .map_err(|e| anyhow!("cannot create the window: {e}"))
            .and_then(|window| {
                let window = Rc::new(window);
                let context = softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
                let surface =
                    softbuffer::Surface::new(&context, window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
                Ok(Gfx { window, surface })
            });
        let gfx = match made {
            Ok(g) => g,
            Err(e) => {
                self.failed = Some(e);
                event_loop.exit();
                return;
            }
        };
        // The scale factor is only certain once the window exists, so it is fitted here.
        let monitor = gfx.window.current_monitor().or_else(|| gfx.window.primary_monitor());
        let monitor = monitor.or_else(|| gfx.window.available_monitors().next());
        let display = monitor.map(|m| m.size()).unwrap_or_default();
        let fit = first_fit(display.width, display.height, gfx.window.scale_factor());
        if fit < 1.0 {
            let size = LogicalSize::new(STAGE_W as f64 * fit, STAGE_H as f64 * fit);
            let _ = gfx.window.request_inner_size(size);
        }
        // Render at the window's scale (2 on Retina) unless --scale fixed one.
        if self.opts.scale <= 0.0 {
            self.opts.scale = ((gfx.window.scale_factor() * fit) as f32).clamp(1.0, 4.0);
        }
        match Runtime::load(&self.opts) {
            Ok(rt) => {
                let (w, h) = rt.size();
                let win = gfx.window.inner_size();
                rt.host_log(&format!(
                    "running {} at {w}x{h} px (scale {}; window {}x{} px, display {}x{} px, scale factor {}), inference: {}",
                    self.opts.root.display(),
                    rt.scale(),
                    win.width,
                    win.height,
                    display.width,
                    display.height,
                    gfx.window.scale_factor(),
                    rt.chat_provider()
                ));
                self.rt = Some(rt);
            }
            Err(e) => {
                self.failed = Some(e);
                event_loop.exit();
                return;
            }
        }
        self.gfx = Some(gfx);
        self.next_frame = Instant::now();
        self.last_save = Instant::now();
        self.last_stats = Instant::now();
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(rt) = self.rt.as_mut() {
            rt.dispatch(&ev_lifecycle("suspend"));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if self.finished {
            return;
        }
        let win = self.win_size();
        match event {
            WindowEvent::CloseRequested => self.finish(event_loop, true),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.needs_present = true;
                if let Some(g) = &self.gfx {
                    g.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.present(),
            WindowEvent::Occluded(hidden) => {
                if let Some(rt) = self.rt.as_mut() {
                    rt.dispatch(&ev_lifecycle(if hidden { "suspend" } else { "resume" }));
                }
                self.needs_present = !hidden;
            }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::CursorMoved { position: PhysicalPosition { x, y }, .. } => {
                self.cursor = (x, y);
                self.moved = true;
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = to_stage(self.cursor.0, self.cursor.1, win);
                let moved = std::mem::take(&mut self.moved);
                if let Some(rt) = self.rt.as_mut() {
                    // Keep the order the user produced: the pending move comes first.
                    if moved {
                        rt.dispatch(&ev_pointer("Move", x, y));
                    }
                    let kind = if state == ElementState::Pressed { "Down" } else { "Up" };
                    rt.dispatch(&ev_pointer(kind, x, y));
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let mods = self.mods();
                let typed = event.text.as_ref().map(|t| t.to_string());
                let (key, text): (&str, Option<String>) = match &event.logical_key {
                    Key::Named(NamedKey::Enter) => ("Return", None),
                    Key::Named(NamedKey::Escape) => ("Escape", None),
                    Key::Named(NamedKey::Backspace) => ("Backspace", None),
                    Key::Named(NamedKey::Tab) => ("Tab", None),
                    Key::Named(NamedKey::ArrowLeft) => ("Left", None),
                    Key::Named(NamedKey::ArrowRight) => ("Right", None),
                    Key::Named(NamedKey::ArrowUp) => ("Up", None),
                    Key::Named(NamedKey::ArrowDown) => ("Down", None),
                    Key::Named(NamedKey::Space) => ("Space", Some(" ".into())),
                    Key::Character(c) => ("Char", Some(typed.unwrap_or_else(|| c.to_string()))),
                    _ => match typed.filter(|t| !t.chars().any(char::is_control)) {
                        Some(t) => ("Char", Some(t)),
                        None => return,
                    },
                };
                if let Some(rt) = self.rt.as_mut() {
                    rt.dispatch(&ev_key(key, text.as_deref(), &mods));
                }
            }
            _ => {}
        }
        if self.rt.as_ref().is_some_and(|rt| rt.quit_requested()) {
            self.finish(event_loop, false);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.finished || self.rt.is_none() {
            return;
        }
        let now = Instant::now();
        if now >= self.next_frame {
            self.frame(event_loop);
            self.next_frame += FRAME;
            if self.next_frame < now {
                // Fell behind (a long dispatch, a hidden window): do not replay missed frames.
                self.next_frame = now + FRAME;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        // Cmd-Q and friends end the loop without CloseRequested.
        self.finish(event_loop, true);
    }
}

/// `gdhost run`.
pub fn run(opts: Options, stats: bool, quit_after: Option<u64>) -> Result<i32> {
    let event_loop = EventLoop::new().map_err(|e| anyhow!("cannot start the event loop: {e}"))?;
    let now = Instant::now();
    let mut app = App {
        opts,
        stats,
        quit_after,
        gfx: None,
        rt: None,
        failed: None,
        cursor: (0.0, 0.0),
        moved: false,
        mods: ModifiersState::empty(),
        last_tick: 0,
        next_frame: now,
        last_save: now,
        last_stats: now,
        presented: 0,
        needs_present: true,
        finished: false,
    };
    event_loop.run_app(&mut app).map_err(|e| anyhow!("event loop: {e}"))?;
    if let Some(e) = app.failed.take() {
        return Err(e);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_keeps_the_aspect() {
        assert_eq!(letterbox(1280, 800), (0, 0, 1280, 800));
        assert_eq!(letterbox(2560, 1600), (0, 0, 2560, 1600));
        assert_eq!(letterbox(1600, 800), (160, 0, 1280, 800)); // bars left and right
        assert_eq!(letterbox(1280, 1000), (0, 100, 1280, 800)); // bars top and bottom
        assert_eq!(letterbox(0, 10), (0, 0, 0, 0));
    }

    #[test]
    fn the_first_window_fits_the_display() {
        assert_eq!(first_fit(1920, 1080, 1.0), 1.0);
        assert_eq!(first_fit(2880, 1800, 2.0), 1.0); // a 1440x900 laptop keeps the full stage
        // A Chromebook under Wayland and under X11: smaller than the stage.
        for (w, h, scale) in [(2461, 1538, 2.0833), (1968, 1230, 1.59375)] {
            let fit = first_fit(w, h, scale);
            assert!(fit < 1.0);
            assert!(STAGE_W as f64 * fit * scale <= w as f64);
            assert!((STAGE_H as f64 * fit + BARS) * scale <= h as f64 + 1e-6);
        }
        assert_eq!(first_fit(0, 0, 1.0), 1.0); // not known
        assert_eq!(first_fit(100, 50, 1.0), 0.25); // never below the smallest window
    }

    #[test]
    fn pointer_positions_are_stage_units_y_up() {
        assert_eq!(to_stage(0.0, 0.0, (1280, 800)), (0.0, 800.0));
        assert_eq!(to_stage(1280.0, 800.0, (1280, 800)), (1280.0, 0.0));
        assert_eq!(to_stage(1280.0, 800.0, (2560, 1600)), (640.0, 400.0));
        // inside a letterboxed window
        assert_eq!(to_stage(160.0, 0.0, (1600, 800)), (0.0, 800.0));
        assert_eq!(to_stage(800.0, 400.0, (1600, 800)), (640.0, 400.0));
        // in the bars: clamped to the stage edge
        assert_eq!(to_stage(10.0, 900.0, (1600, 800)), (0.0, 0.0));
    }

    #[test]
    fn blit_copies_and_resamples() {
        let (fw, fh) = (STAGE_W, STAGE_H);
        // Exact size: a straight copy to 0RGB.
        let mut frame = vec![0u8; (fw * fh * 4) as usize];
        frame[..8].copy_from_slice(&[255, 0, 0, 255, 0, 255, 0, 255]);
        let last = frame.len() - 4;
        frame[last..].copy_from_slice(&[1, 2, 3, 255]);
        let mut out = vec![0xdead_beef_u32; (fw * fh) as usize];
        blit(&frame, fw, fh, &mut out, fw, fh);
        assert_eq!((out[0], out[1], out[2], out[out.len() - 1]), (0xff0000, 0x00ff00, 0, 0x010203));
        // A wider window: bars are black, the picture keeps its corners.
        let mut big = vec![0u8; (fw * fh * 4) as usize];
        for p in big.chunks_exact_mut(4) {
            p.copy_from_slice(&[10, 200, 30, 255]);
        }
        let (w, h) = (800u32, 400u32);
        let mut out = vec![0xffff_ffff_u32; (w * h) as usize];
        blit(&big, fw, fh, &mut out, w, h);
        assert_eq!(out[0], 0);
        assert_eq!(out[(h / 2 * w + w / 2) as usize], 0x0ac81e);
        assert_eq!(out[(w - 1) as usize], 0);
    }
}
