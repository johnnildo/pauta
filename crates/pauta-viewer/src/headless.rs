//! Runs a window without a screen: Slint's software renderer draws frames into memory, keys are
//! dispatched as window events. Used to check the viewer, and piano-practice's window, on a
//! machine nobody is looking at.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel, SharedString};

use crate::app::{App, MainWindow};
use crate::viewer::Viewer;

struct HeadlessPlatform {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

fn physical(width: u32, height: u32, scale: f32) -> PhysicalSize {
    PhysicalSize::new((width as f32 * scale).round() as u32, (height as f32 * scale).round() as u32)
}

/// The one window of the headless platform. Any Slint component created after
/// [`HeadlessWindow::install`] lives in it.
pub struct HeadlessWindow {
    window: Rc<MinimalSoftwareWindow>,
    size: Cell<PhysicalSize>,
}

impl HeadlessWindow {
    /// Installs the headless platform: once per process, before any other Slint call.
    pub fn install() -> Result<HeadlessWindow, String> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(HeadlessPlatform { window: window.clone(), start: Instant::now() }))
            .map_err(|e| format!("headless platform: {e}"))?;
        Ok(HeadlessWindow { window, size: Cell::new(PhysicalSize::new(0, 0)) })
    }

    /// Shows `ui` at `width` x `height` logical px and `scale`, focused.
    pub fn show(&self, ui: &impl ComponentHandle, width: u32, height: u32, scale: f32) -> Result<(), String> {
        let size = physical(width, height, scale);
        ui.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        self.window.set_size(size);
        self.size.set(size);
        ui.show().map_err(|e| e.to_string())?;
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        Ok(())
    }

    pub fn window(&self) -> &slint::Window {
        self.window.window()
    }

    pub fn size(&self) -> PhysicalSize {
        self.size.get()
    }

    /// Resizes the window to `width` x `height` logical px at `scale`, as a window system would.
    pub fn resize(&self, width: u32, height: u32, scale: f32) {
        let size = physical(width, height, scale);
        self.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        self.window.set_size(size);
        self.size.set(size);
    }

    /// Presses and releases a key, as the window system would deliver it.
    pub fn press(&self, text: impl Into<SharedString>) {
        let text = text.into();
        self.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.window().dispatch_event(WindowEvent::KeyReleased { text });
    }

    /// Lets `d` pass for Slint's timers (the resize debounce), then runs them.
    pub fn advance(&self, d: Duration) {
        std::thread::sleep(d);
        slint::platform::update_timers_and_animations();
    }

    /// Renders a frame: RGB pixels, row by row.
    pub fn frame(&self) -> Vec<Rgb8Pixel> {
        slint::platform::update_timers_and_animations();
        let size = self.size.get();
        let (w, h) = (size.width as usize, size.height as usize);
        let mut buffer = vec![Rgb8Pixel::default(); w * h];
        self.window.request_redraw();
        self.window.draw_if_needed(|renderer| {
            renderer.render(&mut buffer, w);
        });
        buffer
    }

    pub fn png(&self, frame: &[Rgb8Pixel]) -> Result<Vec<u8>, String> {
        let rgba: Vec<u8> = frame.iter().flat_map(|p| [p.r, p.g, p.b, 255]).collect();
        let size = self.size.get();
        let size = tiny_skia::IntSize::from_wh(size.width, size.height).ok_or("empty frame")?;
        let pixmap = tiny_skia::Pixmap::from_vec(rgba, size).ok_or("frame size")?;
        pixmap.encode_png().map_err(|e| e.to_string())
    }
}

/// The viewer's window, headless.
pub struct Headless {
    window: HeadlessWindow,
    pub app: Rc<App>,
}

impl Headless {
    /// Installs the headless platform (once per process, before any other Slint call) and opens
    /// the window at `width` x `height` logical px and `scale`. `load` gets the layout width the
    /// window leaves for the score.
    pub fn new(
        width: u32,
        height: u32,
        scale: f32,
        load: impl FnOnce(f64) -> Result<Viewer, String>,
    ) -> Result<Headless, String> {
        let window = HeadlessWindow::install()?;
        let ui = MainWindow::new().map_err(|e| e.to_string())?;
        window.show(&ui, width, height, scale)?;
        let viewer = load(crate::viewer::container_width_for(ui.get_visible_width() as f64))?;
        let app = App::new(ui, viewer);
        app.refresh_tiles();
        Ok(Headless { window, app })
    }

    pub fn size(&self) -> PhysicalSize {
        self.window.size()
    }

    /// Resizes the window to `width` x `height` logical px at `scale`, as a window system would.
    pub fn resize(&self, width: u32, height: u32, scale: f32) {
        self.window.resize(width, height, scale);
    }

    /// Presses and releases a key, as the window system would deliver it.
    pub fn press(&self, text: impl Into<SharedString>) {
        self.window.press(text);
    }

    /// Lets `d` pass for Slint's timers (the resize debounce), then runs them.
    pub fn advance(&self, d: Duration) {
        self.window.advance(d);
    }

    /// Renders a frame: RGB pixels, row by row.
    pub fn frame(&self) -> Vec<Rgb8Pixel> {
        self.window.frame()
    }

    pub fn png(&self, frame: &[Rgb8Pixel]) -> Result<Vec<u8>, String> {
        self.window.png(frame)
    }
}
