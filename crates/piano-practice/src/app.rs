//! The Slint window: the main menu (the start screen), the piece library, the practice view
//! (a toolbar of big touch targets, the score pages from pauta-viewer's [`PageTiles`] with the
//! cursor, the marks and the loop band, and a status line) and the note-recognition screen;
//! wired to the [`Controller`] and the [`Library`].
//!
//! Made for a portrait touchscreen on the piano (1080 x 1920, light theme, text at least 20 px,
//! touch targets at least 80 px tall) but laid out for any size: the score is laid out again for
//! the window's width after resizing settles, as in pauta-viewer. The icons are simple paths drawn
//! for this app (no icon set, so no licence to carry).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use pauta_viewer::pages::{PageTiles, container_width_for};
use slint::{Image, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::controller::{Action, Controller, LoopChoice};
use crate::debug_log;
use crate::library::{Imported, Library, Piece};
use crate::midi::{MidiManager, MidiSink, MidirBackend};
use crate::pauta_score_adapter::MarkKind;
use crate::progress::{PieceStats, Progress, piece_key, when_label};
use crate::run::{RunOutcome, format_ms};

slint::slint! {
    #[edition = "1.19"]
    import { ScrollView, LineEdit, ListView } from "std-widgets.slint";

    export enum Screen { menu, library, practice, letters }

    export struct PageData { x: length, y: length, width: length, height: length }
    export struct TileData { x: length, y: length, width: length, height: length, image: image }
    export struct MarkData { x: length, y: length, width: length, height: length, color: color }
    export struct BandData { x: length, y: length, width: length, height: length }
    export struct PieceData { title: string, composer: string, last: string, runs: string, best: string }

    global Theme {
        out property <color> page-bg: #f4f4f5;
        out property <color> surface: #ffffff;
        out property <color> pressed: #f1f5f9;
        out property <color> border: #e4e4e7;
        out property <color> border-strong: #d4d4d8;
        out property <color> text: #18181b;
        out property <color> muted: #71717a;
        out property <color> faint: #a1a1aa;
        out property <color> accent: rgb(37, 99, 235);
        out property <color> accent-soft: #eff6ff;
        out property <color> accent-pressed: #dbeafe;
        out property <color> green: #16a34a;
        out property <color> green-pressed: #15803d;
        out property <color> red: #dc2626;
        out property <color> red-pressed: #b91c1c;
        out property <length> radius: 12px;
        out property <length> touch: 88px;
    }

    // 24 x 24 stroked paths, drawn for this app
    global Icons {
        out property <string> back: "M15 5 L8 12 L15 19";
        out property <string> next: "M9 5 L16 12 L9 19";
        out property <string> play: "M7 4 L20 12 L7 20 Z";
        out property <string> stop: "M6 6 L18 6 L18 18 L6 18 Z";
        out property <string> first: "M6 5 L6 19 M18 5 L11 12 L18 19";
        out property <string> loop: "M4 12 L4 9 Q4 6 7 6 L19 6 M16 3 L19 6 L16 9 M20 12 L20 15 Q20 18 17 18 L5 18 M8 21 L5 18 L8 15";
        out property <string> import: "M12 4 L12 15 M7 10 L12 15 L17 10 M5 20 L19 20";
        out property <string> piece: "M9 18 L9 5 L19 3 L19 16 M9 18 Q9 21 6 21 Q3 21 3 18 Q3 15 6 15 Q9 15 9 18 M19 16 Q19 19 16 19 Q13 19 13 16 Q13 13 16 13 Q19 13 19 16";
        out property <string> keys: "M3 4 L21 4 L21 20 L3 20 Z M9 13 L9 20 M15 13 L15 20 M7 4 L7 13 L11 13 L11 4 M13 4 L13 13 L17 13 L17 4";
        out property <string> chord: "M15 4 L15 17 M15 17 Q15 20 12 20 Q9 20 9 17.5 Q9 15 12 15 Q15 15 15 17 M15 11 Q15 13.5 12 13.5 Q9 13.5 9 11 Q9 8.5 12 8.5 Q15 8.5 15 11";
        out property <string> eye: "M2 12 Q12 2 22 12 Q12 22 2 12 Z M12 9 Q15 9 15 12 Q15 15 12 15 Q9 15 9 12 Q9 9 12 9";
        out property <string> quit: "M12 3 L12 12 M7 6 Q3 9 4 14 Q6 20 12 20 Q18 20 20 14 Q21 9 17 6";
        out property <string> trash: "M4 7 L20 7 M9 7 L9 4 L15 4 L15 7 M6 7 L7 20 L17 20 L18 7";
        out property <string> refresh: "M20 12 Q20 20 12 20 Q4 20 4 12 Q4 4 12 4 Q16 4 19 8 M19 3 L19 8 L14 8";
    }

    component Icon inherits Path {
        in property <color> color;
        in property <bool> filled;
        width: 34px;
        height: 34px;
        viewbox-width: 24;
        viewbox-height: 24;
        stroke: root.filled ? transparent : root.color;
        stroke-width: 2.5px;
        stroke-line-cap: round;
        fill: root.filled ? root.color : transparent;
    }

    // An outlined button with an icon and a short label; `primary` is the green filled Start,
    // `accent` the blue-tinted state of a toggle, `danger` a red filled confirm.
    component Button inherits Rectangle {
        in property <string> text;
        in property <string> icon;
        in property <bool> icon-filled;
        in property <bool> enabled: true;
        in property <bool> primary;
        in property <bool> accent;
        in property <bool> danger;
        callback clicked();
        property <bool> filled: root.primary || root.danger;
        property <color> fg: !root.enabled ? Theme.faint
            : root.filled ? #ffffff
            : root.accent ? Theme.accent
            : Theme.text;
        min-height: Theme.touch;
        min-width: Theme.touch;
        horizontal-stretch: 1;
        border-radius: Theme.radius;
        border-width: root.filled && root.enabled ? 0px : 1px;
        border-color: root.accent ? Theme.accent : Theme.border-strong;
        background: !root.enabled ? Theme.page-bg
            : root.primary ? (touch.pressed ? Theme.green-pressed : Theme.green)
            : root.danger ? (touch.pressed ? Theme.red-pressed : Theme.red)
            : root.accent ? (touch.pressed ? Theme.accent-pressed : Theme.accent-soft)
            : (touch.pressed ? Theme.pressed : Theme.surface);
        touch := TouchArea {
            enabled: root.enabled;
            clicked => { root.clicked(); }
        }
        HorizontalLayout {
            alignment: center;
            spacing: 12px;
            padding-left: 14px;
            padding-right: 14px;
            if root.icon != "": VerticalLayout {
                alignment: center;
                Icon { commands: root.icon; color: root.fg; filled: root.icon-filled; }
            }
            if root.text != "": Text {
                text: root.text;
                color: root.fg;
                font-size: 28px;
                font-weight: 600;
                vertical-alignment: center;
                overflow: elide;
            }
        }
    }

    // A bar across the top of a screen: back on the left, a title, one action on the right.
    component Header inherits Rectangle {
        in property <string> title;
        in property <string> back-text;
        in property <string> action-text;
        in property <string> action-icon;
        callback back-clicked();
        callback action-clicked();
        background: Theme.surface;
        height: Theme.touch + 24px;
        Rectangle { y: parent.height - 1px; height: 1px; background: Theme.border; }
        HorizontalLayout {
            padding: 12px;
            spacing: 16px;
            Button {
                text: root.back-text;
                icon: Icons.back;
                horizontal-stretch: 0;
                min-width: root.back-text == "" ? Theme.touch : 180px;
                clicked => { root.back-clicked(); }
            }
            Text {
                text: root.title;
                color: Theme.text;
                font-size: 36px;
                font-weight: 700;
                vertical-alignment: center;
                horizontal-stretch: 1;
                overflow: elide;
            }
            if root.action-text != "": Button {
                text: root.action-text;
                icon: root.action-icon;
                horizontal-stretch: 0;
                min-width: 200px;
                clicked => { root.action-clicked(); }
            }
        }
    }

    component MenuCard inherits Rectangle {
        in property <string> title;
        in property <string> subtitle;
        in property <string> icon;
        in property <bool> enabled: true;
        in property <bool> highlight;
        callback clicked();
        height: 184px;
        border-radius: 16px;
        background: touch.pressed ? Theme.pressed : Theme.surface;
        border-width: root.highlight ? 3px : 1px;
        border-color: root.highlight ? Theme.accent : Theme.border;
        opacity: root.enabled ? 1.0 : 0.5;
        touch := TouchArea {
            enabled: root.enabled;
            clicked => { root.clicked(); }
        }
        HorizontalLayout {
            padding: 32px;
            spacing: 32px;
            Rectangle {
                width: 120px;
                border-radius: 14px;
                background: root.highlight ? Theme.accent-soft : Theme.page-bg;
                Icon {
                    commands: root.icon;
                    color: root.highlight ? Theme.accent : Theme.muted;
                    width: 60px;
                    height: 60px;
                }
            }
            VerticalLayout {
                alignment: center;
                spacing: 10px;
                Text { text: root.title; color: Theme.text; font-size: 38px; font-weight: 700; overflow: elide; }
                Text { text: root.subtitle; color: Theme.muted; font-size: 28px; overflow: elide; }
            }
        }
    }

    // A piece in the library: tap opens it, holding it asks to remove it.
    component PieceRow inherits Rectangle {
        in property <string> title;
        in property <string> composer;
        in property <string> last;
        in property <string> runs;
        in property <string> best;
        callback clicked();
        callback held();
        property <bool> held-fired;
        border-radius: Theme.radius;
        border-width: 1px;
        border-color: Theme.border;
        background: touch.pressed ? Theme.pressed : Theme.surface;
        touch := TouchArea {
            pointer-event(event) => {
                if event.kind == PointerEventKind.down {
                    root.held-fired = false;
                }
            }
            clicked => {
                if !root.held-fired {
                    root.clicked();
                }
            }
        }
        Timer {
            interval: 600ms;
            running: touch.pressed && !root.held-fired;
            triggered => {
                root.held-fired = true;
                root.held();
            }
        }
        HorizontalLayout {
            padding-left: 28px;
            padding-right: 20px;
            spacing: 16px;
            VerticalLayout {
                alignment: center;
                horizontal-stretch: 1;
                spacing: 6px;
                Text { text: root.title; color: Theme.text; font-size: 32px; font-weight: 600; overflow: elide; }
                Text {
                    text: root.composer != "" && root.last != "" ? root.composer + "  ·  " + root.last
                        : root.composer + root.last;
                    color: Theme.muted;
                    font-size: 26px;
                    overflow: elide;
                }
            }
            if root.runs != "": VerticalLayout {
                alignment: center;
                spacing: 6px;
                Text { text: root.runs; color: Theme.text; font-size: 26px; horizontal-alignment: right; }
                if root.best != "": Text { text: root.best; color: Theme.muted; font-size: 22px; horizontal-alignment: right; }
            }
            VerticalLayout {
                alignment: center;
                Icon { commands: Icons.next; color: Theme.faint; }
            }
        }
    }

    component StatusText inherits Text {
        color: Theme.muted;
        font-size: 24px;
        vertical-alignment: center;
        overflow: elide;
    }

    export component MainWindow inherits Window {
        title: root.window-title;
        preferred-width: 1080px;
        preferred-height: 1920px;
        min-width: 360px;
        min-height: 480px;
        background: Theme.page-bg;
        no-frame: root.frameless;
        forward-focus: keys;

        in property <bool> frameless;
        in property <string> window-title: "Piano practice";
        in-out property <Screen> screen: Screen.menu;
        in property <[PageData]> pages;
        in property <[TileData]> tiles;
        in property <[MarkData]> marks;
        in property <[BandData]> bands;
        in property <[BandData]> greys;
        in property <string> loop-hint;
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
        in property <bool> loop-active;
        in property <bool> choosing-loop;
        in property <string> midi-text;
        in property <bool> midi-connected;
        in property <string> position-text;
        in property <string> state-text;
        in property <string> timer-text;
        in property <bool> timer-ahead;
        in property <string> result-text;
        in property <bool> result-wrong;
        in property <string> library-count;
        in property <[PieceData]> pieces;
        in property <string> library-message;
        in property <bool> library-message-wrong;
        in-out property <bool> confirm-visible;
        in-out property <int> remove-index;
        in property <int> first-measure;
        in property <int> last-measure;
        in-out property <bool> goto-visible;
        in property <string> letter;
        in property <bool> letter-green;
        in property <string> letter-progress;
        in property <string> letter-feedback;
        in property <bool> letter-feedback-wrong;
        in property <string> letter-stats;
        in property <string> letter-status;
        in-out property <length> viewport-y <=> view.content-y;
        out property <length> visible-width: view.visible-width;
        out property <length> visible-height: view.visible-height;
        out property <float> scale-factor: 1px / 1phx;

        callback practice-clicked();
        callback letters-clicked();
        callback quit-clicked();
        callback menu-clicked();
        callback library-clicked();
        callback import-clicked();
        callback piece-clicked(int);
        callback remove-confirmed(int);
        callback start-clicked();
        callback to-start-clicked();
        callback previous-measure-clicked();
        callback next-measure-clicked();
        callback loop-clicked();
        callback score-tapped(length, length);
        callback score-pressed(length, length);
        callback score-dragged(length, length);
        callback letters-again-clicked();
        callback key(string, bool) -> bool;
        callback goto-accepted(string);
        callback viewport-changed();
        callback geometry-changed();

        public function refocus() { keys.focus(); }

        changed visible-width => { root.geometry-changed(); }
        changed scale-factor => { root.geometry-changed(); }

        // ---------------------------------------------------------------- practice view
        VerticalLayout {
            Rectangle {
                background: Theme.surface;
                Rectangle { y: parent.height - 1px; height: 1px; background: Theme.border; }
                HorizontalLayout {
                    padding: 12px;
                    spacing: 12px;
                    Button {
                        icon: Icons.back;
                        horizontal-stretch: 0;
                        clicked => { root.library-clicked(); }
                    }
                    Button {
                        text: root.start-label;
                        icon: root.start-label == "Stop" ? Icons.stop : Icons.play;
                        icon-filled: true;
                        primary: root.start-label != "Stop";
                        enabled: root.can-start;
                        horizontal-stretch: 1.4;
                        clicked => { root.start-clicked(); }
                    }
                    Button {
                        icon: Icons.first;
                        enabled: root.can-navigate;
                        horizontal-stretch: 0;
                        clicked => { root.to-start-clicked(); }
                    }
                    Button {
                        text: "Bar";
                        icon: Icons.back;
                        enabled: root.can-navigate;
                        clicked => { root.previous-measure-clicked(); }
                    }
                    Button {
                        text: "Bar";
                        icon: Icons.next;
                        enabled: root.can-navigate;
                        clicked => { root.next-measure-clicked(); }
                    }
                    Button {
                        text: root.choosing-loop ? "Cancel" : "Loop";
                        icon: Icons.loop;
                        accent: root.loop-active;
                        enabled: root.can-navigate;
                        clicked => { root.loop-clicked(); }
                    }
                }
            }
            keys := FocusScope {
                key-pressed(event) => {
                    return root.key(event.text, event.modifiers.control) ? EventResult.accept : EventResult.reject;
                }
                Rectangle {
                    background: Theme.page-bg;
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
                            border-width: 1px;
                            border-color: Theme.border;
                        }
                        for tile in root.tiles: Image {
                            x: view.left + tile.x;
                            y: tile.y;
                            width: tile.width;
                            height: tile.height;
                            source: tile.image;
                            image-fit: fill;
                        }
                        // the looped bars: a light accent band (the tiles are opaque, so it lies over them)
                        for band in root.bands: Rectangle {
                            x: view.left + band.x;
                            y: band.y;
                            width: band.width;
                            height: band.height;
                            border-radius: 8px;
                            background: rgba(37, 99, 235, 0.11);
                        }
                        // choosing or playing a loop: the bars outside it greyed out
                        for grey in root.greys: Rectangle {
                            x: view.left + grey.x;
                            y: grey.y;
                            width: grey.width;
                            height: grey.height;
                            background: rgba(255, 255, 255, 0.7);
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
                        // a tap on a bar: the cursor goes there, or it is a loop's first or last
                        // bar; a drag still scrolls (the ScrollView holds a press back until it
                        // knows which)
                        TouchArea {
                            x: 0px;
                            y: 0px;
                            width: view.content-width;
                            height: max(root.content-height, view.visible-height);
                            pointer-event(event) => {
                                if event.kind == PointerEventKind.down {
                                    root.score-pressed(self.mouse-x - view.left, self.mouse-y);
                                }
                            }
                            // a finger held still for a moment before moving (a quick swipe scrolls)
                            moved => { root.score-dragged(self.mouse-x - view.left, self.mouse-y); }
                            clicked => { root.score-tapped(self.mouse-x - view.left, self.mouse-y); }
                        }
                    }
                    if root.loop-hint != "": Rectangle {
                        x: 16px;
                        y: 16px;
                        width: parent.width - 32px;
                        height: hint.preferred-height + 36px;
                        border-radius: Theme.radius;
                        background: Theme.accent;
                        drop-shadow-blur: 14px;
                        drop-shadow-color: #00000040;
                        hint := Text {
                            x: 24px;
                            width: parent.width - 48px;
                            text: root.loop-hint;
                            color: white;
                            font-size: 27px;
                            font-weight: 600;
                            wrap: word-wrap;
                            horizontal-alignment: center;
                            vertical-alignment: center;
                        }
                    }
                }
            }
            Rectangle {
                background: Theme.surface;
                Rectangle { height: 1px; y: 0px; background: Theme.border; }
                VerticalLayout {
                    padding-left: 20px;
                    padding-right: 20px;
                    padding-top: 10px;
                    padding-bottom: 10px;
                    spacing: 4px;
                    HorizontalLayout {
                        spacing: 20px;
                        StatusText {
                            text: root.state-text;
                            color: root.loop-active ? Theme.accent : Theme.text;
                            font-weight: root.loop-active ? 600 : 400;
                            horizontal-stretch: 2;
                        }
                        StatusText {
                            text: root.result-text;
                            color: root.result-wrong ? Theme.red : Theme.green;
                            font-weight: 600;
                            horizontal-alignment: right;
                            horizontal-stretch: 1;
                        }
                    }
                    HorizontalLayout {
                        spacing: 20px;
                        StatusText { text: root.position-text; horizontal-stretch: 1; }
                        StatusText {
                            text: root.timer-text;
                            color: root.timer-ahead ? Theme.green : Theme.text;
                            font-weight: 600;
                            horizontal-alignment: center;
                            horizontal-stretch: 1;
                        }
                        StatusText { text: root.midi-text; horizontal-alignment: right; horizontal-stretch: 1; }
                    }
                }
            }
        }

        if root.goto-visible: Rectangle {
            background: #00000066;
            TouchArea {
                clicked => {
                    root.goto-visible = false;
                    root.refocus();
                }
            }
            Rectangle {
                width: min(520px, parent.width - 32px);
                height: 200px;
                border-radius: Theme.radius;
                background: Theme.surface;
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
                        padding: 24px;
                        spacing: 16px;
                        Text {
                            text: "Go to bar (" + root.first-measure + "–" + root.last-measure + ")";
                            color: Theme.text;
                            font-size: 26px;
                        }
                        input := LineEdit {
                            font-size: 28px;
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

        // ---------------------------------------------------------------- library
        if root.screen == Screen.library: Rectangle {
            background: Theme.page-bg;
            // the practice view underneath gets no taps
            TouchArea {}
            VerticalLayout {
                Header {
                    title: "Library";
                    back-text: "Menu";
                    action-text: "Import";
                    action-icon: Icons.import;
                    back-clicked => { root.menu-clicked(); }
                    action-clicked => { root.import-clicked(); }
                }
                Rectangle {
                    vertical-stretch: 1;
                    if root.pieces.length == 0: Text {
                        x: 40px;
                        width: parent.width - 80px;
                        text: "No pieces yet. Tap Import to add MusicXML files.";
                        color: Theme.muted;
                        font-size: 28px;
                        horizontal-alignment: center;
                        vertical-alignment: center;
                        wrap: word-wrap;
                    }
                    ListView {
                        for piece[i] in root.pieces: Rectangle {
                            height: 140px;
                            PieceRow {
                                x: 20px;
                                y: 16px;
                                width: parent.width - 40px;
                                height: 124px;
                                title: piece.title;
                                composer: piece.composer;
                                last: piece.last;
                                runs: piece.runs;
                                best: piece.best;
                                clicked => { root.piece-clicked(i); }
                                held => {
                                    root.remove-index = i;
                                    root.confirm-visible = true;
                                }
                            }
                        }
                    }
                }
                Rectangle {
                    background: Theme.surface;
                    height: 72px;
                    Rectangle { height: 1px; y: 0px; background: Theme.border; }
                    StatusText {
                        x: 20px;
                        width: parent.width - 40px;
                        text: root.library-message != "" ? root.library-message : "Hold a piece to remove it";
                        color: root.library-message-wrong ? Theme.red : Theme.muted;
                    }
                }
            }
        }

        if root.screen == Screen.library && root.confirm-visible: Rectangle {
            background: #00000066;
            TouchArea {
                clicked => { root.confirm-visible = false; }
            }
            Rectangle {
                width: min(760px, parent.width - 48px);
                height: 320px;
                border-radius: 16px;
                background: Theme.surface;
                TouchArea {}
                VerticalLayout {
                    padding: 36px;
                    spacing: 28px;
                    Text {
                        text: "Remove “" + root.pieces[root.remove-index].title + "” from the library?";
                        color: Theme.text;
                        font-size: 32px;
                        font-weight: 600;
                        wrap: word-wrap;
                        vertical-stretch: 1;
                    }
                    HorizontalLayout {
                        spacing: 20px;
                        Button {
                            text: "Cancel";
                            clicked => { root.confirm-visible = false; }
                        }
                        Button {
                            text: "Remove";
                            icon: Icons.trash;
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

        // ---------------------------------------------------------------- note recognition
        if root.screen == Screen.letters: Rectangle {
            background: Theme.page-bg;
            TouchArea {}
            VerticalLayout {
                Header {
                    title: "Note recognition";
                    back-text: "Menu";
                    back-clicked => { root.menu-clicked(); }
                }
                VerticalLayout {
                    vertical-stretch: 1;
                    padding: 40px;
                    spacing: 24px;
                    alignment: center;
                    Text {
                        text: "Play this note on the piano";
                        color: Theme.muted;
                        font-size: 30px;
                        horizontal-alignment: center;
                    }
                    Rectangle {
                        height: 600px;
                        border-radius: 24px;
                        border-width: 1px;
                        border-color: Theme.border;
                        background: Theme.surface;
                        Text {
                            text: root.letter;
                            color: root.letter-green ? Theme.green : Theme.text;
                            font-size: 400px;
                            font-weight: 700;
                            horizontal-alignment: center;
                            vertical-alignment: center;
                        }
                    }
                    Text {
                        text: root.letter-progress;
                        color: Theme.text;
                        font-size: 36px;
                        font-weight: 600;
                        horizontal-alignment: center;
                    }
                    Text {
                        text: root.letter-feedback;
                        color: root.letter-feedback-wrong ? Theme.red : Theme.green;
                        font-size: 40px;
                        font-weight: 600;
                        horizontal-alignment: center;
                        min-height: 56px;
                    }
                    Text {
                        text: root.letter-stats;
                        color: Theme.muted;
                        font-size: 28px;
                        horizontal-alignment: center;
                    }
                    HorizontalLayout {
                        alignment: center;
                        Button {
                            text: "New round";
                            icon: Icons.refresh;
                            horizontal-stretch: 0;
                            min-width: 360px;
                            clicked => { root.letters-again-clicked(); }
                        }
                    }
                }
                Rectangle {
                    background: Theme.surface;
                    height: 72px;
                    Rectangle { height: 1px; y: 0px; background: Theme.border; }
                    HorizontalLayout {
                        padding-left: 20px;
                        padding-right: 20px;
                        StatusText { text: root.letter-status; horizontal-stretch: 1; }
                        StatusText { text: root.midi-text; horizontal-alignment: right; horizontal-stretch: 1; }
                    }
                }
            }
        }

        // ---------------------------------------------------------------- main menu
        if root.screen == Screen.menu: Rectangle {
            background: Theme.page-bg;
            TouchArea {}
            VerticalLayout {
                padding: 48px;
                padding-top: 96px;
                spacing: 28px;
                VerticalLayout {
                    spacing: 12px;
                    padding-bottom: 36px;
                    Text { text: "Piano practice"; color: Theme.text; font-size: 64px; font-weight: 700; }
                    HorizontalLayout {
                        spacing: 14px;
                        alignment: start;
                        VerticalLayout {
                            alignment: center;
                            Rectangle {
                                width: 16px;
                                height: 16px;
                                border-radius: 8px;
                                background: root.midi-connected ? Theme.green : Theme.faint;
                            }
                        }
                        Text { text: root.midi-text; color: Theme.muted; font-size: 28px; }
                    }
                }
                MenuCard {
                    title: "Practice a piece";
                    subtitle: root.library-count;
                    icon: Icons.piece;
                    highlight: true;
                    clicked => { root.practice-clicked(); }
                }
                MenuCard {
                    title: "Note recognition";
                    subtitle: "Name the note";
                    icon: Icons.keys;
                    clicked => { root.letters-clicked(); }
                }
                MenuCard {
                    title: "Chord training";
                    subtitle: "Coming soon";
                    icon: Icons.chord;
                    enabled: false;
                }
                MenuCard {
                    title: "Sight-reading";
                    subtitle: "Coming soon";
                    icon: Icons.eye;
                    enabled: false;
                }
                Rectangle { vertical-stretch: 1; }
                HorizontalLayout {
                    alignment: center;
                    Button {
                        text: "Quit";
                        icon: Icons.quit;
                        horizontal-stretch: 0;
                        min-width: 300px;
                        clicked => { root.quit-clicked(); }
                    }
                }
            }
        }
    }
}

const RESIZE_DEBOUNCE: Duration = Duration::from_millis(250);
const MIDI_POLL: Duration = Duration::from_secs(1);
/// Space around the looped bars' staves in the band, page px.
const BAND_MARGIN: f64 = 14.0;
/// A press this long on a loop's first bar loops that bar alone. The ScrollView hands the press
/// on 100 ms after the finger lands, so this is about half a second of holding.
const HOLD: Duration = Duration::from_millis(400);
/// Room left above the cursor's line when the page turns, for notes above the staves, px.
const ABOVE_LINE: f64 = 100.0;
/// Room wanted below the next line's staves before it counts as shown, px.
const BELOW_LINE: f64 = 40.0;

/// Where to scroll as the cursor moves (document px), or `None` to stay: when the next line is
/// not wholly in view, the cursor's line goes to the top, so the line being played stays shown
/// while the next comes in; when the cursor is out of view, its line goes to the top too.
fn page_turn(top: f64, height: f64, content: f64, line_top: f64, line_bottom: f64, next_bottom: Option<f64>) -> Option<f64> {
    let target = (line_top - ABOVE_LINE).min(content - height).max(0.0);
    let out_of_view = line_top < top || line_bottom > top + height;
    let next_hidden = next_bottom.is_some_and(|b| b + BELOW_LINE > top + height);
    if out_of_view && (target - top).abs() >= 1.0 || next_hidden && target > top + 1.0 {
        Some(target)
    } else {
        None
    }
}

/// The window, the controller behind it, and the page images.
pub struct App {
    me: Weak<App>,
    pub ui: MainWindow,
    pub controller: RefCell<Controller>,
    pages: RefCell<Option<PageTiles>>,
    page_model: Rc<VecModel<PageData>>,
    tile_model: Rc<VecModel<TileData>>,
    mark_model: Rc<VecModel<MarkData>>,
    band_model: Rc<VecModel<BandData>>,
    grey_model: Rc<VecModel<BandData>>,
    /// The bar a finger went down on, and whether it has dragged off it since.
    press_bar: Cell<Option<usize>>,
    pressed_at: Cell<Option<Instant>>,
    dragged: Cell<bool>,
    library: Library,
    progress: RefCell<Progress>,
    pieces: RefCell<Vec<Piece>>,
    piece_model: Rc<VecModel<PieceData>>,
    /// The progress key of the piece open from the library (none for a file opened directly).
    open_key: RefCell<Option<String>>,
    sink: MidiSink,
    midi: RefCell<Option<MidiManager<MidirBackend>>>,
    resize: Timer,
    clock_timer: Timer,
    midi_timer: Timer,
    /// Moves the practice timer on.
    tick_timer: Timer,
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
    /// starts on the main menu.
    pub fn new(ui: MainWindow, controller: Controller, sink: MidiSink, library: Library) -> Rc<App> {
        let progress = Progress::load(library.progress_file());
        let app = Rc::new_cyclic(|me| App {
            me: me.clone(),
            ui,
            controller: RefCell::new(controller),
            pages: RefCell::new(None),
            page_model: Rc::new(VecModel::default()),
            tile_model: Rc::new(VecModel::default()),
            mark_model: Rc::new(VecModel::default()),
            band_model: Rc::new(VecModel::default()),
            grey_model: Rc::new(VecModel::default()),
            press_bar: Cell::new(None),
            pressed_at: Cell::new(None),
            dragged: Cell::new(false),
            library,
            progress: RefCell::new(progress),
            pieces: RefCell::new(Vec::new()),
            piece_model: Rc::new(VecModel::default()),
            open_key: RefCell::new(None),
            sink,
            midi: RefCell::new(None),
            resize: Timer::default(),
            clock_timer: Timer::default(),
            midi_timer: Timer::default(),
            tick_timer: Timer::default(),
        });
        CURRENT.with(|c| *c.borrow_mut() = app.me.clone());
        app.ui.set_pages(ModelRc::from(app.page_model.clone()));
        app.ui.set_tiles(ModelRc::from(app.tile_model.clone()));
        app.ui.set_marks(ModelRc::from(app.mark_model.clone()));
        app.ui.set_bands(ModelRc::from(app.band_model.clone()));
        app.ui.set_greys(ModelRc::from(app.grey_model.clone()));
        app.ui.set_pieces(ModelRc::from(app.piece_model.clone()));
        app.ui.set_midi_text("No MIDI device".into());
        let w = app.me.clone();
        app.tick_timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
            if let Some(app) = w.upgrade() {
                app.sync_timer();
            }
        });

        let w = app.me.clone();
        app.ui.on_key(move |text: slint::SharedString, ctrl: bool| w.upgrade().is_some_and(|app| app.key(&text, ctrl)));
        let on = |f: fn(&App)| {
            let w = app.me.clone();
            move || {
                if let Some(app) = w.upgrade() {
                    f(&app);
                }
            }
        };
        app.ui.on_practice_clicked(on(App::show_library));
        app.ui.on_library_clicked(on(App::show_library));
        app.ui.on_menu_clicked(on(App::show_menu));
        app.ui.on_letters_clicked(on(App::show_letters));
        app.ui.on_letters_again_clicked(on(App::show_letters));
        app.ui.on_import_clicked(on(App::import_dialog));
        app.ui.on_quit_clicked(|| {
            debug_log::line("[app] Quit");
            let _ = slint::quit_event_loop();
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
        app.ui.on_to_start_clicked(wire(Action::ToStart));
        app.ui.on_previous_measure_clicked(wire(Action::PreviousMeasure));
        app.ui.on_next_measure_clicked(wire(Action::NextMeasure));
        app.ui.on_loop_clicked(wire(Action::Loop));
        let w = app.me.clone();
        app.ui.on_score_tapped(move |x, y| {
            if let Some(app) = w.upgrade() {
                app.tap_score(x as f64, y as f64);
            }
        });
        let w = app.me.clone();
        app.ui.on_score_pressed(move |x, y| {
            if let Some(app) = w.upgrade() {
                app.press_score(x as f64, y as f64);
            }
        });
        let w = app.me.clone();
        app.ui.on_score_dragged(move |x, y| {
            if let Some(app) = w.upgrade() {
                app.drag_score(x as f64, y as f64);
            }
        });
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
        self.ui.set_midi_connected(m.connected().is_some());
    }

    pub fn sink(&self) -> &MidiSink {
        &self.sink
    }

    pub fn screen(&self) -> Screen {
        self.ui.get_screen()
    }

    fn set_screen(&self, screen: Screen) {
        if screen != Screen::Letters {
            self.controller.borrow_mut().stop_letters();
        }
        self.ui.set_goto_visible(false);
        self.ui.set_confirm_visible(false);
        self.ui.set_screen(screen);
        self.sync();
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
                *self.open_key.borrow_mut() = if self.library.contains(path) { piece_key(path) } else { None };
                self.ui.set_viewport_y(0.0);
                self.sync_layout();
                self.set_screen(Screen::Practice);
                self.ui.invoke_refocus();
            }
            Err(e) => self.library_message(&format!("Could not open it: {e}"), true),
        }
        self.sync();
        loaded.is_ok()
    }

    // ------------------------------------------------------------------ menu and library

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn progress(&self) -> Progress {
        self.progress.borrow().clone()
    }

    /// The pieces listed, as the window shows them.
    pub fn pieces(&self) -> Vec<Piece> {
        self.pieces.borrow().clone()
    }

    /// Reads the library folder again: the most recently practised pieces first, then the rest
    /// by composer and title.
    pub fn refresh_library(&self) {
        let progress = self.progress.borrow();
        let mut rows: Vec<(Piece, PieceStats)> = self
            .library
            .pieces()
            .into_iter()
            .map(|p| {
                let stats = piece_key(&p.path).map(|k| progress.stats(&k)).unwrap_or_default();
                (p, stats)
            })
            .collect();
        rows.sort_by_key(|(_, s)| std::cmp::Reverse(s.last_practised));
        let now = chrono::Local::now();
        self.piece_model.set_vec(
            rows.iter()
                .map(|(p, s)| {
                    let when = s.last_practised.and_then(chrono::DateTime::from_timestamp_millis).map(|t| when_label(t.into(), now));
                    let last = match (when, s.last_bar) {
                        (Some(w), Some(b)) => format!("practised {w}, bar {b}"),
                        (Some(w), None) => format!("practised {w}"),
                        (None, Some(b)) => format!("last: bar {b}"),
                        (None, None) => String::new(),
                    };
                    let (runs, best) = match (s.full_runs, s.best_ms, s.furthest_pct) {
                        (n @ 1.., Some(ms), _) => {
                            (format!("played {n}×"), format!("best {} · {} wrong", format_ms(ms), s.best_wrong.unwrap_or(0)))
                        }
                        (_, _, Some(pct)) => (format!("got to {pct}%"), String::new()),
                        _ => (String::new(), String::new()),
                    };
                    PieceData {
                        title: p.title.as_str().into(),
                        composer: p.composer.as_str().into(),
                        last: last.into(),
                        runs: runs.into(),
                        best: best.into(),
                    }
                })
                .collect::<Vec<_>>(),
        );
        let pieces: Vec<Piece> = rows.into_iter().map(|(p, _)| p).collect();
        self.ui.set_library_count(format!("{} in your library", pieces.len()).into());
        *self.pieces.borrow_mut() = pieces;
    }

    fn library_message(&self, text: &str, wrong: bool) {
        self.ui.set_library_message(text.into());
        self.ui.set_library_message_wrong(wrong);
    }

    /// The main menu; practice stopped, note recognition left.
    pub fn show_menu(&self) {
        self.controller.borrow_mut().stop();
        self.refresh_library();
        self.set_screen(Screen::Menu);
    }

    /// The library, practice stopped.
    pub fn show_library(&self) {
        self.controller.borrow_mut().stop();
        self.refresh_library();
        self.library_message("", false);
        self.set_screen(Screen::Library);
    }

    /// The note-recognition screen with a new round.
    pub fn show_letters(&self) {
        self.controller.borrow_mut().start_letters(None);
        self.set_screen(Screen::Letters);
    }

    /// Opens a piece of the library at the last bar reached in it.
    pub fn open_piece(&self, index: usize) {
        let Some(piece) = self.pieces.borrow().get(index).cloned() else { return };
        debug_log::line(&format!("[app] Opening {} ({})", piece.title, piece.path.display()));
        // read before opening, which records the first bar until the jump below
        let key = piece_key(&piece.path);
        let last = key.as_deref().and_then(|k| self.progress.borrow().last_bar(k));
        if !self.open(&piece.path) {
            return;
        }
        if let Some(k) = &key
            && let Err(e) = self.progress.borrow_mut().set_last_practised(k, chrono::Utc::now().timestamp_millis())
        {
            debug_log::line(&format!("[app] Error: could not keep when the piece was practised: {e}"));
        }
        if let Some(bar) = last {
            debug_log::line(&format!("[app] Back at bar {bar}"));
            self.action(Action::GoToMeasure(bar));
        }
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

    // ------------------------------------------------------------------ practice

    pub fn action(&self, action: Action) {
        self.controller.borrow_mut().action(action);
        self.sync();
    }

    /// A tap on the score at (`x`, `y`) in the document (the pages' coordinates): see
    /// [`Action::TapBar`].
    pub fn tap_score(&self, x: f64, y: f64) {
        if self.dragged.replace(false) {
            // the end of a drag: while choosing, the loop is the bars shown
            let reach = self.controller.borrow().loaded.as_ref().and_then(|l| l.loop_reach);
            if let (Some(LoopChoice::Last(_)), Some(to)) = (self.loop_choice(), reach) {
                self.action(Action::TapBar(to));
            }
            return;
        }
        let Some(bar) = self.bar_under(x, y) else { return };
        let held = self.pressed_at.take().is_some_and(|at| at.elapsed() >= HOLD);
        self.action(Action::TapBar(bar));
        if held && self.press_bar.get() == Some(bar) && self.loop_choice() == Some(LoopChoice::Last(bar)) {
            // held on the first bar: the loop is that bar alone
            self.action(Action::TapBar(bar));
        }
    }

    /// A finger down on the score at (`x`, `y`) in the document.
    pub fn press_score(&self, x: f64, y: f64) {
        self.press_bar.set(self.bar_under(x, y));
        self.pressed_at.set(Some(Instant::now()));
        self.dragged.set(false);
    }

    /// A finger held on the score and moved to (`x`, `y`) (a quick swipe scrolls instead):
    /// while a loop is chosen, the bars from the one pressed to the one under the finger.
    pub fn drag_score(&self, x: f64, y: f64) {
        let Some(bar) = self.bar_under(x, y) else { return };
        if !self.dragged.get() {
            if self.press_bar.get() == Some(bar) {
                return;
            }
            self.dragged.set(true);
            if self.loop_choice() == Some(LoopChoice::First)
                && let Some(first) = self.press_bar.get()
            {
                self.action(Action::TapBar(first));
            }
        }
        let reach = self.controller.borrow().loaded.as_ref().and_then(|l| l.loop_reach);
        if matches!(self.loop_choice(), Some(LoopChoice::Last(_))) && reach != Some(bar) {
            self.action(Action::ReachBar(bar));
        }
    }

    /// The bar at (`x`, `y`) in the document, if any.
    fn bar_under(&self, x: f64, y: f64) -> Option<usize> {
        let c = self.controller.borrow();
        let pages = self.pages.borrow();
        let (Some(l), Some(p)) = (c.loaded.as_ref(), pages.as_ref()) else { return None };
        let rects = p.page_rects(l.score());
        let (page, r) = rects.iter().enumerate().find(|(_, r)| y >= r.y && y < r.y + r.height)?;
        l.bar_at(page, x - r.x, y - r.y)
    }

    /// Keys as in the TS app: j/k one position, J/K one measure, Ctrl+G go to (a measure here,
    /// a position in TS), plus Space start/stop. False when not bound or not practising.
    pub fn key(&self, text: &str, ctrl: bool) -> bool {
        if self.screen() != Screen::Practice {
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
    /// note recognition, the last bar reached, and the clock timer.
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
        self.sync_bands();
        let tiles = self.refresh_tiles();
        let c = self.controller.borrow();
        let v = c.view();
        let title = match self.screen() {
            Screen::Menu => "Piano practice".to_string(),
            Screen::Library => "Library — Piano practice".to_string(),
            Screen::Letters => "Note recognition — Piano practice".to_string(),
            Screen::Practice => v.title,
        };
        self.ui.set_window_title(title.into());
        self.ui.set_start_label(v.start_label.into());
        self.ui.set_can_start(v.can_start);
        self.ui.set_can_navigate(v.can_navigate);
        self.ui.set_position_text(v.position.into());
        self.ui.set_state_text(v.state.into());
        self.ui.set_result_text(v.result.into());
        self.ui.set_result_wrong(v.result_is_wrong);
        self.ui.set_loop_active(v.loop_active);
        self.ui.set_loop_hint(v.loop_hint.as_str().into());
        let choosing = c.loaded.as_ref().is_some_and(|l| l.loop_choice.is_some());
        self.ui.set_choosing_loop(choosing);
        if let Some(letters) = &c.letters {
            let v = &letters.view;
            self.ui.set_letter(v.letter.as_str().into());
            self.ui.set_letter_green(v.letter_green);
            self.ui.set_letter_progress(v.progress.as_str().into());
            self.ui.set_letter_feedback(v.feedback.as_str().into());
            self.ui.set_letter_feedback_wrong(v.feedback_wrong);
            self.ui.set_letter_stats(v.stats.as_str().into());
            self.ui.set_letter_status(v.status.as_str().into());
        }
        let bar = c.current_bar();
        drop(c);
        if let (Some(key), Some(bar)) = (self.open_key.borrow().as_deref(), bar)
            && let Err(e) = self.progress.borrow_mut().set_last_bar(key, bar)
        {
            debug_log::line(&format!("[app] Error: could not keep the last bar: {e}"));
        }
        let outcomes = self.controller.borrow_mut().take_run_outcomes();
        if let Some(key) = self.open_key.borrow().as_deref() {
            let mut progress = self.progress.borrow_mut();
            for outcome in outcomes {
                let kept = match outcome {
                    RunOutcome::Furthest(pct) => progress.record_furthest(key, pct),
                    RunOutcome::Full { ms, wrong } => {
                        debug_log::line(&format!("[app] Full run in {}, {wrong} wrong", format_ms(ms)));
                        progress.record_full_run(key, ms, wrong)
                    }
                };
                if let Err(e) = kept {
                    debug_log::line(&format!("[app] Error: could not keep the run: {e}"));
                }
            }
        }
        self.sync_timer();
        self.schedule_clock();
        (changes.marks, tiles)
    }

    /// The practice timer: the run's time, against the best full run while it can still be one;
    /// green while it is under the best.
    fn sync_timer(&self) {
        let clock = self.controller.borrow().run_clock();
        let best = self.open_key.borrow().as_deref().and_then(|k| self.progress.borrow().stats(k).best_ms);
        let (text, ahead) = match (clock, best) {
            (None, _) => (String::new(), false),
            (Some(c), Some(best)) if c.full => {
                if !c.running && c.elapsed_ms == best {
                    (format!("{} · new best", format_ms(c.elapsed_ms)), true)
                } else {
                    (format!("{} / best {}", format_ms(c.elapsed_ms), format_ms(best)), c.running && c.elapsed_ms < best)
                }
            }
            (Some(c), _) => (format_ms(c.elapsed_ms), false),
        };
        if self.ui.get_timer_text() != text.as_str() {
            self.ui.set_timer_text(text.into());
        }
        if self.ui.get_timer_ahead() != ahead {
            self.ui.set_timer_ahead(ahead);
        }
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

    /// The band behind the loop's bars, one rectangle per bar, and the grey over the others.
    fn sync_bands(&self) {
        let (bands, greys): (Vec<BandData>, Vec<BandData>) = {
            let c = self.controller.borrow();
            let pages = self.pages.borrow();
            match (c.loaded.as_ref(), pages.as_ref()) {
                (Some(l), Some(p)) => {
                    let data = |page: usize, r: pauta::score::Rect| {
                        let r = p.document_rect(page, r)?;
                        Some(BandData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32 })
                    };
                    let bands = l.loop_boxes().into_iter().filter_map(|(page, r)| {
                        data(page, pauta::score::Rect { y: r.y - BAND_MARGIN, height: r.height + 2.0 * BAND_MARGIN, ..r })
                    });
                    (bands.collect(), l.greyed_regions().into_iter().filter_map(|(page, r)| data(page, r)).collect())
                }
                _ => (Vec::new(), Vec::new()),
            }
        };
        for (model, rows) in [(&self.band_model, bands), (&self.grey_model, greys)] {
            let same = model.row_count() == rows.len()
                && rows.iter().enumerate().all(|(i, b)| model.row_data(i).as_ref() == Some(b));
            if !same {
                model.set_vec(rows);
            }
        }
    }

    /// The greyed-out regions shown, for tests.
    pub fn greys(&self) -> Vec<BandData> {
        self.grey_model.iter().collect()
    }

    /// Every bar's box in the document (the pages' coordinates), by its index in
    /// `Loaded::measure_starts`.
    pub fn bar_rects(&self) -> Vec<(usize, BandData)> {
        let c = self.controller.borrow();
        let pages = self.pages.borrow();
        let (Some(l), Some(p)) = (c.loaded.as_ref(), pages.as_ref()) else { return Vec::new() };
        l.bar_boxes()
            .into_iter()
            .filter_map(|(bar, page, r)| {
                let r = p.document_rect(page, r)?;
                Some((bar, BandData { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32 }))
            })
            .collect()
    }

    /// The bands shown, for tests.
    pub fn bands(&self) -> Vec<BandData> {
        self.band_model.iter().collect()
    }

    /// Which bar is being asked for while a loop is chosen.
    pub fn loop_choice(&self) -> Option<LoopChoice> {
        self.controller.borrow().loaded.as_ref().and_then(|l| l.loop_choice)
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
        self.sync_bands();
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
        let cursor_bottom = (cursor.y + cursor.height) as f32;
        // the next line: the bars that start below the cursor's line, the highest of them
        let next_line = self
            .bar_rects()
            .into_iter()
            .map(|(_, r)| r)
            .filter(|r| r.y > cursor_bottom)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .map(|r| (r.y + r.height) as f64);
        if let Some(target) = page_turn(top, height, content, cursor.y, cursor.y + cursor.height, next_line) {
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

#[cfg(test)]
mod tests {
    use super::page_turn;

    #[test]
    fn the_page_turns_with_the_line_being_played_kept_at_the_top() {
        // a view 1000 px tall over 5000 px of lines 200 px tall, 300 px apart
        let turn = |top, line: f64| page_turn(top, 1000.0, 5000.0, line, line + 200.0, Some(line + 500.0));
        assert_eq!(turn(0.0, 100.0), None, "the next line is in view");
        assert_eq!(turn(0.0, 400.0), None);
        assert_eq!(turn(0.0, 700.0), Some(600.0), "the next line is not: this one goes to the top");
        assert_eq!(turn(600.0, 700.0), None, "and stays put");
        assert_eq!(turn(600.0, 100.0), Some(0.0), "a jump back above the view");
        assert_eq!(turn(0.0, 2500.0), Some(2400.0), "a jump below it");
        assert_eq!(turn(4000.0, 4700.0), None, "no further than the end");
        assert_eq!(page_turn(0.0, 1000.0, 5000.0, 700.0, 900.0, None), None, "the last line");
    }
}
