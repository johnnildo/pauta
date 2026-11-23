//! pauta's own interaction API on top of the port; not an OSMD file.
//!
//! [`Score`] is what piano-practice's `ScoreAdapter` (`src/renderer/score-adapter.ts`, implemented
//! on OSMD in `osmd-score-adapter.ts`) needs: the notes under the cursor, cursor control and
//! position, measure navigation, note colouring, the shapes each note was drawn with, and the
//! wrong-note overlay. Where the TS adapter pokes OSMD/VexFlow internals and the SVG DOM, this
//! reads the port's model directly.
//!
//! Coordinates are page pixels at zoom 1: VexFlow's drawing coordinates, which are also the cursor
//! image's. Colours are VexFlow styles on the laid-out stave notes; [`Score::draw_page`] replays
//! what `render()` drew with the groups of the recoloured stave notes drawn again, so a colour
//! shows without a new layout.

use std::collections::HashMap;

use indexmap::IndexMap;
use pauta_engrave::element::ElementStyle;
use pauta_engrave::notehead::NoteHead;
use pauta_engrave::recording_context::{Arg, Call, RecordingContext, replay};
use pauta_engrave::render_context::RenderContext;
use pauta_engrave::stavenote::StaveNote;
use pauta_engrave::vf::NoteId;

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::ix::GraphicalNoteIx;
use crate::musical_score::graphical::vex_flow::vex_flow_backend::PageContext;
use crate::musical_score::ix::NoteIx;
use crate::musical_score::voice_data::ornament_container::OrnamentEnum;
use crate::open_sheet_music_display::osmd_options::{IOSMDOptions, SkyBottomLineBatchCalculatorBackendType};
use crate::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};

/// How a score is loaded and laid out.
#[derive(Clone, Debug)]
pub struct ScoreOptions {
    /// The width OSMD lays the score out for (its container's `offsetWidth`), in px.
    pub container_width: f64,
    pub osmd: IOSMDOptions,
}

impl Default for ScoreOptions {
    /// piano-practice's options (title and composer drawn) at 1200 px, with the Plain skyline
    /// backend the golden dumps use.
    fn default() -> Self {
        ScoreOptions {
            container_width: 1200.0,
            osmd: IOSMDOptions {
                draw_title: Some(true),
                draw_composer: Some(true),
                preferred_sky_bottom_line_batch_calculator_backend: Some(
                    SkyBottomLineBatchCalculatorBackendType::Plain,
                ),
                ..IOSMDOptions::default()
            },
        }
    }
}

/// A note under the cursor, as the TS `NoteInfo`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteInfo {
    /// `halfTone + 12` (a rest's half tone is 0, so a rest says 12).
    pub midi_pitch: i32,
    pub is_rest: bool,
    /// Continues a tie (not to be struck again): a tie that starts at another note, or a slur
    /// between same-pitch notes that follow each other directly (a tie written as a slur).
    pub is_tied_continuation: bool,
    pub ornament: Option<OrnamentEnum>,
    /// The staff's `idInMusicSheet` (0 = top staff).
    pub staff_index: usize,
    pub is_grace: bool,
    /// Quarter note = 1.
    pub duration_beats: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Next,
    Prev,
}

/// A rectangle in page pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Where a note's head was drawn. A renderer that tracks `open_group` sees the head as the
/// `head_index`-th `"notehead"` group inside the `"stavenote"` group with id `stave_note_id`.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteBox {
    pub note: GraphicalNoteIx,
    pub midi_pitch: i32,
    /// 0-based page index.
    pub page: usize,
    /// VexFlow's notehead bounding box: the head's width, one stave space high around its line.
    pub head: Rect,
    pub stave_note_id: String,
    pub head_index: usize,
}

/// Where a measure was drawn: from the top of its system's first staff to the bottom of its last,
/// as the cursor spans it, and across the measure's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasureBox {
    /// The measure's index in the sheet (the cursor iterator's `current_measure_index`).
    pub measure_index: usize,
    /// 0-based page index.
    pub page: usize,
    pub rect: Rect,
}

/// A wrong-note marker: an ellipse where the played pitch would sit on the staff.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongNoteOverlay {
    pub midi_pitch: i32,
    pub page: usize,
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
    pub fill: &'static str,
    pub opacity: f64,
}

/// The styles a stave note had before it was first coloured.
#[derive(Clone, Debug)]
struct OriginalStyles {
    heads: Vec<Option<ElementStyle>>,
    stem: Option<ElementStyle>,
    flag: Option<ElementStyle>,
}

/// The colours set on one graphical note: the whole note (`color_notes_at_cursor`) and its head
/// alone (`color_note_by_pitch`, drawn over the whole-note colour).
#[derive(Clone, Debug, Default)]
struct NoteColor {
    whole: Option<String>,
    head: Option<String>,
}

pub struct Score {
    osmd: OpenSheetMusicDisplay,
    /// What `render()` drew, per page.
    pages: Vec<Vec<Call>>,
    colors: IndexMap<GraphicalNoteIx, NoteColor>,
    originals: HashMap<NoteId, OriginalStyles>,
    overlays: IndexMap<i32, WrongNoteOverlay>,
    measure_starts: Option<Vec<usize>>,
    shapes: HashMap<(String, usize), GraphicalNoteIx>,
}

const OVERLAY_FILL: &str = "#ef4444";
const OVERLAY_OPACITY: f64 = 0.85;
const SEMI_TO_VISUAL_FLAT: [i32; 12] = [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6];
const SEMI_TO_VISUAL_SHARP: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];

/// The staff step of a MIDI pitch, spelling black keys as sharps in sharp keys and as flats in
/// flat keys (TS `midiToVisualDiatonic`).
pub fn midi_to_visual_diatonic(midi: i32, key_sig_fifths: i32) -> i32 {
    let table = if key_sig_fifths >= 0 { &SEMI_TO_VISUAL_SHARP } else { &SEMI_TO_VISUAL_FLAT };
    midi.div_euclid(12) * 7 + table[midi.rem_euclid(12) as usize]
}

fn style_of(color: &str) -> ElementStyle {
    ElementStyle {
        fill_style: Some(color.to_string()),
        stroke_style: Some(color.to_string()),
        ..ElementStyle::default()
    }
}

impl Score {
    /// Loads MusicXML (text or .mxl bytes) and lays it out.
    pub fn load(bytes: &[u8], options: &ScoreOptions) -> Result<Score, String> {
        let mut osmd = OpenSheetMusicDisplay::new();
        osmd.set_options(&options.osmd)?;
        osmd.container_width = options.container_width;
        osmd.page_context_factory = Box::new(recording_page_context);
        osmd.load(LoadContent::Bytes(bytes), "Untitled Score")?;
        let mut score = Score {
            osmd,
            pages: Vec::new(),
            colors: IndexMap::new(),
            originals: HashMap::new(),
            overlays: IndexMap::new(),
            measure_starts: None,
            shapes: HashMap::new(),
        };
        score.render()?;
        Ok(score)
    }

    /// Lays the score out again (e.g. after [`Score::set_container_width`]). Colours and
    /// overlays belong to the old layout and are dropped, as a re-render drops them in the SVG.
    pub fn render(&mut self) -> Result<(), String> {
        self.colors.clear();
        self.originals.clear();
        self.overlays.clear();
        self.osmd.render()?;
        let drawer = self.osmd.drawer_mut().ok_or("Score: render() created no drawer")?;
        self.pages = drawer
            .backends
            .iter_mut()
            .map(|b| {
                b.context_mut().as_any_mut().downcast_mut::<RecordingContext>().map(|rc| std::mem::take(&mut rc.calls))
            })
            .collect::<Option<_>>()
            .ok_or("Score: page backends record")?;
        let g = self.graphic();
        let mut shapes = HashMap::new();
        for i in 0..g.notes.len() {
            let gn = GraphicalNoteIx::new(i);
            if let Some((id, index)) = g[gn].vf.vfnote
                && g.vf[id].stave_note().is_some()
            {
                shapes.entry((g.vf[id].element.attrs.id.clone(), index)).or_insert(gn);
            }
        }
        self.shapes = shapes;
        Ok(())
    }

    pub fn set_container_width(&mut self, width: f64) {
        self.osmd.container_width = width;
    }

    /// The port's OSMD instance, for anything this API does not cover.
    pub fn osmd(&self) -> &OpenSheetMusicDisplay {
        &self.osmd
    }

    pub fn graphic(&self) -> &GraphicalMusicSheet {
        self.osmd.graphic_sheet().expect("Score::load renders")
    }

    /// For port-level calls such as `GraphicalNote::set_color`. Changes made here are not
    /// tracked: `draw_page` draws again, and `clear_colors` undoes, only the notes coloured
    /// through this API.
    pub fn graphic_mut(&mut self) -> &mut GraphicalMusicSheet {
        self.osmd.graphic_sheet_mut().expect("Score::load renders")
    }

    pub fn page_count(&self) -> usize {
        self.osmd.page_backend_sizes.len()
    }

    /// Width and height of page `page` (0-based) in px.
    pub fn page_size(&self, page: usize) -> Option<(f64, f64)> {
        self.osmd.page_backend_sizes.get(page).map(|s| (s.width, s.height))
    }

    // ------------------------------------------------------------------ drawing

    /// Draws page `page` (0-based) into `ctx` from the current layout, with the current colours,
    /// then the page's wrong-note overlays. No layout happens here.
    pub fn draw_page(&mut self, page: usize, ctx: &mut dyn RenderContext) -> Result<(), String> {
        replay(&self.page_calls(page)?, ctx)?;
        for overlay in self.overlays.values().filter(|o| o.page == page) {
            draw_overlay(overlay, ctx);
        }
        Ok(())
    }

    /// The calls [`Score::draw_page`] replays for the page (without the overlays): what
    /// `render()` drew, with the group of every recoloured stave note drawn again. OSMD's own
    /// attribute writes are in it as `=attr` calls.
    pub fn page_calls(&mut self, page: usize) -> Result<Vec<Call>, String> {
        let dirty: HashMap<String, NoteId> =
            self.originals.keys().map(|&id| (self.graphic().vf[id].element.attrs.id.clone(), id)).collect();
        self.page_calls_redrawing(page, &dirty)
    }

    /// [`Score::page_calls`] with every stave note drawn again; equal to what `render()` drew
    /// when nothing is coloured (a test of the splicing).
    #[doc(hidden)]
    pub fn page_calls_with_all_notes_redrawn(&mut self, page: usize) -> Result<Vec<Call>, String> {
        let g = self.graphic();
        let all: HashMap<String, NoteId> = (0..g.vf.notes.len())
            .map(|i| NoteId(i as u32))
            .filter(|&id| g.vf[id].stave_note().is_some())
            .map(|id| (g.vf[id].element.attrs.id.clone(), id))
            .collect();
        self.page_calls_redrawing(page, &all)
    }

    // OSMD's drawer is not idempotent (it shifts lyric lines in place, and draws some labels
    // before their final position is known), so a page is never drawn twice: the render's
    // stream is kept and only the groups of recoloured stave notes are drawn again.
    fn page_calls_redrawing(&mut self, page: usize, redraw: &HashMap<String, NoteId>) -> Result<Vec<Call>, String> {
        let mut calls = std::mem::take(self.pages.get_mut(page).ok_or_else(|| format!("no page {page}"))?);
        let mut out = Vec::with_capacity(calls.len());
        let mut i = 0;
        while i < calls.len() {
            let call = &calls[i];
            if let Some(&id) = stave_note_group_id(call).and_then(|id| redraw.get(id)) {
                let end = matching_close(&calls, i);
                match self.draw_stave_note_group(id) {
                    Some(group) => out.extend(group),
                    None => out.extend_from_slice(&calls[i..=end]),
                }
                i = end + 1;
            } else {
                out.push(call.clone());
                i += 1;
            }
        }
        std::mem::swap(&mut self.pages[page], &mut calls);
        Ok(out)
    }

    /// The `"stavenote"` group of one stave note, drawn alone (what `StaveNote.draw` puts
    /// between its ledger lines and its grace-note slash).
    fn draw_stave_note_group(&mut self, id: NoteId) -> Option<Vec<Call>> {
        let mut rc = RecordingContext::new();
        rc.record_attributes = true;
        StaveNote::draw(&mut self.graphic_mut().vf, id, &mut rc).ok()?;
        let start = rc.calls.iter().position(|c| stave_note_group_id(c).is_some())?;
        let end = matching_close(&rc.calls, start);
        Some(rc.calls.drain(start..=end).collect())
    }

    // ------------------------------------------------------------------ score info

    /// The notes under the cursor (TS `getNotesAtCursor`).
    pub fn notes_at_cursor(&self) -> Vec<NoteInfo> {
        let cursor = &self.osmd.cursors[0];
        let sheet = &self.graphic().sheet;
        cursor.notes_under_cursor(sheet, None).into_iter().map(|n| self.note_info(n)).collect()
    }

    fn note_info(&self, n: NoteIx) -> NoteInfo {
        let sheet = &self.graphic().sheet;
        let note = sheet.note(n);
        let tied = note.tie.is_some_and(|t| sheet.tie(t).start_note() != n);
        let tied_via_slur = note.slurs.iter().any(|&s| {
            let slur = sheet.slur(s);
            let (Some(start), Some(end)) = (slur.start_note, slur.end_note) else { return false };
            let (start_note, end_note) = (sheet.note(start), sheet.note(end));
            if start_note.half_tone != end_note.half_tone || start == n {
                return false;
            }
            let start_timestamp = sheet.voice_entry(start_note.voice_entry).timestamp.real_value();
            let end_timestamp = sheet.voice_entry(end_note.voice_entry).timestamp.real_value();
            ((start_timestamp + start_note.length.real_value()) - end_timestamp).abs() < 0.001
        });
        let voice_entry = sheet.voice_entry(note.voice_entry);
        let staff_index = note
            .parent_staff_entry
            .and_then(|se| sheet.source_staff_entry(se).parent_staff)
            .and_then(|staff| sheet.staff(staff).id_in_music_sheet)
            .unwrap_or(0);
        NoteInfo {
            midi_pitch: note.half_tone as i32 + 12,
            is_rest: note.is_rest(),
            is_tied_continuation: tied || tied_via_slur,
            ornament: voice_entry.ornament_container.as_ref().map(|oc| oc.get_ornament()),
            staff_index,
            is_grace: voice_entry.is_grace || note.is_grace_note,
            duration_beats: note.length.real_value() * 4.0,
        }
    }

    /// The key of the first measure's first staff (TS `getKeySignatureFifths`), 0 without one.
    pub fn key_signature_fifths(&self) -> i32 {
        let sheet = &self.graphic().sheet;
        let Some(measure) = sheet.source_measures.first() else { return 0 };
        let Some(Some(entry)) = measure.first_instructions_staff_entries.first() else { return 0 };
        sheet
            .source_staff_entry(*entry)
            .instructions
            .iter()
            .find_map(|&i| sheet.instruction(i).key().map(|k| k.key()))
            .unwrap_or(0)
    }

    pub fn cursor_at_end(&self) -> bool {
        self.osmd.cursors[0].iterator().end_reached()
    }

    // ------------------------------------------------------------------ cursor

    pub fn cursor_show(&mut self) {
        let zoom = self.osmd.zoom;
        let (cursor, g) = self.osmd.cursor_and_graphic().expect("Score::load renders");
        cursor.show(g, zoom);
    }

    pub fn cursor_hide(&mut self) {
        self.osmd.cursors[0].hide();
    }

    pub fn cursor_reset(&mut self) {
        let zoom = self.osmd.zoom;
        let (cursor, g) = self.osmd.cursor_and_graphic().expect("Score::load renders");
        cursor.reset_and_update(g, zoom);
    }

    pub fn cursor_next(&mut self) {
        let zoom = self.osmd.zoom;
        let (cursor, g) = self.osmd.cursor_and_graphic().expect("Score::load renders");
        cursor.next_and_update(g, zoom);
    }

    pub fn cursor_previous(&mut self) {
        let zoom = self.osmd.zoom;
        let (cursor, g) = self.osmd.cursor_and_graphic().expect("Score::load renders");
        cursor.previous_and_update(g, zoom);
    }

    /// The cursor image while it is shown: its page (0-based) and rectangle. Scrolling it into
    /// view is the app's job.
    pub fn cursor_rect(&self) -> Option<(usize, Rect)> {
        let cursor = &self.osmd.cursors[0];
        if cursor.hidden || !cursor.image.display {
            return None;
        }
        let image = &cursor.image;
        let rect = Rect { x: image.left, y: image.top, width: image.width as f64, height: image.height as f64 };
        Some((cursor.current_page_number.saturating_sub(1), rect))
    }

    // ------------------------------------------------------------------ navigation

    /// The cursor-step counts (from the start) at which a new measure begins, first 0. Built
    /// once by walking the whole score; the cursor is put back afterwards.
    pub fn measure_starts(&mut self) -> &[usize] {
        if self.measure_starts.is_none() {
            let saved = self.osmd.cursors[0].clone();
            self.cursor_reset();
            let (mut pos, mut current_measure, mut starts) = (0, None, vec![0]);
            while !self.cursor_at_end() {
                let measure = self.osmd.cursors[0].iterator().current_measure_index();
                if current_measure != Some(measure) {
                    current_measure = Some(measure);
                    if pos > 0 {
                        starts.push(pos);
                    }
                }
                self.cursor_next();
                pos += 1;
            }
            self.osmd.cursors[0] = saved;
            self.measure_starts = Some(starts);
        }
        self.measure_starts.as_deref().expect("built above")
    }

    /// The start of the next measure after `cursor_position` (or `cursor_position` itself at the
    /// last measure), or of the measure before the one `cursor_position` is in or starts (0 at
    /// the first) (TS `getMeasureStartPosition`).
    pub fn measure_start_position(&mut self, cursor_position: usize, direction: Direction) -> usize {
        let starts = self.measure_starts();
        match direction {
            Direction::Next => starts.iter().copied().find(|&s| s > cursor_position).unwrap_or(cursor_position),
            Direction::Prev => starts.iter().copied().take_while(|&s| s < cursor_position).last().unwrap_or(0),
        }
    }

    /// The measures as drawn, in sheet order, one box per measure (its first visible staff's
    /// width; multi-rest measures that are not drawn are left out).
    pub fn measure_boxes(&self) -> Vec<MeasureBox> {
        let g = self.graphic();
        let zoom = self.osmd.zoom;
        let mut boxes = Vec::new();
        for (measure_index, row) in g.measure_list.iter().enumerate() {
            let visible = row.iter().flatten().copied().find(|&m| {
                g[m].parent_staff.is_some_and(|staff| g.sheet.staff(staff).is_visible(&g.sheet))
            });
            let Some(m) = visible else { continue };
            let Some(system) = g[m].parent_music_system else { continue };
            let (Some(&first), Some(&last)) = (g[system].staff_lines.first(), g[system].staff_lines.last()) else {
                continue;
            };
            let Some(page) = g[system].parent.and_then(|p| g.music_pages.iter().position(|&q| q == p)) else {
                continue;
            };
            let bb = &g.boxes[g[m].position_and_shape];
            let system_y = g.boxes[g[system].position_and_shape].absolute_position().y;
            let top = system_y + g.boxes[g[first].position_and_shape].relative_position().y;
            let bottom = system_y + g.boxes[g[last].position_and_shape].relative_position().y + g[last].staff_height;
            let rect = Rect {
                x: bb.absolute_position().x * 10.0 * zoom,
                y: top * 10.0 * zoom,
                width: bb.size().width * 10.0 * zoom,
                height: (bottom - top) * 10.0 * zoom,
            };
            boxes.push(MeasureBox { measure_index, page, rect });
        }
        boxes
    }

    // ------------------------------------------------------------------ notes and shapes

    fn g_notes_at_cursor(&self) -> Vec<GraphicalNoteIx> {
        let g = self.graphic();
        self.osmd.cursors[0].g_notes_under_cursor(g, None).into_iter().flatten().collect()
    }

    /// The stave note and key index a graphical note was drawn as (TS `gNote.vfnote`), for
    /// pitched notes that are VexFlow StaveNotes.
    fn stave_note_of(&self, gn: GraphicalNoteIx) -> Option<(NoteId, usize)> {
        let g = self.graphic();
        if g.sheet.note(g[gn].source_note).is_rest() {
            return None;
        }
        let (id, index) = g[gn].vf.vfnote?;
        let heads = &g.vf[id].stave_note()?.note_heads;
        (index < heads.len()).then_some((id, index))
    }

    fn midi_pitch(&self, gn: GraphicalNoteIx) -> i32 {
        let g = self.graphic();
        g.sheet.note(g[gn].source_note).half_tone as i32 + 12
    }

    /// The 0-based page a graphical note is on.
    pub fn page_of(&self, gn: GraphicalNoteIx) -> Option<usize> {
        let g = self.graphic();
        let staff_entry = g[g[gn].parent_voice_entry].parent_staff_entry?;
        let system = g[g[staff_entry].parent_measure].parent_music_system?;
        let page = g[system].parent?;
        g.music_pages.iter().position(|&p| p == page)
    }

    /// The note drawn as the `head_index`-th `"notehead"` group of the `"stavenote"` group
    /// `stave_note_id` (the id passed to `open_group`).
    pub fn note_for_shape(&self, stave_note_id: &str, head_index: usize) -> Option<GraphicalNoteIx> {
        self.shapes.get(&(stave_note_id.to_string(), head_index)).copied()
    }

    /// The source note of a graphical note.
    pub fn source_note(&self, gn: GraphicalNoteIx) -> NoteIx {
        self.graphic()[gn].source_note
    }

    /// The heads of the pitched notes under the cursor.
    pub fn note_boxes_at_cursor(&self) -> Vec<NoteBox> {
        self.g_notes_at_cursor().into_iter().filter_map(|gn| self.note_box(gn)).collect()
    }

    fn note_box(&self, gn: GraphicalNoteIx) -> Option<NoteBox> {
        let (id, index) = self.stave_note_of(gn)?;
        let g = self.graphic();
        let note = &g.vf[id];
        let head = &note.stave_note()?.note_heads[index];
        let stave = &g.vf[head.stave.or(note.stave)?];
        let spacing = stave.get_spacing_between_lines();
        let rect = Rect {
            x: NoteHead::get_absolute_x(head, None),
            y: NoteHead::head(head).y - spacing / 2.0,
            width: head.width,
            height: spacing,
        };
        Some(NoteBox {
            note: gn,
            midi_pitch: self.midi_pitch(gn),
            page: self.page_of(gn)?,
            head: rect,
            stave_note_id: note.element.attrs.id.clone(),
            head_index: index,
        })
    }

    // ------------------------------------------------------------------ colouring

    /// Colours every pitched note under the cursor: heads, stem, flag and modifiers (TS
    /// `colorAllNotesAtCursor`). An empty colour takes that colour off again.
    pub fn color_notes_at_cursor(&mut self, color: &str) {
        for gn in self.g_notes_at_cursor() {
            if self.stave_note_of(gn).is_some() {
                self.colors.entry(gn).or_default().whole = (!color.is_empty()).then(|| color.to_string());
                self.apply_colors(gn);
            }
        }
    }

    /// Colours the head of each pitched note under the cursor with this MIDI pitch, and what
    /// VexFlow draws in that head's style (its accidental, dots and other modifiers on that key);
    /// the other heads of a chord keep theirs (TS `colorNoteByPitch`). An empty colour takes the
    /// head colour off again.
    pub fn color_note_by_pitch(&mut self, midi_pitch: i32, color: &str) {
        for gn in self.g_notes_at_cursor() {
            if self.stave_note_of(gn).is_some() && self.midi_pitch(gn) == midi_pitch {
                self.colors.entry(gn).or_default().head = (!color.is_empty()).then(|| color.to_string());
                self.apply_colors(gn);
            }
        }
    }

    /// Takes every colour off, restoring the styles the layout gave the notes.
    pub fn clear_colors(&mut self) {
        let originals = std::mem::take(&mut self.originals);
        self.colors.clear();
        let g = self.graphic_mut();
        for (id, original) in originals {
            restore_styles(g, id, &original);
        }
    }

    /// Re-styles the stave note of `gn` from its original styles and the colours of every
    /// graphical note drawn with it.
    fn apply_colors(&mut self, gn: GraphicalNoteIx) {
        let Some((id, _)) = self.stave_note_of(gn) else { return };
        let on_note: Vec<(GraphicalNoteIx, usize, NoteColor)> = self
            .colors
            .iter()
            .filter_map(|(&other, c)| {
                let (other_id, index) = self.stave_note_of(other)?;
                (other_id == id).then(|| (other, index, c.clone()))
            })
            .collect();
        if !self.originals.contains_key(&id) {
            let note = &self.graphic().vf[id];
            let sn = note.stave_note().expect("stave_note_of checked");
            let original = OriginalStyles {
                heads: sn.note_heads.iter().map(|h| h.element.style.clone()).collect(),
                stem: note.stem.as_ref().and_then(|s| s.get_style().cloned()),
                flag: sn.flag_style.clone(),
            };
            self.originals.insert(id, original);
        }
        let original = self.originals[&id].clone();
        let g = self.graphic_mut();
        restore_styles(g, id, &original);
        for (other, _, c) in &on_note {
            if let Some(color) = &c.whole {
                GraphicalNote::set_color(g, *other, color);
            }
        }
        for (_, index, c) in &on_note {
            if let Some(color) = &c.head {
                StaveNote::set_key_style(&mut g.vf[id], *index, Some(style_of(color)));
            }
        }
        if on_note.iter().all(|(_, _, c)| c.whole.is_none() && c.head.is_none()) {
            self.originals.remove(&id);
            for (other, _, _) in on_note {
                self.colors.shift_remove(&other);
            }
        }
    }

    // ------------------------------------------------------------------ wrong-note overlay

    /// Marks `midi_pitch` as wrongly played: an ellipse on the staff of the closest head under
    /// the cursor, shifted by half a stave space per diatonic step (TS `showWrongNoteOverlay`).
    /// Nothing happens without a pitched note under the cursor.
    pub fn show_wrong_note_overlay(&mut self, midi_pitch: i32) {
        let refs: Vec<NoteBox> = self.note_boxes_at_cursor();
        let Some(first) = refs.first() else { return };
        let closest = refs.iter().fold(first, |best, r| {
            if (r.midi_pitch - midi_pitch).abs() < (best.midi_pitch - midi_pitch).abs() { r } else { best }
        });
        let g = self.graphic();
        let (id, index) = self.stave_note_of(closest.note).expect("note_box checked");
        let note = &g.vf[id];
        let head = &note.stave_note().expect("note_box checked").note_heads[index];
        let stave = &g.vf[head.stave.or(note.stave).expect("note_box checked")];
        let key = self.key_signature_fifths();
        let d_diff = midi_to_visual_diatonic(midi_pitch, key) - midi_to_visual_diatonic(closest.midi_pitch, key);
        let line_spacing = stave.get_y_for_line(1.0) - stave.get_y_for_line(0.0);
        let overlay = WrongNoteOverlay {
            midi_pitch,
            page: closest.page,
            cx: NoteHead::head(head).x + head.x_shift,
            cy: NoteHead::head(head).y - d_diff as f64 * (line_spacing / 2.0),
            rx: 6.0,
            ry: 4.5,
            fill: OVERLAY_FILL,
            opacity: OVERLAY_OPACITY,
        };
        self.overlays.insert(midi_pitch, overlay);
    }

    pub fn remove_wrong_note_overlay(&mut self, midi_pitch: i32) {
        self.overlays.shift_remove(&midi_pitch);
    }

    pub fn remove_all_wrong_note_overlays(&mut self) {
        self.overlays.clear();
    }

    /// The overlays shown, in the order they were added; [`Score::draw_page`] draws them.
    pub fn wrong_note_overlays(&self) -> impl Iterator<Item = &WrongNoteOverlay> {
        self.overlays.values()
    }
}

/// The id of an `openGroup("stavenote", id)` call.
fn stave_note_group_id(call: &Call) -> Option<&str> {
    match (call.name.as_str(), call.args.first(), call.args.get(1)) {
        ("openGroup", Some(Arg::Str(class)), Some(Arg::Str(id))) if class == "stavenote" => Some(id),
        _ => None,
    }
}

/// The index of the `closeGroup` that closes the group opened at `open`.
fn matching_close(calls: &[Call], open: usize) -> usize {
    let mut depth = 0;
    for (i, call) in calls.iter().enumerate().skip(open) {
        match call.name.as_str() {
            "openGroup" => depth += 1,
            "closeGroup" => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    calls.len() - 1
}

fn recording_page_context(_page_number: f64) -> Box<dyn PageContext> {
    let mut rc = RecordingContext::new();
    rc.record_attributes = true;
    Box::new(rc)
}

fn restore_styles(g: &mut GraphicalMusicSheet, id: NoteId, original: &OriginalStyles) {
    let note = &mut g.vf[id];
    for (i, style) in original.heads.iter().enumerate() {
        StaveNote::set_key_style(note, i, style.clone());
    }
    StaveNote::set_stem_style(note, original.stem.clone());
    StaveNote::set_flag_style(note, original.flag.clone());
}

/// The overlay ellipse as four cubic Béziers (the usual 0.5523 circle constant).
fn draw_overlay(o: &WrongNoteOverlay, ctx: &mut dyn RenderContext) {
    const K: f64 = 0.552_284_749_830_793_4;
    let (kx, ky) = (o.rx * K, o.ry * K);
    ctx.open_group(Some("wrong-note-overlay"), None, None);
    ctx.save();
    ctx.set_fill_style(&format!("rgba(239, 68, 68, {})", o.opacity));
    ctx.begin_path();
    ctx.move_to(o.cx + o.rx, o.cy);
    ctx.bezier_curve_to(o.cx + o.rx, o.cy + ky, o.cx + kx, o.cy + o.ry, o.cx, o.cy + o.ry);
    ctx.bezier_curve_to(o.cx - kx, o.cy + o.ry, o.cx - o.rx, o.cy + ky, o.cx - o.rx, o.cy);
    ctx.bezier_curve_to(o.cx - o.rx, o.cy - ky, o.cx - kx, o.cy - o.ry, o.cx, o.cy - o.ry);
    ctx.bezier_curve_to(o.cx + kx, o.cy - o.ry, o.cx + o.rx, o.cy - ky, o.cx + o.rx, o.cy);
    ctx.close_path();
    ctx.fill();
    ctx.restore();
    ctx.close_group();
}
