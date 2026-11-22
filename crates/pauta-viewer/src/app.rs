//! The Slint window and its wiring to [`Viewer`].

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use slint::{Image, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::viewer::{Key, Viewer, container_width_for, scroll_target};

slint::slint! {
    #[edition = "1.19"]
    import { ScrollView } from "std-widgets.slint";

    export struct PageData { x: length, y: length, width: length, height: length }
    export struct TileData { x: length, y: length, width: length, height: length, image: image }

    export component MainWindow inherits Window {
        title: "pauta viewer";
        preferred-width: 1248px;
        preferred-height: 900px;
        background: #d4d4d8;
        forward-focus: keys;

        in property <[PageData]> pages;
        in property <[TileData]> tiles;
        in property <length> content-width;
        in property <length> content-height;
        in property <bool> cursor-visible;
        in property <length> cursor-x;
        in property <length> cursor-y;
        in property <length> cursor-width;
        in property <length> cursor-height;
        in property <string> status;
        in-out property <length> viewport-y <=> view.content-y;
        out property <length> visible-width: view.visible-width;
        out property <length> visible-height: view.visible-height;
        out property <float> scale-factor: 1px / 1phx;

        callback key(string) -> bool;
        callback viewport-changed();
        callback geometry-changed();

        changed visible-width => { root.geometry-changed(); }
        changed scale-factor => { root.geometry-changed(); }

        VerticalLayout {
            keys := FocusScope {
                key-pressed(event) => { return root.key(event.text) ? EventResult.accept : EventResult.reject; }

                view := ScrollView {
                    property <length> left: max(0px, (self.visible-width - root.content-width) / 2);
                    content-width: max(root.content-width, self.visible-width);
                    content-height: root.content-height;
                    changed content-y => { root.viewport-changed(); }

                    for page in root.pages: Rectangle {
                        x: view.left + page.x;
                        y: page.y;
                        width: page.width;
                        height: page.height;
                        background: white;
                        drop-shadow-blur: 4px;
                        drop-shadow-color: #00000040;
                    }
                    for tile in root.tiles: Image {
                        x: view.left + tile.x;
                        y: tile.y;
                        width: tile.width;
                        height: tile.height;
                        source: tile.image;
                        image-fit: fill;
                    }
                    if root.cursor-visible: Rectangle {
                        x: view.left + root.cursor-x;
                        y: root.cursor-y;
                        width: root.cursor-width;
                        height: root.cursor-height;
                        // OSMD's default cursor colour, #33e02f at half opacity
                        background: #33e02f80;
                    }
                }
            }
            Rectangle {
                height: 28px;
                background: #fafafa;
                Text {
                    x: 10px;
                    width: parent.width - 20px;
                    text: root.status;
                    vertical-alignment: center;
                    overflow: elide;
                    color: #18181b;
                }
            }
        }
    }
}

const RESIZE_DEBOUNCE: Duration = Duration::from_millis(250);

/// The window plus the viewer behind it.
pub struct App {
    me: Weak<App>,
    pub ui: MainWindow,
    viewer: RefCell<Viewer>,
    pages: Rc<VecModel<PageData>>,
    tiles: Rc<VecModel<TileData>>,
    resize: Timer,
}

impl App {
    pub fn new(ui: MainWindow, viewer: Viewer) -> Rc<App> {
        let app = Rc::new_cyclic(|me| App {
            me: me.clone(),
            ui,
            viewer: RefCell::new(viewer),
            pages: Rc::new(VecModel::default()),
            tiles: Rc::new(VecModel::default()),
            resize: Timer::default(),
        });
        app.ui.set_pages(ModelRc::from(app.pages.clone()));
        app.ui.set_tiles(ModelRc::from(app.tiles.clone()));
        let weak = app.me.clone();
        app.ui.on_key(move |text| weak.upgrade().is_some_and(|app| app.key(&text)));
        let weak = app.me.clone();
        app.ui.on_viewport_changed(move || {
            if let Some(app) = weak.upgrade() {
                app.refresh_tiles();
            }
        });
        let weak = app.me.clone();
        app.ui.on_geometry_changed(move || {
            if let Some(app) = weak.upgrade() {
                app.geometry_changed();
            }
        });
        app.sync_layout();
        app.sync_cursor();
        app
    }

    pub fn viewer(&self) -> std::cell::Ref<'_, Viewer> {
        self.viewer.borrow()
    }

    /// Handles a key as the window does; false when the key is not bound.
    pub fn key(&self, text: &str) -> bool {
        let Some(key) = Key::from_text(text) else { return false };
        let moved = self.viewer.borrow_mut().handle_key(key);
        self.sync_cursor();
        if moved {
            self.scroll_cursor_into_view();
        }
        self.refresh_tiles();
        true
    }

    fn view(&self) -> (f64, f64) {
        (-self.ui.get_viewport_y() as f64, self.ui.get_visible_height() as f64)
    }

    /// Puts the page and tile rectangles into the models, without images.
    fn sync_layout(&self) {
        let v = self.viewer.borrow();
        let (width, height) = v.content_size();
        self.ui.set_content_width(width as f32);
        self.ui.set_content_height(height as f32);
        let pages: Vec<PageData> = v
            .page_rects()
            .iter()
            .map(|r| PageData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32 })
            .collect();
        self.pages.set_vec(pages);
        let tiles: Vec<TileData> = (0..v.tiles().len()).map(|i| tile_data(&v, i)).collect();
        self.tiles.set_vec(tiles);
    }

    fn sync_cursor(&self) {
        let v = self.viewer.borrow();
        let rect = v.cursor_rect();
        self.ui.set_cursor_visible(rect.is_some());
        if let Some(r) = rect {
            self.ui.set_cursor_x(r.x as f32);
            self.ui.set_cursor_y(r.y as f32);
            self.ui.set_cursor_width(r.width as f32);
            self.ui.set_cursor_height(r.height as f32);
        }
        self.ui.set_status(v.status().into());
    }

    pub fn scroll_cursor_into_view(&self) {
        let (top, height) = self.view();
        let v = self.viewer.borrow();
        let Some(cursor) = v.cursor_rect() else { return };
        if let Some(target) = scroll_target(top, height, v.content_size().1, cursor.y) {
            self.ui.set_viewport_y(-target as f32);
        }
    }

    /// Draws the tiles the viewport needs and hands changed images to the window.
    pub fn refresh_tiles(&self) {
        let (top, height) = self.view();
        let mut v = self.viewer.borrow_mut();
        let changed = match v.ensure_tiles(top, height) {
            Ok(changed) => changed,
            Err(e) => {
                eprintln!("pauta-viewer: drawing failed: {e}");
                return;
            }
        };
        for i in changed {
            if i < self.tiles.row_count() {
                self.tiles.set_row_data(i, tile_data(&v, i));
            }
        }
    }

    fn geometry_changed(&self) {
        let scale = self.ui.get_scale_factor() as f64;
        if self.viewer.borrow_mut().set_scale(scale) {
            self.sync_layout();
            self.refresh_tiles();
        }
        let weak = self.me.clone();
        self.resize.start(TimerMode::SingleShot, RESIZE_DEBOUNCE, move || {
            if let Some(app) = weak.upgrade() {
                app.relayout();
            }
        });
    }

    /// Lays the score out again for the viewport's width, if it changed.
    pub fn relayout(&self) {
        let width = container_width_for(self.ui.get_visible_width() as f64);
        let changed = match self.viewer.borrow_mut().set_container_width(width) {
            Ok(changed) => changed,
            Err(e) => {
                eprintln!("pauta-viewer: layout failed: {e}");
                return;
            }
        };
        if changed {
            self.sync_layout();
            self.sync_cursor();
            self.scroll_cursor_into_view();
            self.refresh_tiles();
        }
    }
}

fn tile_data(v: &Viewer, i: usize) -> TileData {
    let r = v.tile_rect(i);
    let image = v.tiles()[i].image.clone().map(Image::from_rgba8).unwrap_or_default();
    TileData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32, image }
}
