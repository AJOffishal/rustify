//! Runs an app without a window: scripted input, fixed time steps, pixels
//! back. Use it for tests and to render screenshots.

use crate::app::{App, FrameInfo, FrameTimes, Peaks, run_ui};
use crate::context::Context;
use crate::geometry::vec2;
use crate::gpu::{Gpu, Renderer};
use crate::input::Event;

/// An app host without a window, for tests and screenshots.
///
/// It still needs a GPU. Time only moves when you call [`Headless::step`].
pub struct Headless {
    /// The window state, for reading what widgets did.
    pub ctx: Context,
    gpu: Gpu,
    renderer: Renderer,
    target: wgpu::Texture,
    see_through: bool,
    view: wgpu::TextureView,
    size: (u32, u32),
    ppp: f32,
    time: f64,
    /// Timings of the last frame.
    pub info: FrameInfo,
    peaks: Peaks,
}

impl Headless {
    /// Creates a host that renders `width` by `height` pixels at
    /// `pixels_per_point`.
    ///
    /// # Errors
    ///
    /// Returns an error when no graphics adapter is available.
    pub fn new(width: u32, height: u32, pixels_per_point: f32) -> Result<Self, String> {
        Self::with(width, height, pixels_per_point, false)
    }

    /// The same for an app that is [`see_through`](App::see_through). The
    /// renderer keeps other formats then, and [`Self::pixels`] are clear where
    /// the desktop would show, with their color multiplied by the opacity.
    ///
    /// # Errors
    ///
    /// Returns an error when no graphics adapter is available.
    pub fn new_see_through(width: u32, height: u32, pixels_per_point: f32) -> Result<Self, String> {
        Self::with(width, height, pixels_per_point, true)
    }

    fn with(width: u32, height: u32, ppp: f32, see_through: bool) -> Result<Self, String> {
        // The processor draws, which shows how much work a frame is on every computer alike.
        let software = std::env::var_os("RUST_GLASS_SOFTWARE").is_some_and(|v| v != "0");
        let gpu = if software { Gpu::new_software(Gpu::instance(), None, true) } else { Gpu::new(Gpu::instance(), None, true) }?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let renderer = Renderer::new(&gpu, format, see_through);
        let mut ctx = Context::new();
        ctx.quality = crate::Quality::Full;
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headless"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Ok(Self {
            ctx,
            gpu,
            renderer,
            view: target.create_view(&Default::default()),
            target,
            see_through,
            size: (width, height),
            ppp,
            time: 0.0,
            info: FrameInfo::default(),
            peaks: Peaks::default(),
        })
    }

    /// Returns the name and backend of the GPU in use.
    pub fn describe(&self) -> String {
        self.gpu.describe()
    }

    /// Advances time by `dt` seconds, runs one frame of `app` with `events` and
    /// renders it.
    pub fn step(&mut self, app: &mut dyn App, dt: f64, events: &[Event]) {
        self.time += dt;
        let ppp = self.ppp * app.zoom();
        let size = vec2(self.size.0 as f32, self.size.1 as f32) / ppp;
        let t0 = std::time::Instant::now();
        run_ui(&mut self.ctx, app, &self.info, size, ppp, self.time, events);
        self.info.ui_ms = t0.elapsed().as_secs_f32() * 1000.0;
        for u in self.ctx.uploads.drain(..) {
            self.renderer.upload_image(u);
        }
        self.renderer.upload_atlas(&mut self.ctx.text);
        for id in self.ctx.removed_images.drain(..) {
            self.renderer.remove_image(id);
        }
        let view = &self.view;
        let t1 = std::time::Instant::now();
        self.renderer.render(&self.ctx.paint.data, view, self.size.0, self.size.1);
        self.info.encode_ms = t1.elapsed().as_secs_f32() * 1000.0;
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let stats = self.renderer.poll_stats();
        self.ctx.apply_stats(stats);
        self.info.gpu = self.renderer.frame_stats;
        let last = FrameTimes {
            ui_ms: self.info.ui_ms,
            encode_ms: self.info.encode_ms,
            gpu_ms: self.info.gpu.gpu_ms_last,
            interval_ms: (dt * 1000.0) as f32,
        };
        self.info.last = last;
        self.info.peak = self.peaks.add(self.time, last);
    }

    /// What happens to a window that is closed for a while and then opened again: everything on the
    /// graphics card goes, and the app loads its images again.
    pub fn sleep(&mut self, app: &mut dyn App) {
        self.ctx.forget_drawing();
        app.sleep(&mut self.ctx);
        self.renderer = Renderer::new(&self.gpu, self.target.format(), self.see_through);
        app.awake(&mut self.ctx);
    }

    /// Runs frames of 1/60 second until nothing animates any more, for at most
    /// `max` seconds. Frames asked for later with
    /// [`Context::request_repaint_after`](crate::Context::request_repaint_after)
    /// count too, as long as they fall before the end.
    pub fn settle(&mut self, app: &mut dyn App, max: f64) {
        let end = self.time + max;
        let mut quiet = 0;
        while self.time < end && quiet < 6 {
            self.step(app, 1.0 / 60.0, &[]);
            let waiting = self.ctx.repaint_deadline().is_some_and(|at| at <= end);
            quiet = if self.ctx.wants_repaint() || waiting { 0 } else { quiet + 1 };
        }
    }

    /// Draws every frame in full when `on`, instead of only the part that
    /// changed. Use it to time how long a whole frame takes.
    pub fn set_full_redraw(&mut self, on: bool) {
        self.renderer.set_full_redraw(on);
    }

    /// Draws the inside of large blurred glass at half resolution when `on`,
    /// the default. Turn it off to compare with a frame drawn at full
    /// resolution everywhere.
    pub fn set_half_resolution(&mut self, on: bool) {
        self.renderer.set_half_resolution(on);
    }

    /// Returns `true` if the last frame was drawn only in part, because the
    /// rest did not change.
    pub fn last_frame_partial(&self) -> bool {
        let (w, h) = (self.size.0.next_multiple_of(32) as u64, self.size.1.next_multiple_of(32) as u64);
        self.info.gpu.redrawn_px < w * h
    }

    /// Returns the pixels of the last frame, row by row, in RGBA order with 8
    /// bits per channel.
    pub fn pixels(&self) -> Vec<u8> {
        let (w, h) = self.size;
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pixels"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        if let Ok(view) = buf.slice(..).get_mapped_range() {
            for y in 0..h {
                let a = (y * row) as usize;
                out.extend_from_slice(&view[a..a + (w * 4) as usize]);
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    /// Glass over stripes, clear or blurred.
    struct Pane(f32);
    impl App for Pane {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            for i in 0..20 {
                ctx.background().fill(Rect::from_min_size(vec2(i as f32 * 20., 0.), vec2(9., 200.)), 0., Color::WHITE);
            }
            let mut g = Glass::new(Rect::from_min_size(vec2(60., 40.), vec2(260., 120.)), 20., Material { blur: self.0, ..ctx.theme.regular });
            ctx.prepare_glass(Id::new("pane"), &mut g, false);
            ctx.background().glass(&g)
        }
    }
    fn drawn(host: &mut Headless, blur: f32) -> Vec<u8> {
        for _ in 0..120 {
            host.step(&mut Pane(blur), 0.016, &[]);
        }
        host.pixels()
    }

    #[test]
    #[ignore = "requires a graphics adapter"]
    fn glass_that_turns_clear_reads_the_sharp_backdrop() {
        for see_through in [false, true] {
            let new = || Headless::with(400, 200, 1., see_through).unwrap();
            let (clear, blurred) = (drawn(&mut new(), 0.5), drawn(&mut new(), 24.));
            assert_ne!(clear, blurred);
            let mut host = new();
            for (blur, wanted) in [(24., &blurred), (0.5, &clear), (24., &blurred), (0.5, &clear)] {
                let off = drawn(&mut host, blur).iter().zip(wanted).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(off <= Some(1), "blur {blur}, see through {see_through}: {off:?} off");
            }
        }
    }

    /// Glass over an opaque page shows the page, not the clear color kept for a see-through window.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn glass_over_an_opaque_page_ignores_the_clear_color() {
        struct Page;
        impl App for Page {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                let screen = ctx.screen;
                ctx.background().fill(screen, 0., Color::hex(0x101010));
                let mut g = Glass::new(
                    Rect::from_min_size(vec2(20., 20.), vec2(120., 80.)),
                    16.,
                    Material { blur: 8., ..ctx.theme.regular },
                );
                ctx.prepare_glass(Id::new("pane"), &mut g, false);
                ctx.background().glass(&g)
            }
        }
        let mut host = Headless::new(160, 120, 1.).unwrap();
        host.ctx.theme.dark = true;
        host.ctx.clear_color = Color::hex(0xff00ff).alpha(1.);
        for _ in 0..30 {
            host.step(&mut Page, 0.016, &[]);
        }
        let px = host.pixels();
        let i = ((60 * 160 + 80) * 4) as usize;
        let (r, g, b) = (px[i], px[i + 1], px[i + 2]);
        assert!(r < 100 && b < 100, "glass took the clear color: {r} {g} {b}");
        assert!(g + 12 >= r && g + 12 >= b, "glass should be neutral: {r} {g} {b}");
    }

    /// The soft image pipeline is made on first use and draws a blurred, tinted picture.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn a_soft_image_draws_with_its_lazily_made_pipeline() {
        struct Page(Option<ImageId>);
        impl App for Page {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                if self.0.is_none() {
                    let mut pixels = Vec::new();
                    for y in 0..8 {
                        for x in 0..8 {
                            let c = if (x + y) % 2 == 0 { [255, 80, 40, 255] } else { [40, 120, 255, 255] };
                            pixels.extend_from_slice(&c);
                        }
                    }
                    self.0 = Some(ctx.add_image(8, 8, pixels));
                }
                let screen = ctx.screen;
                let mut p = ctx.background();
                p.fill(screen, 0., Color::BLACK);
                p.soft_image(
                    Rect::from_min_size(vec2(20., 20.), vec2(80., 60.)),
                    self.0.unwrap(),
                    Rect { min: vec2(0., 0.), max: vec2(1., 1.) },
                    Color::WHITE,
                    4.,
                    8.,
                    0.2,
                    0.2,
                    0.,
                    0.,
                    0.,
                );
            }
        }
        let mut host = Headless::new(120, 100, 1.).unwrap();
        host.ctx.theme.dark = true;
        host.step(&mut Page(None), 0.016, &[]);
        let px = host.pixels();
        let lit = px.chunks_exact(4).filter(|p| p[0] > 20 || p[1] > 20 || p[2] > 20).count();
        assert!(lit > 500, "the soft image was not drawn: {lit} lit pixels");
    }

    /// A page that scrolls below glass, over layers as large as the window that seldom change.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn what_lies_still_below_a_page_looks_the_same_when_it_is_kept() {
        struct Layers(crate::ImageId, u32);
        impl App for Layers {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                self.1 += 1;
                let (all, n) = (ctx.screen, self.1);
                let top = if n < 60 { Color::hex(0x4a1fa8) } else { Color::hex(0x1f6ea8) };
                let mut p = ctx.background();
                p.image(all, 0., self.0, Rect::from_min_size(Vec2::ZERO, vec2(1., 1.)), Color::WHITE);
                p.gradient(all, 0., top.fade(0.4), Color::black(0.6), vec2(0.3, 1.));
                p.gradient(all, 0., Color::black(0.3), Color::black(0.), vec2(0., 1.));
                for i in 0..12 {
                    let y = i as f32 * 40. - (n.min(100) % 90) as f32 * 1.7;
                    p.shadow(Rect::from_min_size(vec2(20., y), vec2(300., 30.)), 8., 6., Color::black(0.4));
                    p.fill(Rect::from_min_size(vec2(20., y), vec2(300., 30.)), 8., Color::white(0.1 + 0.05 * i as f32));
                }
                // When the page has come to rest, only this grows, out of reach of the glass.
                p.fill(Rect::from_min_size(vec2(580., 20.), vec2(40., 104. + n.max(100) as f32 - 100.)), 8., Color::WHITE);
                let mut g = Glass::new(Rect::from_min_size(vec2(60., 40.), vec2(200., 110.)), 20., ctx.theme.regular);
                ctx.prepare_glass(Id::new("pane"), &mut g, false);
                ctx.background().glass(&g)
            }
        }
        for see_through in [false, true] {
            let run = |full: bool| {
                let mut host = Headless::with(640, 200, 1., see_through).unwrap();
                host.set_full_redraw(full);
                let pixels = (0..16u32).flat_map(|i| [(i * 16) as u8, (255 - i * 9) as u8, 120, 255]).collect();
                let mut page = Layers(host.ctx.add_image(4, 4, pixels), 0);
                let mut out = Vec::new();
                for n in 0..125 {
                    // The light of the glass follows the pointer.
                    host.step(&mut page, 0.016, &[Event::PointerMoved(vec2(n as f32 * 4., 30.))]);
                    out.push((host.pixels(), host.info.gpu.kept, host.info.gpu.shapes));
                }
                out
            };
            let (kept, whole) = (run(false), run(true));
            assert!(kept[40].1 == 3 && kept[90].1 == 3 && whole.iter().all(|f| f.1 == 0), "{} {}", kept[40].1, kept[90].1);
            for (n, (a, b)) in kept.iter().zip(&whole).enumerate() {
                assert!(a.0 == b.0, "frame {n}, see through {see_through}");
            }
            // Once the glass is still: the bar and what clears its place, but nothing of what is kept.
            let drawn: Vec<_> = kept[115..].iter().map(|f| (f.1, f.2)).collect();
            assert!(drawn.iter().all(|f| f.0 >= 3 && f.1 == 2), "{drawn:?}");
        }
    }

    /// Something small that moves on a busy page with glass on glass: only what lies there is sent
    /// and drawn, in one go, and it looks as if all of it had been.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn a_frame_drawn_in_part_takes_only_what_lies_there() {
        struct Busy(crate::ImageId, u32);
        impl App for Busy {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                self.1 += 1;
                // Too seldom to be drawn on top of the page.
                let (all, n) = (ctx.screen, (self.1 / 10) as f32);
                let whole = Rect::from_min_size(Vec2::ZERO, vec2(1., 1.));
                let mut p = ctx.background();
                p.fill(all, 0., Color::hex(0x203040));
                for i in 0..600 {
                    let at = vec2((i % 40) as f32 * 20., (i / 40) as f32 * 40.);
                    p.fill(Rect::from_min_size(at, vec2(15., 30.)), 4., Color::hex(0x204080 + i * 0x010301));
                }
                // They reach further than the place they are given: into the ones that are drawn again.
                p.turned(0.785, |p| p.fill(Rect::from_min_size(vec2(372., 200.), vec2(120., 120.)), 0., Color::hex(0xff8000)));
                p.turned(0.785, |p| p.image(Rect::from_min_size(vec2(560., 200.), vec2(120., 120.)), 0., self.0, whole, Color::WHITE));
                p.leaning(Rect::from_min_size(vec2(516., 350.), vec2(120., 120.)), self.0, whole, Color::WHITE, vec2(0., 0.5), 100., 1., 0.);
                for (k, x, y, w, h) in [(0, 40., 40., 260., 160.), (1, 60., 60., 120., 60.), (2, 70., 70., 60., 30.)] {
                    let r = Rect::from_min_size(vec2(x, y), vec2(w, h));
                    let mut g = Glass::new(r, 12., Material { blur: 6., ..ctx.theme.regular });
                    ctx.prepare_glass(Id::new("pane").with(k), &mut g, false);
                    ctx.background().glass(&g);
                    ctx.background().fill(Rect::from_min_size(r.min + vec2(8., 8.), vec2(20., 6.)), 2., Color::WHITE);
                }
                for y in [262., 490.] {
                    ctx.background().fill(Rect::from_min_size(vec2(512., y), vec2(4. + (n * 3.) % 24., 6.)), 3., Color::WHITE)
                }
            }
        }
        let run = |full: bool| {
            let mut host = Headless::new(800, 600, 1.).unwrap();
            host.set_full_redraw(full);
            let pixels = (0..16u32).flat_map(|i| [(i * 16) as u8, (255 - i * 9) as u8, 120, 255]).collect();
            let mut page = Busy(host.ctx.add_image(4, 4, pixels), 0);
            let mut out = Vec::new();
            for n in 1..90 {
                host.step(&mut page, 0.016, &[]);
                if n > 40 && n % 10 == 0 {
                    out.push((host.pixels(), host.info.gpu))
                }
            }
            out
        };
        let (part, whole) = (run(false), run(true));
        for (n, (a, b)) in part.iter().zip(&whole).enumerate() {
            assert!(a.0 == b.0, "frame {n}");
            assert!(b.1.shapes > 600 && b.1.passes == 4, "{:?}", b.1);
            assert!((1..=2 * 64 * 64).contains(&a.1.redrawn_px) && a.1.shapes < 40 && a.1.passes == 1, "{:?}", a.1);
        }
    }

    /// Falling snow costs the flakes, not the page and the glass they fall in front of.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn small_things_all_over_a_still_page_are_drawn_on_top_of_it() {
        struct Snow(u32);
        impl App for Snow {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                self.0 += 1;
                let (n, all) = (self.0, ctx.screen);
                let mut p = ctx.background();
                p.fill(all, 0., Color::hex(0x203040));
                for i in 0..54 {
                    let at = vec2((i % 9) as f32 * 54., (i / 9) as f32 * 54.);
                    p.fill(Rect::from_min_size(at, vec2(44., 46.)), 6., Color::hex(0x204080 + i * 0x010301));
                }
                // From here on something moves on the page as well.
                let w = if n > 40 { (n * 3 % 24) as f32 } else { 0. };
                p.fill(Rect::from_min_size(vec2(424., 20.), vec2(4. + w, 6.)), 3., Color::WHITE);
                let pane = |ctx: &mut Context, layer: usize, name: &'static str, r: Rect| {
                    // No shadow: where it is so faint that it may cover what comes later, it darkens the flakes a bit.
                    let mut g = Glass::new(r, 16., Material { blur: 6., shadow: 0., ..ctx.theme.regular });
                    ctx.prepare_glass(Id::new(name), &mut g, false);
                    let all = ctx.screen;
                    let mut p = ctx.painter(layer, all);
                    p.glass(&g);
                    p.fill(Rect::from_min_size(r.min + vec2(12., 12.), vec2(60., 8.)), 4., Color::WHITE);
                };
                let bar = ctx.layer(Id::new("bar"), Order::Bar);
                pane(ctx, bar, "bar glass", Rect::from_min_size(vec2(60., 200.), vec2(250., 80.)));
                let snow = ctx.layer(Id::new("snow"), Order::Popover);
                let mut p = ctx.painter(snow, all);
                // Each in a place of its own. They stop in the end.
                let t = n.min(90) as f32;
                for i in 0..90 {
                    let (k, r) = (i as f32, 1.5 + (i % 4) as f32);
                    let at = vec2((i % 10) as f32 * 48. + (k * 13. + t * 0.7) % 38., (i / 10) as f32 * 35. + (k * 29. + t * 1.9) % 25.);
                    p.fill(Rect::from_min_size(at, vec2(r, r) * 2.), r, Color::white(0.7));
                }
                // Glass above the flakes shows them, so they have to be there when it looks.
                if (60..65).contains(&n) {
                    let toast = ctx.layer(Id::new("toast"), Order::Toast);
                    pane(ctx, toast, "toast glass", Rect::from_min_size(vec2(160., 20.), vec2(200., 60.)));
                }
            }
        }
        let run = |full: bool| {
            let mut host = Headless::new(480, 320, 1.).unwrap();
            host.set_full_redraw(full);
            let mut page = Snow(0);
            (1..140).map(|n| {
                host.step(&mut page, 0.033, &[]);
                (n, host.pixels(), host.info.gpu)
            }).collect::<Vec<_>>()
        };
        let (part, whole) = (run(false), run(true));
        // The flakes count as drawn: from the frames that were, an app can tell how many more there is time for.
        let few = |px: u64| (1..480 * 320 / 16).contains(&px);
        for ((n, a, s), (_, b, _)) in part.iter().zip(&whole) {
            // Blended in 8 bits instead of 10.
            let far = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(far <= 2, "frame {n} is off by {far}");
            match n {
                // The glass has faded in.
                20..40 => assert!(few(s.redrawn_px) && s.passes == 0 && s.captured_px == 0 && s.shapes == 90, "{n}: {s:?}"),
                // The bar on the page moves all the time too, so it comes along.
                45..60 | 75..90 => assert!(few(s.redrawn_px) && s.passes == 0 && s.shapes == 91, "{n}: {s:?}"),
                // All but the bar are part of the page again once they have been still for a while.
                130.. => assert!(few(s.redrawn_px) && s.passes == 0 && s.shapes == 1, "{n}: {s:?}"),
                _ => {}
            }
        }
        let snowed = |p: &[u8]| p.chunks(4).filter(|p| p[..3].iter().all(|v| *v > 170)).count();
        assert!(snowed(&part[30].1) > 1000);
    }

    /// The window was lost between the look at a frame and the drawing of it, so all of it is drawn
    /// again, even when all that moved in it lies on top.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn a_frame_that_was_not_shown_is_drawn_again() {
        struct Dot(f32);
        impl App for Dot {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                let all = ctx.screen;
                ctx.background().fill(all, 0., Color::hex(0x203040));
                ctx.background().fill(Rect::from_min_size(vec2(20. + self.0, 20.), vec2(8., 8.)), 4., Color::WHITE)
            }
        }
        let mut host = Headless::new(200, 100, 1.).unwrap();
        (0..9).for_each(|n| host.step(&mut Dot(n as f32), 0.016, &[]));
        assert!(host.renderer.on_top() == 1 && host.info.gpu.passes == 0);
        host.renderer.forget();
        host.step(&mut Dot(8.), 0.016, &[]);
        assert!(host.info.gpu.passes == 1 && host.info.gpu.redrawn_px >= 200 * 100, "{:?}", host.info.gpu);
    }

    /// The light in the glass turns with the device, also when nothing else in the frame changes.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn light_that_moves_reaches_the_glass() {
        let mut host = Headless::new(400, 200, 1.).unwrap();
        let mut at = |tilt: f32| {
            host.ctx.set_tilt(vec2(tilt, 0.));
            drawn(&mut host, 6.)
        };
        let (left, right) = (at(-0.6), at(0.6));
        assert!(left.iter().zip(&right).any(|(a, b)| a.abs_diff(*b) > 4))
    }

    /// Whatever moves, and whatever lies above and below it, looks as if all of the window had been drawn.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn a_heap_of_things_looks_the_same_however_it_is_drawn() {
        /// Its number, the frame, and whether only small things move, and only above the page.
        struct Heap(u32, u32, bool);
        impl App for Heap {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                self.1 += 1;
                let (mut seed, n, all) = (self.0, self.1, ctx.screen);
                let mut dice = |below: u32| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 8) % below
                };
                let clear = ctx.clear_color.a < 1.;
                ctx.background().fill(all, 0., Color::hex(0x304050).fade(if clear { 0.5 } else { 1. }));
                for i in 0..60 {
                    let layer = ctx.layer(Id::new("layer").with(i / 20), [Order::Content, Order::Bar, Order::Popover][i / 20]);
                    let (kind, color, sway) = (dice(12), Color::hex(0x404040 + dice(0xb0b0b0)), dice(3) * 2);
                    // One in two moves, and some of them stop in between.
                    let goes = n as f32 * if dice(2) == 0 && (n < 24 || dice(2) == 0) && (!self.2 || i >= 20) { 1.3 } else { 0. };
                    let kind = if self.2 && i >= 20 { kind % 9 } else { kind };
                    let size = if kind < 9 { vec2(3. + dice(11) as f32, 3. + dice(9) as f32) } else { vec2(90. + dice(160) as f32, 70. + dice(90) as f32) };
                    let at = vec2(dice(380) as f32, dice(280) as f32) + vec2((goes * 0.4).sin(), (goes * 0.3).cos()) * sway as f32;
                    // Some are only there from time to time.
                    let gone = dice(7) == 0 && n / 9 % 2 == i as u32 / 2 % 2;
                    let (r, clip) = (Rect::from_min_size(at, size), if dice(6) == 0 { Rect::from_min_size(vec2(100., 50.), vec2(160., 150.)) } else { all });
                    if gone {
                        continue;
                    }
                    if kind > 10 {
                        let mut g = Glass::new(r, 14., Material { blur: 5., shadow: 0., ..ctx.theme.regular });
                        ctx.prepare_glass(Id::new("glass").with(i), &mut g, false);
                        ctx.painter(layer, clip).glass(&g);
                        continue;
                    }
                    let mut p = ctx.painter(layer, clip);
                    match kind {
                        0 => p.line(r.min, r.max, 3., color),
                        1 => p.icon(r.center(), 12., Icon::Play, color),
                        2 => p.turned(0.6, |p| p.fill(r, 2., color)),
                        _ => p.fill(r, 3., color),
                    }
                }
            }
        }
        // Frames with something on top, and those where nothing else was drawn.
        let (mut on_top, mut alone, mut worst) = (0, 0, 0);
        for see_through in [false, true] {
            let mut hosts = [false, true].map(|full| {
                let mut host = Headless::with(400, 300, 1., see_through).unwrap();
                if see_through {
                    host.ctx.clear_color = Color::hex(0x406080).alpha(0.4)
                }
                host.set_full_redraw(full);
                host
            });
            for seed in 0..6 {
                let mut heaps = [0, 1].map(|_| Heap(seed * 977 + 5, 0, seed % 2 == 1));
                for n in 0..50 {
                    for (host, heap) in hosts.iter_mut().zip(&mut heaps) {
                        // As on Linux, where the window itself has round corners.
                        host.renderer.corner = if seed % 3 == 0 { 14. } else { 0. };
                        host.step(heap, 0.016, &[]);
                    }
                    let [part, _] = &hosts;
                    on_top += u32::from(part.renderer.on_top() > 0);
                    alone += u32::from(part.renderer.on_top() > 0 && part.info.gpu.passes == 0);
                    if n % 3 == 2 {
                        let [a, b] = [0, 1].map(|i| hosts[i].pixels());
                        // Drawn in an earlier pass, what lies above glass but next to it gives the glass a hint of its
                        // color. On top of everything it does not.
                        let far = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                        let hinted = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 2).count();
                        assert!(far <= 8 && hinted < 400, "frame {n} of {seed} is off by {far}, {hinted} times, see through {see_through}");
                        worst = worst.max(far);
                    }
                }
            }
        }
        println!("{on_top} of 600 frames with something on top, {alone} with nothing else, off by {worst} at most");
        assert!(on_top > 300 && alone > 60);
    }

    #[test]
    #[ignore = "requires a graphics adapter"]
    fn a_window_looks_the_same_after_it_was_closed() {
        #[derive(Default)]
        struct Page(Option<crate::ImageId>, u8);
        impl Page {
            fn load(&mut self, ctx: &mut Context) {
                self.0 = Some(ctx.add_image(2, 2, [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255; 4]].concat()));
            }
        }
        impl App for Page {
            fn sleep(&mut self, _: &mut Context) {
                self.0 = None;
                self.1 += 1
            }
            fn awake(&mut self, ctx: &mut Context) {
                self.load(ctx)
            }
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                let mut p = ctx.background();
                p.image(Rect::from_min_size(vec2(4., 4.), vec2(60., 60.)), 8., self.0.unwrap(), Rect::from_min_size(Vec2::ZERO, vec2(1., 1.)), Color::WHITE);
                p.icon(vec2(100., 30.), 24., Icon::Play, Color::WHITE);
                let l = ctx.text.layout("After a while", &TextStyle::new(16.));
                ctx.background().text(vec2(80., 60.), &l, Color::WHITE);
            }
        }
        let (mut host, mut page) = (Headless::new(240, 90, 1.).unwrap(), Page::default());
        host.ctx.clear_color = Color::black(1.);
        // Numbers of images go on where they were.
        for _ in 0..3 {
            let id = host.ctx.add_image(1, 1, vec![0; 4]);
            host.ctx.remove_image(id)
        }
        page.load(&mut host.ctx);
        host.step(&mut page, 0.016, &[]);
        let before = host.pixels();
        assert!(before.iter().filter(|v| **v > 200).count() > 9000);
        for n in 1..4 {
            // One that arrives meanwhile has nowhere to go.
            host.ctx.add_image(1, 1, vec![9; 4]);
            host.sleep(&mut page);
            assert_eq!(page.1, n);
            host.step(&mut page, 0.016, &[]);
            assert!(host.pixels() == before, "round {n}");
        }
    }
}
