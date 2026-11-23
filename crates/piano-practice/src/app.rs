//! The Slint window: the piece library (the start screen), and the practice view with a
//! toolbar of big touch targets, the score pages (pauta-viewer's [`PageTiles`]) with the cursor,
//! and a status bar; wired to the [`Controller`] and the [`Library`].
//!
//! Made for a portrait touchscreen on the piano (1080 x 1920) but laid out for any size: the
//! score is laid out again for the window's width after resizing settles, as in pauta-viewer.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::Duration;

use pauta_viewer::pages::{PageTiles, container_width_for, scroll_target};
use slint::{Image, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::controller::{Action, Controller};
use crate::debug_log;
use crate::library::{Imported, Library, Piece};
use crate::midi::{MidiManager, MidiSink, MidirBackend};
use crate::pauta_score_adapter::MarkKind;

slint::slint! {
    #[edition = "1.19"]
    import { ScrollView, LineEdit, ListView } from "std-widgets.slint";

    export struct PageData { x: length, y: length, width: length, height: length }
    export struct TileData { x: length, y: length, width: length, height: length, image: image }
    export struct MarkData { x: length, y: length, width: length, height: length, color: color }
    export struct PieceData { title: string, composer: string }

    component BigButton inherits Rectangle {
        in property <string> text;
        in property <bool> enabled: true;
        in property <bool> primary: false;
        in property <bool> danger: false;
        callback clicked();
        min-height: 64px;
        min-width: 72px;
        horizontal-stretch: 1;
        border-radius: 10px;
        // disabled: flat and darker than the toolbar's raised buttons, text dimmed
        background: !root.enabled ? #262626
            : touch.pressed ? (root.primary ? #15803d : root.danger ? #b91c1c : #71717a)
            : (root.primary ? #16a34a : root.danger ? #dc2626 : #52525b);
        border-width: root.enabled ? 0px : 1px;
        border-color: #3f3f46;
        drop-shadow-blur: root.enabled ? 3px : 0px;
        drop-shadow-offset-y: root.enabled ? 1px : 0px;
        drop-shadow-color: #00000080;
        touch := TouchArea {
            enabled: root.enabled;
            clicked => { root.clicked(); }
        }
        Text {
            text: root.text;
            color: root.enabled ? #fafafa : #71717a;
            opacity: root.enabled ? 1.0 : 0.6;
            font-size: 22px;
            font-weight: 600;
            horizontal-alignment: center;
            vertical-alignment: center;
            overflow: elide;
        }
    }

    component PieceRow inherits Rectangle {
        in property <string> title;
        in property <string> composer;
        callback clicked();
        callback remove-clicked();
        border-radius: 10px;
        background: touch.pressed ? #3f3f46 : #2d2d2d;
        touch := TouchArea {
            clicked => { root.clicked(); }
        }
        HorizontalLayout {
            padding-left: 20px;
            padding-right: 12px;
            padding-top: 10px;
            padding-bottom: 10px;
            spacing: 12px;
            VerticalLayout {
                alignment: center;
                horizontal-stretch: 1;
                spacing: 4px;
                Text {
                    text: root.title;
                    color: #fafafa;
                    font-size: 26px;
                    font-weight: 600;
                    overflow: elide;
                }
                if root.composer != "": Text {
                    text: root.composer;
                    color: #a1a1aa;
                    font-size: 20px;
                    overflow: elide;
                }
            }
            BigButton {
                text: "Remove";
                horizontal-stretch: 0;
                width: 140px;
                clicked => { root.remove-clicked(); }
            }
        }
    }

    export component MainWindow inherits Window {
        title: root.window-title;
        preferred-width: 1280px;
        preferred-height: 900px;
        min-width: 360px;
        min-height: 480px;
        background: #1e1e1e;
        forward-focus: keys;

        in property <string> window-title: "Piano Practice";
        in property <[PageData]> pages;
        in property <[TileData]> tiles;
        in property <[MarkData]> marks;
        in property <length> content-width;
        in property <length> content-height;
        in property <bool> cursor-visible;
        in property <length> cursor-x;
        in property <length> cursor-y;
        in property <length> cursor-width;
        in property <length> cursor-height;
        in property <string> start-label: "Start";
        in property <bool> can-start;
        in property <bool> can-navigate;
        in property <string> midi-text;
        in property <string> position-text;
        in property <string> state-text;
        in property <string> result-text;
        in property <bool> result-wrong;
        in-out property <bool> library-visible: true;
        in property <[PieceData]> pieces;
        in property <string> library-message;
        in property <bool> library-message-wrong;
        in-out property <bool> confirm-visible;
        in-out property <int> remove-index;
        in property <int> first-measure;
        in property <int> last-measure;
        in-out property <bool> goto-visible;
        in-out property <length> viewport-y <=> view.content-y;
        out property <length> visible-width: view.visible-width;
        out property <length> visible-height: view.visible-height;
        out property <float> scale-factor: 1px / 1phx;

        callback library-clicked();
        callback import-clicked();
        callback piece-clicked(int);
        callback remove-confirmed(int);
        callback start-clicked();
        callback previous-measure-clicked();
        callback next-measure-clicked();
        callback restart-clicked();
        callback key(string, bool) -> bool;
        callback goto-accepted(string);
        callback viewport-changed();
        callback geometry-changed();

        public function refocus() { keys.focus(); }

        changed visible-width => { root.geometry-changed(); }
        changed scale-factor => { root.geometry-changed(); }

        VerticalLayout {
            Rectangle {
                background: #2d2d2d;
                HorizontalLayout {
                    padding: 10px;
                    spacing: 10px;
                    BigButton { text: "Library"; clicked => { root.library-clicked(); } }
                    BigButton {
                        text: root.start-label;
                        primary: true;
                        enabled: root.can-start;
                        clicked => { root.start-clicked(); }
                    }
                    BigButton {
                        text: "◀ Measure";
                        enabled: root.can-navigate;
                        clicked => { root.previous-measure-clicked(); }
                    }
                    BigButton {
                        text: "Measure ▶";
                        enabled: root.can-navigate;
                        clicked => { root.next-measure-clicked(); }
                    }
                    BigButton {
                        text: "Restart";
                        enabled: root.can-start;
                        clicked => { root.restart-clicked(); }
                    }
                }
            }
            keys := FocusScope {
                key-pressed(event) => {
                    return root.key(event.text, event.modifiers.control) ? EventResult.accept : EventResult.reject;
                }
                Rectangle {
                    background: #d4d4d8;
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
                        // green heads and wrong-note ellipses, drawn over the page images
                        for mark in root.marks: Rectangle {
                            x: view.left + mark.x;
                            y: mark.y;
                            width: mark.width;
                            height: mark.height;
                            border-radius: min(mark.width, mark.height) / 2;
                            background: mark.color;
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
            }
            Rectangle {
                background: #2d2d2d;
                height: 48px;
                HorizontalLayout {
                    padding-left: 14px;
                    padding-right: 14px;
                    spacing: 24px;
                    Text {
                        text: root.midi-text;
                        color: #a1a1aa;
                        font-size: 18px;
                        vertical-alignment: center;
                        overflow: elide;
                        horizontal-stretch: 1;
                    }
                    Text {
                        text: root.position-text;
                        color: #e4e4e7;
                        font-size: 18px;
                        vertical-alignment: center;
                    }
                    Text {
                        text: root.state-text;
                        color: #e4e4e7;
                        font-size: 18px;
                        vertical-alignment: center;
                        overflow: elide;
                        horizontal-stretch: 2;
                    }
                    Text {
                        text: root.result-text;
                        color: root.result-wrong ? #f87171 : #4ade80;
                        font-size: 18px;
                        font-weight: 600;
                        vertical-alignment: center;
                        horizontal-alignment: right;
                        overflow: elide;
                        horizontal-stretch: 1;
                    }
                }
            }
        }

        if root.goto-visible: Rectangle {
            background: #00000099;
            TouchArea {
                clicked => {
                    root.goto-visible = false;
                    root.refocus();
                }
            }
            Rectangle {
                width: min(420px, parent.width - 32px);
                height: 160px;
                border-radius: 10px;
                background: #2d2d2d;
                FocusScope {
                    key-pressed(event) => {
                        if event.text == Key.Escape {
                            root.goto-visible = false;
                            root.refocus();
                            return accept;
                        }
                        return reject;
                    }
                    VerticalLayout {
                        padding: 20px;
                        spacing: 14px;
                        Text {
                            text: "Go to measure (" + root.first-measure + "–" + root.last-measure + ")";
                            color: #e4e4e7;
                            font-size: 20px;
                        }
                        input := LineEdit {
                            font-size: 22px;
                            input-type: number;
                            accepted(text) => {
                                root.goto-visible = false;
                                root.goto-accepted(text);
                                root.refocus();
                            }
                            init => { self.focus(); }
                        }
                    }
                }
            }
        }

        if root.library-visible: Rectangle {
            background: #1e1e1e;
            // the practice view underneath gets no taps
            TouchArea {}
            VerticalLayout {
                Rectangle {
                    background: #2d2d2d;
                    HorizontalLayout {
                        padding: 10px;
                        spacing: 10px;
                        Text {
                            text: "Library";
                            color: #fafafa;
                            font-size: 30px;
                            font-weight: 700;
                            vertical-alignment: center;
                            horizontal-stretch: 1;
                        }
                        BigButton {
                            text: "Import";
                            primary: true;
                            horizontal-stretch: 0;
                            width: 200px;
                            clicked => { root.import-clicked(); }
                        }
                    }
                }
                Rectangle {
                    vertical-stretch: 1;
                    if root.pieces.length == 0: Text {
                        text: "No pieces yet. Tap Import to add MusicXML files.";
                        color: #a1a1aa;
                        font-size: 22px;
                        horizontal-alignment: center;
                        vertical-alignment: center;
                        wrap: word-wrap;
                    }
                    ListView {
                        for piece[i] in root.pieces: Rectangle {
                            height: 108px;
                            PieceRow {
                                x: 12px;
                                y: 6px;
                                width: parent.width - 24px;
                                height: parent.height - 12px;
                                title: piece.title;
                                composer: piece.composer;
                                clicked => { root.piece-clicked(i); }
                                remove-clicked => {
                                    root.remove-index = i;
                                    root.confirm-visible = true;
                                }
                            }
                        }
                    }
                }
                Rectangle {
                    background: #2d2d2d;
                    height: 48px;
                    Text {
                        x: 14px;
                        width: parent.width - 28px;
                        text: root.library-message;
                        color: root.library-message-wrong ? #f87171 : #a1a1aa;
                        font-size: 18px;
                        vertical-alignment: center;
                        overflow: elide;
                    }
                }
            }
        }

        if root.library-visible && root.confirm-visible: Rectangle {
            background: #00000099;
            TouchArea {
                clicked => { root.confirm-visible = false; }
            }
            Rectangle {
                width: min(600px, parent.width - 32px);
                height: 240px;
                border-radius: 12px;
                background: #2d2d2d;
                TouchArea {}
                VerticalLayout {
                    padding: 24px;
                    spacing: 20px;
                    Text {
                        text: "Remove “" + root.pieces[root.remove-index].title + "” from the library?";
                        color: #fafafa;
                        font-size: 24px;
                        wrap: word-wrap;
                        vertical-stretch: 1;
                    }
                    HorizontalLayout {
                        spacing: 16px;
                        BigButton {
                            text: "Cancel";
                            clicked => { root.confirm-visible = false; }
                        }
                        BigButton {
                            text: "Remove";
                            danger: true;
                            clicked => {
                                root.confirm-visible = false;
                                root.remove-confirmed(root.remove-index);
                            }
                        }
                    }
                }
            }
        }
    }
}

const RESIZE_DEBOUNCE: Duration = Duration::from_millis(250);
const MIDI_POLL: Duration = Duration::from_secs(1);

/// The window, the controller behind it, and the page images.
pub struct App {
    me: Weak<App>,
    pub ui: MainWindow,
    pub controller: RefCell<Controller>,
    pages: RefCell<Option<PageTiles>>,
    page_model: Rc<VecModel<PageData>>,
    tile_model: Rc<VecModel<TileData>>,
    mark_model: Rc<VecModel<MarkData>>,
    library: Library,
    pieces: RefCell<Vec<Piece>>,
    piece_model: Rc<VecModel<PieceData>>,
    sink: MidiSink,
    midi: RefCell<Option<MidiManager<MidirBackend>>>,
    resize: Timer,
    clock_timer: Timer,
    midi_timer: Timer,
}

thread_local! {
    static CURRENT: RefCell<Weak<App>> = const { RefCell::new(Weak::new()) };
}

/// The app on this (the UI) thread, for work posted from other threads.
pub fn current() -> Option<Rc<App>> {
    CURRENT.with(|c| c.borrow().upgrade())
}

impl App {
    /// `sink` is where MIDI messages arrive; whoever pushes into it must get [`App::pump`] called
    /// on the UI thread (the real app posts it with `slint::invoke_from_event_loop`). The window
    /// starts on the library.
    pub fn new(ui: MainWindow, controller: Controller, sink: MidiSink, library: Library) -> Rc<App> {
        let app = Rc::new_cyclic(|me| App {
            me: me.clone(),
            ui,
            controller: RefCell::new(controller),
            pages: RefCell::new(None),
            page_model: Rc::new(VecModel::default()),
            tile_model: Rc::new(VecModel::default()),
            mark_model: Rc::new(VecModel::default()),
            library,
            pieces: RefCell::new(Vec::new()),
            piece_model: Rc::new(VecModel::default()),
            sink,
            midi: RefCell::new(None),
            resize: Timer::default(),
            clock_timer: Timer::default(),
            midi_timer: Timer::default(),
        });
        CURRENT.with(|c| *c.borrow_mut() = app.me.clone());
        app.ui.set_pages(ModelRc::from(app.page_model.clone()));
        app.ui.set_tiles(ModelRc::from(app.tile_model.clone()));
        app.ui.set_marks(ModelRc::from(app.mark_model.clone()));
        app.ui.set_pieces(ModelRc::from(app.piece_model.clone()));
        app.ui.set_midi_text("MIDI: off".into());

        let w = app.me.clone();
        app.ui.on_key(move |text: slint::SharedString, ctrl: bool| w.upgrade().is_some_and(|app| app.key(&text, ctrl)));
        let w = app.me.clone();
        app.ui.on_library_clicked(move || {
            if let Some(app) = w.upgrade() {
                app.show_library();
            }
        });
        let w = app.me.clone();
        app.ui.on_import_clicked(move || {
            if let Some(app) = w.upgrade() {
                app.import_dialog();
            }
        });
        let w = app.me.clone();
        app.ui.on_piece_clicked(move |i| {
            if let Some(app) = w.upgrade() {
                app.open_piece(i as usize);
            }
        });
        let w = app.me.clone();
        app.ui.on_remove_confirmed(move |i| {
            if let Some(app) = w.upgrade() {
                app.remove_piece(i as usize);
            }
        });
        let wire = |action| {
            let w = app.me.clone();
            move || {
                if let Some(app) = w.upgrade() {
                    app.action(action);
                }
            }
        };
        app.ui.on_start_clicked(wire(Action::StartStop));
        app.ui.on_previous_measure_clicked(wire(Action::PreviousMeasure));
        app.ui.on_next_measure_clicked(wire(Action::NextMeasure));
        app.ui.on_restart_clicked(wire(Action::Restart));
        let w = app.me.clone();
        app.ui.on_goto_accepted(move |text| {
            if let Some(app) = w.upgrade()
                && let Ok(n) = text.trim().parse::<i64>()
            {
                app.action(Action::GoToMeasure(n));
            }
        });
        let w = app.me.clone();
        app.ui.on_viewport_changed(move || {
            if let Some(app) = w.upgrade() {
                app.refresh_tiles();
                app.sync_marks();
            }
        });
        let w = app.me.clone();
        app.ui.on_geometry_changed(move || {
            if let Some(app) = w.upgrade() {
                app.geometry_changed();
            }
        });
        app.refresh_library();
        app.sync();
        app
    }

    /// Starts polling MIDI ports (once now, then every second).
    pub fn start_midi(&self, wanted: Option<String>) {
        *self.midi.borrow_mut() = Some(MidiManager::new(MidirBackend::new("piano-practice"), self.sink.clone(), wanted));
        self.poll_midi();
        let w = self.me.clone();
        self.midi_timer.start(TimerMode::Repeated, MIDI_POLL, move || {
            if let Some(app) = w.upgrade() {
                app.poll_midi();
            }
        });
    }

    fn poll_midi(&self) {
        let mut midi = self.midi.borrow_mut();
        let Some(m) = midi.as_mut() else { return };
        for line in m.poll() {
            debug_log::line(&line);
        }
        self.ui.set_midi_text(m.status().into());
    }

    pub fn sink(&self) -> &MidiSink {
        &self.sink
    }

    /// Opens a score laid out for the window's width, in the practice view.
    pub fn open(&self, path: &std::path::Path) -> bool {
        let width = container_width_for(self.ui.get_visible_width() as f64);
        let loaded = self.controller.borrow_mut().load(path, width);
        match &loaded {
            Ok(()) => {
                let c = self.controller.borrow();
                let l = c.loaded.as_ref().expect("just loaded");
                self.ui.set_first_measure(l.measure_numbers.first().copied().unwrap_or(0) as i32);
                self.ui.set_last_measure(l.last_measure() as i32);
                *self.pages.borrow_mut() = Some(PageTiles::new(l.score(), self.ui.get_scale_factor() as f64));
                drop(c);
                self.ui.set_library_visible(false);
                self.ui.set_viewport_y(0.0);
                self.sync_layout();
                self.ui.invoke_refocus();
            }
            Err(e) => self.library_message(&format!("Could not open it: {e}"), true),
        }
        self.sync();
        loaded.is_ok()
    }

    // ------------------------------------------------------------------ library

    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The pieces listed, as the window shows them.
    pub fn pieces(&self) -> Vec<Piece> {
        self.pieces.borrow().clone()
    }

    /// Reads the library folder again.
    pub fn refresh_library(&self) {
        let pieces = self.library.pieces();
        self.piece_model.set_vec(
            pieces
                .iter()
                .map(|p| PieceData { title: p.title.as_str().into(), composer: p.composer.as_str().into() })
                .collect::<Vec<_>>(),
        );
        *self.pieces.borrow_mut() = pieces;
    }

    fn library_message(&self, text: &str, wrong: bool) {
        self.ui.set_library_message(text.into());
        self.ui.set_library_message_wrong(wrong);
    }

    /// Back to the library, practice stopped.
    pub fn show_library(&self) {
        self.controller.borrow_mut().stop();
        self.ui.set_goto_visible(false);
        self.refresh_library();
        self.library_message("", false);
        self.ui.set_library_visible(true);
        self.sync();
    }

    pub fn open_piece(&self, index: usize) {
        let Some(piece) = self.pieces.borrow().get(index).cloned() else { return };
        debug_log::line(&format!("[app] Opening {} ({})", piece.title, piece.path.display()));
        self.open(&piece.path);
    }

    pub fn remove_piece(&self, index: usize) {
        let Some(piece) = self.pieces.borrow().get(index).cloned() else { return };
        match self.library.remove(&piece.path) {
            Ok(()) => {
                debug_log::line(&format!("[app] Removed {} from the library", piece.path.display()));
                self.library_message(&format!("Removed “{}”.", piece.title), false);
            }
            Err(e) => {
                debug_log::line(&format!("[app] Error: could not remove {}: {e}", piece.path.display()));
                self.library_message(&format!("Could not remove “{}”: {e}", piece.title), true);
            }
        }
        self.refresh_library();
    }

    /// Imports files into the library (what the import dialog does once files are picked).
    pub fn import_files(&self, files: &[PathBuf]) {
        let results = self.library.import(files);
        self.import_done(&results);
    }

    /// The file dialog and the import (which loads each file with pauta) run on their own
    /// thread (the XDG portal on Linux, the common dialog on Windows); the results come back to
    /// the UI thread.
    pub fn import_dialog(&self) {
        debug_log::line("[app] Opening import dialog...");
        let library = self.library.clone();
        self.library_message("Choose MusicXML files to import…", false);
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title("Import MusicXML into the library")
                .add_filter("MusicXML", &["musicxml", "xml", "mxl"])
                .pick_files();
            let results = picked.map(|files| library.import(&files));
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = current() else { return };
                match results {
                    Some(results) => app.import_done(&results),
                    None => {
                        debug_log::line("[app] Import dialog canceled");
                        app.library_message("", false);
                    }
                }
            });
        });
    }

    fn import_done(&self, results: &[Imported]) {
        let name = |p: &std::path::Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (mut added, mut duplicates, mut failed) = (0, Vec::new(), Vec::new());
        for r in results {
            match r {
                Imported::Added(piece) => {
                    debug_log::line(&format!("[app] Imported {} as {}", piece.title, piece.path.display()));
                    added += 1;
                }
                Imported::Duplicate { file, existing } => {
                    debug_log::line(&format!("[app] {} is in the library already ({})", file.display(), existing.display()));
                    duplicates.push(name(file));
                }
                Imported::Failed { file, error } => {
                    debug_log::line(&format!("[app] Error: could not import {}: {error}", file.display()));
                    failed.push(format!("{}: {error}", name(file)));
                }
            }
        }
        let mut parts = vec![format!("Imported {added}.")];
        if !duplicates.is_empty() {
            parts.push(format!("Already in the library: {}.", duplicates.join(", ")));
        }
        if !failed.is_empty() {
            parts.push(format!("Could not load {}.", failed.join("; ")));
        }
        self.library_message(&parts.join(" "), !failed.is_empty());
        self.refresh_library();
    }

    pub fn action(&self, action: Action) {
        self.controller.borrow_mut().action(action);
        self.sync();
    }

    /// Keys as in the TS app: j/k one position, J/K one measure, Ctrl+G go to (a measure here,
    /// a position in TS), plus Space start/stop. False when not bound or on the library.
    pub fn key(&self, text: &str, ctrl: bool) -> bool {
        if self.ui.get_library_visible() {
            return false;
        }
        let action = match (text, ctrl) {
            ("g" | "G" | "\u{7}", true) => {
                if self.controller.borrow().loaded.is_some() {
                    self.ui.set_goto_visible(true);
                }
                return true;
            }
            (_, true) => return false,
            (" ", _) => Action::StartStop,
            ("j", _) => Action::PreviousPosition,
            ("k", _) => Action::NextPosition,
            ("J", _) => Action::PreviousMeasure,
            ("K", _) => Action::NextMeasure,
            _ => return false,
        };
        self.action(action);
        true
    }

    /// Takes queued MIDI messages and due timers to the controller, then updates the window.
    /// Logs how long that kept the UI thread busy, for the lag between key and cursor.
    pub fn pump(&self) {
        let started = std::time::Instant::now();
        let messages = self.sink.drain();
        {
            let mut c = self.controller.borrow_mut();
            for m in &messages {
                c.midi(m);
            }
            c.fire_timers();
        }
        let (marks, tiles) = self.sync_counted();
        if !messages.is_empty() || marks || tiles > 0 {
            debug_log::line(&format!(
                "[perf] UI busy {:.1} ms: {} MIDI message(s){}, {tiles} tile(s) drawn",
                started.elapsed().as_secs_f64() * 1000.0,
                messages.len(),
                if marks { ", marks" } else { "" }
            ));
        }
    }

    /// Brings the window up to date with the controller: marks, cursor, scroll, tiles, texts,
    /// and the clock timer.
    pub fn sync(&self) {
        self.sync_counted();
    }

    /// [`App::sync`], saying whether the marks changed and how many tiles were drawn.
    fn sync_counted(&self) -> (bool, usize) {
        let changes = self.controller.borrow_mut().take_changes();
        self.sync_cursor();
        if changes.scroll {
            self.scroll_cursor_into_view();
        }
        if changes.marks || changes.scroll {
            self.sync_marks();
        }
        let tiles = self.refresh_tiles();
        let v = self.controller.borrow().view();
        let title = if self.ui.get_library_visible() { "Library — Piano Practice".to_string() } else { v.title };
        self.ui.set_window_title(title.into());
        self.ui.set_start_label(v.start_label.into());
        self.ui.set_can_start(v.can_start);
        self.ui.set_can_navigate(v.can_navigate);
        self.ui.set_position_text(v.position.into());
        self.ui.set_state_text(v.state.into());
        self.ui.set_result_text(v.result.into());
        self.ui.set_result_wrong(v.result_is_wrong);
        self.schedule_clock();
        (changes.marks, tiles)
    }

    /// Hands the controller's marks near the viewport to the window, changing only the rows that
    /// differ (they change at the end). The green notes of a whole piece add up, and each costs
    /// the software renderer about 65 µs a frame (headless, i9-9900K), hence near the viewport only.
    fn sync_marks(&self) {
        let (top, height) = self.view();
        let marks: Vec<MarkData> = {
            let c = self.controller.borrow();
            let pages = self.pages.borrow();
            let Some(p) = pages.as_ref() else { return };
            c.marks()
                .iter()
                .filter_map(|m| {
                    let r = p.document_rect(m.page, m.rect)?;
                    if r.y + r.height < top - height || r.y > top + 2.0 * height {
                        return None;
                    }
                    let color = match m.kind {
                        MarkKind::Green => slint::Color::from_rgb_u8(0x22, 0xc5, 0x5e),
                        // #ef4444 at 0.85, as the TS overlay
                        MarkKind::Wrong => slint::Color::from_argb_u8(217, 0xef, 0x44, 0x44),
                    };
                    Some(MarkData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32, color })
                })
                .collect()
        };
        let model = &self.mark_model;
        let same = (0..model.row_count().min(marks.len()))
            .take_while(|&i| model.row_data(i).is_some_and(|m| m == marks[i]))
            .count();
        while model.row_count() > marks.len().max(same) {
            model.remove(model.row_count() - 1);
        }
        for (i, m) in marks.into_iter().enumerate().skip(same) {
            if i < model.row_count() {
                model.set_row_data(i, m);
            } else {
                model.push(m);
            }
        }
    }

    fn schedule_clock(&self) {
        let Some(due) = self.controller.borrow().next_timer_in() else {
            self.clock_timer.stop();
            return;
        };
        let w = self.me.clone();
        self.clock_timer.start(TimerMode::SingleShot, due, move || {
            if let Some(app) = w.upgrade() {
                app.pump();
            }
        });
    }

    fn view(&self) -> (f64, f64) {
        (-self.ui.get_viewport_y() as f64, self.ui.get_visible_height() as f64)
    }

    fn sync_layout(&self) {
        let c = self.controller.borrow();
        let pages = self.pages.borrow();
        let (Some(l), Some(p)) = (c.loaded.as_ref(), pages.as_ref()) else { return };
        let (width, height) = p.content_size();
        self.ui.set_content_width(width as f32);
        self.ui.set_content_height(height as f32);
        let rects: Vec<PageData> = p
            .page_rects(l.score())
            .iter()
            .map(|r| PageData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32 })
            .collect();
        self.page_model.set_vec(rects);
        self.tile_model.set_vec((0..p.tiles().len()).map(|i| tile_data(p, i)).collect::<Vec<_>>());
        drop((c, pages));
        self.sync_marks();
    }

    fn cursor_rect(&self) -> Option<pauta::score::Rect> {
        let c = self.controller.borrow();
        let pages = self.pages.borrow();
        pages.as_ref()?.cursor_rect(c.loaded.as_ref()?.score())
    }

    fn sync_cursor(&self) {
        let rect = self.cursor_rect();
        self.ui.set_cursor_visible(rect.is_some());
        if let Some(r) = rect {
            self.ui.set_cursor_x(r.x as f32);
            self.ui.set_cursor_y(r.y as f32);
            self.ui.set_cursor_width(r.width as f32);
            self.ui.set_cursor_height(r.height as f32);
        }
    }

    pub fn scroll_cursor_into_view(&self) {
        let (top, height) = self.view();
        let Some(cursor) = self.cursor_rect() else { return };
        let content = self.pages.borrow().as_ref().map_or(0.0, |p| p.content_size().1);
        if let Some(target) = scroll_target(top, height, content, cursor.y) {
            self.ui.set_viewport_y(-target as f32);
        }
    }

    /// Draws the tiles the viewport needs and hands changed images to the window. Returns how
    /// many tiles were drawn.
    pub fn refresh_tiles(&self) -> usize {
        let (top, height) = self.view();
        let mut c = self.controller.borrow_mut();
        let mut pages = self.pages.borrow_mut();
        let (Some(l), Some(p)) = (c.loaded.as_mut(), pages.as_mut()) else { return 0 };
        let changed = match p.ensure_tiles(l.score_mut(), top, height) {
            Ok(changed) => changed,
            Err(e) => {
                debug_log::line(&format!("[app] Error: drawing failed: {e}"));
                return 0;
            }
        };
        let mut drawn = 0;
        for i in changed {
            if i < self.tile_model.row_count() {
                drawn += usize::from(p.tiles()[i].image.is_some());
                self.tile_model.set_row_data(i, tile_data(p, i));
            }
        }
        drawn
    }

    fn geometry_changed(&self) {
        let scale = self.ui.get_scale_factor() as f64;
        let rescaled = {
            let c = self.controller.borrow();
            let mut pages = self.pages.borrow_mut();
            match (c.loaded.as_ref(), pages.as_mut()) {
                (Some(l), Some(p)) => p.set_scale(l.score(), scale),
                _ => false,
            }
        };
        if rescaled {
            self.sync_layout();
            self.refresh_tiles();
        }
        let w = self.me.clone();
        self.resize.start(TimerMode::SingleShot, RESIZE_DEBOUNCE, move || {
            if let Some(app) = w.upgrade() {
                app.relayout();
            }
        });
    }

    /// Lays the score out again for the viewport's width, if it changed.
    pub fn relayout(&self) {
        let width = container_width_for(self.ui.get_visible_width() as f64);
        let unchanged = self
            .controller
            .borrow()
            .loaded
            .as_ref()
            .is_none_or(|l| (l.score().page_size(0).map_or(0.0, |s| s.0) - width).abs() < 0.5);
        if unchanged {
            return;
        }
        let result = self.controller.borrow_mut().relayout(width);
        if let Err(e) = result {
            debug_log::line(&format!("[app] Error: layout failed: {e}"));
            return;
        }
        {
            let c = self.controller.borrow();
            if let (Some(l), Some(p)) = (c.loaded.as_ref(), self.pages.borrow_mut().as_mut()) {
                p.layout(l.score());
            }
        }
        self.sync_layout();
        self.sync_cursor();
        self.scroll_cursor_into_view();
        self.refresh_tiles();
    }
}

fn tile_data(p: &PageTiles, i: usize) -> TileData {
    let r = p.tile_rect(i);
    let image = p.tiles()[i].image.clone().map(Image::from_rgba8).unwrap_or_default();
    TileData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32, image }
}
