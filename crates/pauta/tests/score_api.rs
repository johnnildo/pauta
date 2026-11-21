//! pauta's `Score` API (`crates/pauta/src/score.rs`) against what piano-practice's OSMD adapter
//! computes in Chrome (`tools/golden/dump.mjs --adapter` → `tests/golden/adapter/`), plus the
//! redraw, colouring and overlay behaviour that has no OSMD counterpart.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use pauta::score::*;
use pauta_engrave::recording_context::{Arg, Call, RecordingContext};
use serde_json::Value;
use support::*;

const FIXTURES: &[&str] = &["chords-score", "ornaments-score", "test-score", "ties-score"];
const GREEN: &str = "#22c55e";
const RED: &str = "#ff0000";

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture(name: &str) -> PathBuf {
    workspace_root().join(format!("tests/fixtures/{name}.musicxml"))
}

fn adapter_golden(name: &str) -> Value {
    read_json(&workspace_root().join(format!("tests/golden/adapter/{name}.musicxml.json")))
}

fn try_load(path: &Path) -> Result<Score, String> {
    // the goldens come from a fresh page, where `VF.Element.ID` starts at 1000
    pauta_engrave::element::Element::set_next_id(1000);
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Score::load(&bytes, &ScoreOptions::default())
}

fn load(name: &str) -> Score {
    try_load(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn rc(calls: Vec<Call>) -> RecordingContext {
    let mut rc = RecordingContext::new();
    rc.calls = calls;
    rc
}

fn page0(score: &mut Score) -> RecordingContext {
    rc(score.page_calls(0).expect("page 0"))
}

/// Each page's calls without the `=attr` writes the golden recorder cannot see.
fn recorded_pages_with(
    score: &mut Score,
    f: fn(&mut Score, usize) -> Result<Vec<Call>, String>,
) -> Vec<RecordingContext> {
    (0..score.page_count())
        .map(|p| {
            let mut calls = f(score, p).expect("page calls");
            calls.retain(|c| c.name != "=attr");
            rc(calls)
        })
        .collect()
}

fn recorded_pages(score: &mut Score) -> Vec<RecordingContext> {
    recorded_pages_with(score, Score::page_calls)
}

fn near(a: f64, b: &Value) -> bool {
    (a - b.as_f64().expect("number")).abs() <= 1e-2
}

fn str_arg(c: &Call, i: usize) -> Option<&str> {
    match c.args.get(i) {
        Some(Arg::Str(s)) => Some(s),
        _ => None,
    }
}

/// From each `openGroup(class, ...)` in `calls` to its `closeGroup`, with the group's id.
fn groups<'a>(calls: &'a [Call], class: &str) -> Vec<(Option<&'a str>, &'a [Call])> {
    let mut out = Vec::new();
    for (i, c) in calls.iter().enumerate() {
        if c.name == "openGroup" && str_arg(c, 0) == Some(class) {
            let mut depth = 0;
            for (j, d) in calls.iter().enumerate().skip(i) {
                match d.name.as_str() {
                    "openGroup" => depth += 1,
                    "closeGroup" => {
                        depth -= 1;
                        if depth == 0 {
                            out.push((str_arg(c, 1), &calls[i..=j]));
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The groups of `class` drawn by the stave note group `note` itself: in its `"note"` group, so
/// not those of grace notes drawn among its modifiers.
fn own<'a>(note: &'a [Call], class: &str) -> Vec<(Option<&'a str>, &'a [Call])> {
    groups(groups(note, "note")[0].1, class)
}

fn fills(calls: &[Call]) -> Vec<&str> {
    calls.iter().filter(|c| c.name == "setFillStyle").filter_map(|c| str_arg(c, 0)).collect()
}

/// The fill styles set inside each notehead group of the stave note `id`.
fn head_fills<'a>(page: &'a RecordingContext, id: &str) -> Vec<Vec<&'a str>> {
    let (_, note) = groups(&page.calls, "stavenote").into_iter().find(|(i, _)| *i == Some(id)).expect("stave note");
    own(note, "notehead").into_iter().map(|(_, g)| fills(g)).collect()
}

// ---------------------------------------------------------------------- drawing

#[test]
fn page_calls_match_the_render_calls() {
    for &name in FIXTURES {
        let golden = read_json(&workspace_root().join(format!("tests/golden/calls/{name}.musicxml.json")));
        let mut score = load(name);
        let pages = recorded_pages(&mut score);
        assert_eq!(compare_calls(&golden, &pages), None, "{name}");
        // every stave note drawn again alone gives the same stream, twice
        for _ in 0..2 {
            let redrawn = recorded_pages_with(&mut score, Score::page_calls_with_all_notes_redrawn);
            assert_eq!(compare_calls(&golden, &redrawn), None, "{name} (notes redrawn)");
        }
    }
}

#[test]
fn draw_page_replays_into_any_context() {
    let mut score = load("test-score");
    let recorded = page0(&mut score);
    let mut replayed = RecordingContext::new();
    replayed.record_attributes = true;
    score.draw_page(0, &mut replayed).unwrap();
    // `resize` is not logged; everything else, attribute writes included, arrives
    assert_eq!(replayed.calls, recorded.calls);
    assert!(recorded.calls.iter().any(|c| c.name == "=attr"), "OSMD writes font-size directly");
    assert!(score.draw_page(1, &mut replayed).is_err());
    assert_eq!(score.page_count(), 1);
    let (w, h) = score.page_size(0).unwrap();
    assert_eq!(w, 1200.0);
    assert!(h > 0.0);
}

// ---------------------------------------------------------------------- score info and cursor

#[test]
fn cursor_walk_matches_the_osmd_adapter() {
    for &name in FIXTURES {
        let golden = adapter_golden(name);
        let mut score = load(name);
        assert_eq!(score.key_signature_fifths() as i64, golden["keyFifths"].as_i64().unwrap(), "{name}");
        assert_eq!(score.cursor_rect(), None, "{name}: hidden until shown");
        score.cursor_show();
        score.cursor_reset();
        for step in golden["steps"].as_array().unwrap() {
            let at = format!("{name} step {}", step["step"]);
            assert!(!score.cursor_at_end(), "{at}");
            let got = score.notes_at_cursor();
            let want = step["notes"].as_array().unwrap();
            assert_eq!(got.len(), want.len(), "{at}");
            for (g, w) in got.iter().zip(want) {
                assert_eq!(g.midi_pitch as i64, w["midiPitch"].as_i64().unwrap(), "{at}");
                assert_eq!(g.is_rest, w["isRest"].as_bool().unwrap(), "{at}");
                assert_eq!(g.is_tied_continuation, w["isTiedContinuation"].as_bool().unwrap(), "{at}");
                assert_eq!(g.ornament.map(|o| o as i64), w["ornamentType"].as_i64(), "{at}");
                assert_eq!(g.staff_index as i64, w["staffIndex"].as_i64().unwrap(), "{at}");
                assert_eq!(g.is_grace, w["isGrace"].as_bool().unwrap(), "{at}");
                assert_eq!(g.duration_beats, w["durationBeats"].as_f64().unwrap(), "{at}");
            }
            assert_cursor(&score, &step["cursor"], &at);
            score.cursor_next();
        }
        assert!(score.cursor_at_end(), "{name}");
        assert_cursor(&score, &golden["end"], &format!("{name} end"));
        score.cursor_hide();
        assert_eq!(score.cursor_rect(), None, "{name}");
    }
}

fn assert_cursor(score: &Score, want: &Value, at: &str) {
    let (page, rect) = score.cursor_rect().unwrap_or_else(|| panic!("{at}: cursor shown"));
    assert_eq!(page as i64 + 1, want["page"].as_i64().unwrap(), "{at}");
    assert!(near(rect.x, &want["left"]) && near(rect.y, &want["top"]), "{at}: {rect:?} vs {want}");
    assert!(near(rect.width, &want["width"]) && near(rect.height, &want["height"]), "{at}: {rect:?} vs {want}");
}

#[test]
fn cursor_previous_steps_back() {
    let mut score = load("test-score");
    score.cursor_show();
    score.cursor_reset();
    let first = (score.notes_at_cursor(), score.cursor_rect());
    score.cursor_next();
    score.cursor_next();
    score.cursor_previous();
    score.cursor_previous();
    assert_eq!((score.notes_at_cursor(), score.cursor_rect()), first);
}

#[test]
fn cursor_rect_moves_right_within_a_system() {
    for &name in FIXTURES {
        let mut score = load(name);
        score.cursor_show();
        score.cursor_reset();
        let mut rects = Vec::new();
        while !score.cursor_at_end() {
            rects.push(score.cursor_rect().unwrap());
            score.cursor_next();
        }
        let mut systems = 0;
        for pair in rects.windows(2) {
            let ((p0, a), (p1, b)) = (pair[0], pair[1]);
            if p0 == p1 && a.y == b.y {
                assert!(b.x > a.x, "{name}: {a:?} then {b:?}");
            } else {
                systems += 1;
                assert!(p1 > p0 || b.y > a.y, "{name}: a new system starts lower: {a:?} then {b:?}");
            }
        }
        if name == "ornaments-score" {
            assert!(systems >= 1, "ornaments-score has more than one system");
        }
    }
}

#[test]
fn ties_tied_slurs_grace_notes_and_ornaments() {
    // ties-score: Eb5 slurred to the next Eb5, written as a slur
    let mut ties = load("ties-score");
    ties.cursor_next();
    let n = ties.notes_at_cursor();
    assert!(n[0].midi_pitch == 75 && n[0].is_tied_continuation);
    let note = ties.osmd().cursors[0].notes_under_cursor(&ties.graphic().sheet, None)[0];
    assert!(ties.graphic().sheet.note(note).tie.is_none(), "the slur heuristic, not a tie");

    // test-score: a real tie
    let mut score = load("test-score");
    let mut real_tie = false;
    while !score.cursor_at_end() {
        let infos = score.notes_at_cursor();
        let notes = score.osmd().cursors[0].notes_under_cursor(&score.graphic().sheet, None);
        for (info, &n) in infos.iter().zip(&notes) {
            if let Some(t) = score.graphic().sheet.note(n).tie {
                let start = score.graphic().sheet.tie(t).start_note();
                assert_eq!(info.is_tied_continuation, start != n);
                real_tie |= start != n;
            }
        }
        score.cursor_next();
    }
    assert!(real_tie, "test-score has a tied continuation");

    // ornaments-score: an inverted mordent on the first note, two grace notes in step 12
    let mut orn = load("ornaments-score");
    assert_eq!(
        orn.notes_at_cursor()[0].ornament,
        Some(pauta::musical_score::voice_data::ornament_container::OrnamentEnum::InvertedMordent)
    );
    for _ in 0..12 {
        orn.cursor_next();
    }
    let grace: Vec<bool> = orn.notes_at_cursor().iter().map(|n| n.is_grace).collect();
    assert_eq!(grace, [false, false, true, true]);
}

// ---------------------------------------------------------------------- navigation

#[test]
fn measure_starts_and_navigation() {
    for &name in FIXTURES {
        let golden = adapter_golden(name);
        let want: Vec<usize> =
            golden["measureStarts"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        let mut score = load(name);
        score.cursor_show();
        score.cursor_next();
        score.cursor_next();
        let before = (score.notes_at_cursor(), score.cursor_rect(), score.cursor_at_end());
        assert_eq!(score.measure_starts(), want.as_slice(), "{name}");
        assert_eq!((score.notes_at_cursor(), score.cursor_rect(), score.cursor_at_end()), before, "{name}: restored");
    }
    // ornaments-score: measures start at 0, 4, ..., 32; 36 steps
    let mut score = load("ornaments-score");
    let next = |s: &mut Score, p| s.measure_start_position(p, Direction::Next);
    let prev = |s: &mut Score, p| s.measure_start_position(p, Direction::Prev);
    assert_eq!([next(&mut score, 0), next(&mut score, 3), next(&mut score, 4), next(&mut score, 31)], [4, 4, 8, 32]);
    // in the last measure there is no next start: the position stays
    assert_eq!([next(&mut score, 32), next(&mut score, 35), next(&mut score, 99)], [32, 35, 99]);
    assert_eq!([prev(&mut score, 0), prev(&mut score, 3), prev(&mut score, 4), prev(&mut score, 5)], [0, 0, 0, 4]);
    assert_eq!([prev(&mut score, 8), prev(&mut score, 35), prev(&mut score, 99)], [4, 32, 32]);
}

// ---------------------------------------------------------------------- shapes

#[test]
fn note_boxes_match_the_osmd_heads() {
    for &name in FIXTURES {
        let golden = adapter_golden(name);
        let mut score = load(name);
        score.cursor_reset();
        for step in golden["steps"].as_array().unwrap() {
            let at = format!("{name} step {}", step["step"]);
            let boxes = score.note_boxes_at_cursor();
            let want = step["heads"].as_array().unwrap();
            assert_eq!(boxes.len(), want.len(), "{at}");
            for (b, w) in boxes.iter().zip(want) {
                assert_eq!(b.midi_pitch as i64, w["pitch"].as_i64().unwrap(), "{at}");
                assert_eq!(b.stave_note_id, w["id"].as_str().unwrap(), "{at}");
                assert_eq!(b.head_index as i64, w["index"].as_i64().unwrap(), "{at}");
                assert_eq!(b.page, 0, "{at}");
                let spacing = w["lineSpacing"].as_f64().unwrap();
                assert!(near(b.head.x, &w["absX"]) && near(b.head.width, &w["width"]), "{at}: {b:?} vs {w}");
                assert!((b.head.y + spacing / 2.0 - w["y"].as_f64().unwrap()).abs() <= 1e-2, "{at}");
                assert_eq!(b.head.height, spacing, "{at}");
                assert_eq!(score.note_for_shape(&b.stave_note_id, b.head_index), Some(b.note), "{at}");
            }
            score.cursor_next();
        }
    }
}

#[test]
fn every_drawn_notehead_maps_to_a_note() {
    for &name in FIXTURES {
        let mut score = load(name);
        let page = page0(&mut score);
        let mut heads = 0;
        for (id, note) in groups(&page.calls, "stavenote") {
            let id = id.expect("stave notes have ids");
            for i in 0..own(note, "notehead").len() {
                let gn = score.note_for_shape(id, i);
                assert!(gn.is_some(), "{name}: {id} head {i}");
                heads += 1;
            }
        }
        assert!(heads > 0, "{name}");
        assert_eq!(score.note_for_shape("no-such-id", 0), None);
    }
}

// ---------------------------------------------------------------------- colouring

#[test]
fn color_by_pitch_colours_one_head_of_a_chord() {
    let mut score = load("chords-score");
    // step 0: C5 E5 G5 on one stave note, C3 in the bass
    let boxes = score.note_boxes_at_cursor();
    let id = boxes[0].stave_note_id.clone();
    assert_eq!(boxes.iter().filter(|b| b.stave_note_id == id).count(), 3);
    let before = page0(&mut score);
    let original = head_fills(&before, &id);
    score.color_note_by_pitch(76, RED);
    let after = page0(&mut score);
    let colored = head_fills(&after, &id);
    assert_eq!(colored[0], original[0]);
    assert_eq!(colored[1], [RED]);
    assert_eq!(colored[2], original[2]);
    assert_ne!(original[1], [RED]);
    // the stem keeps its colour
    let stem = |rc: &RecordingContext| {
        let (_, note) = groups(&rc.calls, "stavenote").into_iter().find(|(i, _)| *i == Some(id.as_str())).unwrap();
        own(note, "stem").iter().map(|(_, g)| g.to_vec()).collect::<Vec<_>>()
    };
    assert_eq!(stem(&after), stem(&before));
    // a pitch that is not under the cursor colours nothing
    score.color_note_by_pitch(77, RED);
    assert_eq!(page0(&mut score).calls, after.calls);
    // an empty colour takes it off
    score.color_note_by_pitch(76, "");
    assert_eq!(page0(&mut score).calls, before.calls);
}

#[test]
fn color_by_pitch_colours_the_accidental_too() {
    // the first note under the cursor whose stave note draws a modifier (an accidental here)
    let mut score = load("test-score");
    while !score.cursor_at_end() {
        for b in score.note_boxes_at_cursor() {
            let page = page0(&mut score);
            let (_, note) = groups(&page.calls, "stavenote")
                .into_iter()
                .find(|(i, _)| *i == Some(b.stave_note_id.as_str()))
                .unwrap();
            let (_, modifiers) = groups(note, "modifiers").into_iter().next().unwrap();
            if modifiers.iter().any(|c| c.name == "fill") {
                score.color_note_by_pitch(b.midi_pitch, RED);
                let page = page0(&mut score);
                let (_, note) = groups(&page.calls, "stavenote")
                    .into_iter()
                    .find(|(i, _)| *i == Some(b.stave_note_id.as_str()))
                    .unwrap();
                let (_, modifiers) = groups(note, "modifiers").into_iter().next().unwrap();
                assert!(fills(modifiers).contains(&RED), "{modifiers:?}");
                return;
            }
        }
        score.cursor_next();
    }
    panic!("test-score has no note with a drawn modifier");
}

#[test]
fn colouring_shows_after_a_redraw_and_clearing_restores_the_stream() {
    for &name in FIXTURES {
        let golden = read_json(&workspace_root().join(format!("tests/golden/calls/{name}.musicxml.json")));
        let mut score = load(name);
        let before = page0(&mut score);
        score.cursor_next();
        let ids: Vec<String> = score.note_boxes_at_cursor().into_iter().map(|b| b.stave_note_id).collect();
        assert!(!ids.is_empty(), "{name}");
        score.color_notes_at_cursor(GREEN);
        let colored = page0(&mut score);
        for (id, note) in groups(&colored.calls, "stavenote") {
            let ours = ids.iter().any(|i| Some(i.as_str()) == id);
            for (_, head) in own(note, "notehead") {
                assert_eq!(fills(head).contains(&GREEN), ours, "{name}: {id:?}");
            }
            for (_, stem) in own(note, "stem") {
                let strokes: Vec<_> =
                    stem.iter().filter(|c| c.name == "setStrokeStyle").filter_map(|c| str_arg(c, 0)).collect();
                assert_eq!(strokes.contains(&GREEN), ours, "{name}: stem of {id:?}");
            }
        }
        // a head colour on top of the whole-note colour, then everything off
        let pitch = score.notes_at_cursor().iter().find(|n| !n.is_rest).unwrap().midi_pitch;
        score.color_note_by_pitch(pitch, RED);
        assert!(fills(&page0(&mut score).calls).contains(&RED), "{name}");
        score.clear_colors();
        let cleared = page0(&mut score);
        assert_eq!(cleared.calls, before.calls, "{name}");
        let mut pages = recorded_pages(&mut score);
        assert_eq!(compare_calls(&golden, &pages), None, "{name}");
        // and once more for every step of the score
        score.cursor_reset();
        while !score.cursor_at_end() {
            score.color_notes_at_cursor(GREEN);
            score.cursor_next();
        }
        score.clear_colors();
        pages = recorded_pages(&mut score);
        assert_eq!(compare_calls(&golden, &pages), None, "{name}");
        assert_eq!(
            compare_boxes(&read_json(&workspace_root().join(format!("tests/golden/{name}.json"))), score.graphic()),
            None
        );
    }
}

#[test]
fn graphical_note_set_color_colours_the_whole_stave_note() {
    use pauta::musical_score::graphical::graphical_note::GraphicalNote;
    let mut score = load("chords-score");
    let boxes = score.note_boxes_at_cursor();
    let id = boxes[0].stave_note_id.clone();
    // like OSMD's setColor: every head of the chord, not just the note's own key
    GraphicalNote::set_color(score.graphic_mut(), boxes[1].note, RED);
    // a change behind the Score's back shows once the notes are drawn again
    let page = rc(score.page_calls_with_all_notes_redrawn(0).unwrap());
    for fills in head_fills(&page, &id) {
        assert_eq!(fills, [RED]);
    }
}

// ---------------------------------------------------------------------- wrong-note overlay

#[test]
fn wrong_note_overlays_match_the_osmd_adapter() {
    for &name in FIXTURES {
        let golden = adapter_golden(name);
        let mut score = load(name);
        score.cursor_reset();
        for step in golden["steps"].as_array().unwrap() {
            let at = format!("{name} step {}", step["step"]);
            let want = step["overlays"].as_array().unwrap();
            for w in want {
                let pitch = w["pitch"].as_i64().unwrap() as i32;
                score.show_wrong_note_overlay(pitch);
                let o = score.wrong_note_overlays().find(|o| o.midi_pitch == pitch).cloned();
                let o = o.unwrap_or_else(|| panic!("{at}: overlay {pitch}"));
                assert!(near(o.cx, &w["cx"]) && near(o.cy, &w["cy"]), "{at}: {o:?} vs {w}");
                assert_eq!((o.rx, o.ry, o.fill, o.opacity, o.page), (6.0, 4.5, "#ef4444", 0.85, 0), "{at}");
            }
            assert_eq!(score.wrong_note_overlays().count(), want.len(), "{at}");
            if want.is_empty() {
                score.show_wrong_note_overlay(60);
                assert_eq!(score.wrong_note_overlays().count(), 0, "{at}: nothing to place it by");
            }
            score.remove_all_wrong_note_overlays();
            score.cursor_next();
        }
    }
}

#[test]
fn overlays_are_drawn_after_the_page_and_removed() {
    let mut score = load("test-score");
    let plain = page0(&mut score);
    score.show_wrong_note_overlay(60);
    score.show_wrong_note_overlay(62);
    score.show_wrong_note_overlay(60);
    assert_eq!(score.wrong_note_overlays().map(|o| o.midi_pitch).collect::<Vec<_>>(), [60, 62]);
    let mut ctx = RecordingContext::new();
    score.draw_page(0, &mut ctx).unwrap();
    let page: Vec<Call> = plain.calls.iter().filter(|c| c.name != "=attr").cloned().collect();
    assert_eq!(ctx.calls[..page.len()], page[..]);
    let overlays = groups(&ctx.calls[page.len()..], "wrong-note-overlay");
    assert_eq!(overlays.len(), 2);
    assert_eq!(fills(overlays[0].1), ["rgba(239, 68, 68, 0.85)"]);
    // the record of the page itself has no overlays
    assert_eq!(page0(&mut score).calls, plain.calls);
    score.remove_wrong_note_overlay(60);
    assert_eq!(score.wrong_note_overlays().map(|o| o.midi_pitch).collect::<Vec<_>>(), [62]);
    score.remove_all_wrong_note_overlays();
    let mut ctx = RecordingContext::new();
    score.draw_page(0, &mut ctx).unwrap();
    assert!(groups(&ctx.calls, "wrong-note-overlay").is_empty());
}

#[test]
fn visual_diatonic_steps() {
    // C4 = 60: C, C#/Db, D, ... with sharps in sharp keys and flats in flat keys
    let sharp: Vec<i32> = (60..72).map(|m| midi_to_visual_diatonic(m, 0) - 35).collect();
    let flat: Vec<i32> = (60..72).map(|m| midi_to_visual_diatonic(m, -1) - 35).collect();
    assert_eq!(sharp, [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6]);
    assert_eq!(flat, [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6]);
    assert_eq!(midi_to_visual_diatonic(72, 2), 42);
}

// ---------------------------------------------------------------------- samples

/// Colouring the first steps of every OSMD sample (and placing an overlay) and then clearing
/// leaves its boxes and call streams as OSMD's, and drawing every stave note again alone gives
/// OSMD's stream too. Runs where the gitignored sample goldens exist (see PORT-PLAN.md), in
/// parallel.
#[test]
fn samples_unchanged_after_colouring_and_clearing() {
    let full_dir = workspace_root().join("tests/golden/samples-full");
    let calls_dir = workspace_root().join("tests/golden/samples-calls");
    let Ok(entries) = std::fs::read_dir(&full_dir) else { return };
    let mut files: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter_map(|n| n.strip_suffix(".json").map(str::to_string))
        .collect();
    files.sort();
    let known = known_in_port_plan("Known layout mismatches");
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(file) = files.get(i) else { break };
                    let full = read_json(&full_dir.join(format!("{file}.json")));
                    let calls_path = calls_dir.join(format!("{file}.json"));
                    let calls = calls_path.exists().then(|| read_json(&calls_path));
                    let r = catching(|| {
                        let mut score = try_load(&osmd_test_data().join(file))?;
                        for _ in 0..8 {
                            if score.cursor_at_end() {
                                break;
                            }
                            score.color_notes_at_cursor(GREEN);
                            if let Some(n) = score.notes_at_cursor().iter().find(|n| !n.is_rest) {
                                score.color_note_by_pitch(n.midi_pitch, RED);
                                score.show_wrong_note_overlay(n.midi_pitch + 1);
                            }
                            score.cursor_next();
                        }
                        let _ = recorded_pages(&mut score);
                        score.clear_colors();
                        score.remove_all_wrong_note_overlays();
                        if let Some(d) = compare_boxes(&full, score.graphic()) {
                            return Err(format!("boxes: {d}"));
                        }
                        if let Some(calls) = &calls {
                            if let Some(d) = compare_calls(calls, &recorded_pages(&mut score)) {
                                return Err(format!("calls: {d}"));
                            }
                            let redrawn = recorded_pages_with(&mut score, Score::page_calls_with_all_notes_redrawn);
                            if let Some(d) = compare_calls(calls, &redrawn) {
                                return Err(format!("calls with every note redrawn: {d}"));
                            }
                        }
                        Ok(())
                    });
                    if let Err(e) = r
                        && !known.contains(&format!("`{file}`"))
                    {
                        failures.lock().unwrap().push(format!("{file}: {e}"));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    eprintln!("{} samples coloured and cleared", files.len());
    assert!(failures.is_empty(), "{failures:#?}");
}
