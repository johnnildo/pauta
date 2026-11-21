//! Port of `src/OpenSheetMusicDisplay/Cursor.ts` (OSMD 1.9.7).
//!
//! The iteration methods that take a [`MusicSheet`] (`next`, `previous`, `reset`, ...) are
//! OSMD's for a hidden cursor: OSMD's `update()` returns at once while the cursor is hidden,
//! so they leave out the `update()` call. The `*_and_update` variants and [`Cursor::show`] take
//! the [`GraphicalMusicSheet`] and are OSMD's methods in full: `update()` positions the cursor
//! image and, while the cursor is shown, can move the iterator (the empty-position fallbacks).
//!
//! The cursor image is not a DOM `<img>` here but [`CursorImage`]: the position and size OSMD
//! writes into the element's style and attributes, and the gradient `updateStyle` paints
//! ([`CursorImageStyle`]); the app draws it. Left out: the DOM element and container
//! switching, `scrollIntoView` for `follow`, `Dispose`. `OpenSheetMusicDisplay.zoom` is an
//! argument.

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_system::MusicSystem;
use crate::musical_score::ix::*;
use crate::musical_score::music_parts::{MusicPartManager, MusicPartManagerIterator};
use crate::musical_score::music_sheet::MusicSheet;
use crate::open_sheet_music_display::osmd_options::{CursorOptions, CursorType};

/// What OSMD writes into the cursor `<img>`: `style.top`/`style.left` (px), the `height` and
/// `width` attributes (unsigned integers), `style.display` and `style.zIndex`.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorImage {
    pub top: f64,
    pub left: f64,
    pub height: u32,
    pub width: u32,
    /// `style.display` is not `"none"`.
    pub display: bool,
    pub z_index: String,
    /// The image `updateStyle` painted (`src`); `None` before the first update.
    pub style: Option<CursorImageStyle>,
}

/// The 1 px high gradient `updateStyle` paints on a canvas `width` wide: `fillRect(0, 0,
/// fill_width, 1)` with `globalAlpha = alpha` and a linear gradient over the canvas width.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorImageStyle {
    /// The canvas width (`cursorElement.width`).
    pub width: u32,
    /// The width of the filled rectangle (`newWidth`, not truncated).
    pub fill_width: f64,
    pub alpha: f64,
    /// `addColorStop(offset, color)` calls, in order.
    pub color_stops: Vec<(f64, String)>,
}

#[derive(Clone, Debug)]
pub struct Cursor {
    iterator: Option<MusicPartManagerIterator>,
    pub hidden: bool,
    pub current_page_number: usize,
    skip_invisible_notes: bool,
    pub cursor_options: CursorOptions,
    cursor_options_rendered: Option<CursorOptions>,
    /// The layer without a page background colour: `-1` when following, else `-2`.
    pub wanted_z_index: String,
    pub image: CursorImage,
}

impl Default for Cursor {
    fn default() -> Self {
        Cursor::new()
    }
}

impl Cursor {
    /// A cursor with OSMD's default options (`setOptions` without `cursorsOptions`).
    pub fn new() -> Cursor {
        Cursor::with_options(CursorOptions {
            r#type: CursorType::Standard,
            color: "#33e02f".to_string(),
            alpha: 0.5,
            follow: true,
        })
    }

    /// `new Cursor(container, osmd, cursorOptions)`.
    pub fn with_options(cursor_options: CursorOptions) -> Cursor {
        let wanted_z_index = if cursor_options.follow { "-1" } else { "-2" }.to_string();
        Cursor {
            iterator: None,
            hidden: true,
            current_page_number: 1,
            skip_invisible_notes: true,
            cursor_options,
            cursor_options_rendered: None,
            image: CursorImage {
                top: 0.0,
                left: 0.0,
                height: 0,
                width: 0,
                display: true,
                z_index: wanted_z_index.clone(),
                style: None,
            },
            wanted_z_index,
        }
    }

    pub fn adjust_to_background_color(&mut self, page_background_color: Option<&str>) {
        let z_index = match page_background_color {
            None | Some("") => self.wanted_z_index.clone(),
            Some(_) => "1".to_string(),
        };
        self.image.z_index = z_index;
    }

    /// `init` for a hidden cursor: resets and hides.
    pub fn init(&mut self, sheet: &mut MusicSheet) {
        self.reset(sheet);
        self.hidden = true;
        self.hide();
    }

    /// `init(manager, graphic)`: resets (positioning the image if the cursor was shown) and hides.
    pub fn init_with_graphic(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.reset_and_update(g, zoom);
        self.hidden = true;
        self.hide();
    }

    /// Makes the cursor visible and positions it.
    pub fn show(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.hidden = false;
        self.update(g, zoom);
        let background = g.sheet.rules.page_background_color.clone();
        self.adjust_to_background_color(background.as_deref());
    }

    /// Creates a new iterator from the start of the drawn measure range
    /// (`EngravingRules.MinMeasureToDrawIndex`..`MaxMeasureToDrawIndex`).
    pub fn reset_iterator(&mut self, sheet: &mut MusicSheet) {
        if sheet.source_measures.is_empty() {
            return; // OSMD logs "sheet or measures were null/undefined"
        }
        let last_sheet_measure_index = (sheet.source_measures.len() - 1) as f64;
        let start = sheet.rules.min_measure_to_draw_index.min(last_sheet_measure_index);
        let end = sheet.rules.max_measure_to_draw_index.min(last_sheet_measure_index);
        if (sheet.source_measures.len() as f64) > start {
            let ts = sheet.source_measures[start as usize].absolute_timestamp;
            sheet.set_selection_start(ts);
        }
        if (sheet.source_measures.len() as f64) > end {
            let last = &sheet.source_measures[end as usize];
            sheet.selection_end = Some(Fraction::plus(last.absolute_timestamp, last.duration));
        }
        let mut iterator = MusicPartManager::get_iterator(sheet, None);
        // the iterator would otherwise start with the default
        iterator.skip_invisible_notes = self.skip_invisible_notes;
        self.iterator = Some(iterator);
    }

    fn get_staff_entry_from_voice_entry(
        g: &GraphicalMusicSheet,
        voice_entry: VoiceEntryIx,
    ) -> Option<GraphicalStaffEntryIx> {
        let sheet = &g.sheet;
        let sse = sheet.voice_entry(voice_entry).parent_source_staff_entry.expect("voice entry without staff entry");
        let source_staff_entry = sheet.source_staff_entry(sse);
        let container = source_staff_entry.vertical_container_parent.expect("staff entry without vertical container");
        let measure_index = sheet.source_measure(sheet.vertical_container(container).parent_measure).measure_list_index;
        let staff = source_staff_entry.parent_staff.expect("staff entry without staff");
        let staff_index = sheet.staff(staff).id_in_music_sheet.expect("Staff.idInMusicSheet set by fillStaffList");
        g.find_graphical_staff_entry_from_measure_list(staff_index, measure_index, sse)
    }

    /// Moves the cursor image to the iterator's position (e.g. after `next`). While the cursor
    /// is shown, positions without visible entries make it step the iterator back and forth.
    pub fn update(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        if self.hidden {
            return;
        }
        self.update_current_page(g);
        let mut voice_entries = self.iterator().current_visible_voice_entries(&g.sheet, None);
        let mut current_measure_index = self.iterator().current_measure_index();
        let mut x = 0.0;
        let music_system: Option<MusicSystemIx>;
        if voice_entries.is_empty() && !self.iterator().front_reached() && !self.iterator().end_reached() {
            // e.g. the note here is in an instrument that is now invisible (OSMD #1312)
            self.iterator.as_mut().expect("Cursor.init() before use").move_to_previous(&mut g.sheet);
            voice_entries = self.iterator().current_visible_voice_entries(&g.sheet, None);
            self.iterator.as_mut().expect("Cursor.init() before use").move_to_next(&mut g.sheet);
        }
        if self.iterator().front_reached() && voice_entries.is_empty() {
            // the start of the first measure, before the first note
            self.iterator.as_mut().expect("Cursor.init() before use").move_to_next(&mut g.sheet);
            let first_visible_measure = self.find_visible_graphical_measure(g, self.iterator().current_measure_index());
            let first_visible_measure = first_visible_measure.expect("Cursor.update: no visible measure");
            x = g.boxes[g[first_visible_measure].position_and_shape].absolute_position().x;
            music_system = g[first_visible_measure].parent_music_system;
            self.iterator.as_mut().expect("Cursor.init() before use").move_to_previous(&mut g.sheet);
        } else if self.iterator().end_reached()
            || self.iterator().current_voice_entries().is_none()
            || voice_entries.is_empty()
        {
            // the end of the last measure, after the last note
            self.iterator.as_mut().expect("Cursor.init() before use").move_to_previous(&mut g.sheet);
            current_measure_index = self.iterator().current_measure_index();
            let last_visible_measure = self.find_visible_graphical_measure(g, self.iterator().current_measure_index());
            let last_visible_measure = last_visible_measure.expect("Cursor.update: no visible measure");
            let bb = &g.boxes[g[last_visible_measure].position_and_shape];
            x = bb.absolute_position().x + bb.size().width;
            music_system = g[last_visible_measure].parent_music_system;
            self.iterator.as_mut().expect("Cursor.init() before use").move_to_next(&mut g.sheet);
        } else if self.current_measure_is_reduced_to_multi_rest(&g.sheet) {
            let multi_rest_g_measure = self
                .find_visible_graphical_measure(g, self.iterator().current_measure_index())
                .expect("Cursor.update: no visible measure");
            let m = &g[multi_rest_g_measure];
            let parent = m.parent_source_measure.expect("multi-rest measure without source measure");
            let total_rest_measures = g.sheet.source_measure(parent).multiple_rest_measures.unwrap_or(f64::NAN);
            let current = self.iterator().current_measure().expect("current measure");
            let current_rest_measure_number = g.sheet.source_measure(current).multiple_rest_measure_number as f64;
            let progress_ratio = current_rest_measure_number / (total_rest_measures + 1.0);
            let bb = &g.boxes[m.position_and_shape];
            let effective_width = bb.size().width - m.begin_instructions_width;
            x = bb.absolute_position().x + m.begin_instructions_width + progress_ratio * effective_width;
            music_system = m.parent_music_system;
        } else {
            let mut gse_arr: Vec<GraphicalStaffEntryIx> =
                voice_entries.iter().filter_map(|&ve| Self::get_staff_entry_from_voice_entry(g, ve)).collect();
            // `undefined` entries go last without being compared (V8); the comparator never
            // returns 0, so with equal x the later entry comes first
            v8_sort_small(&mut gse_arr, |&a, &b| {
                let ax = g.boxes[g[a].position_and_shape].absolute_position().x;
                let bx = g.boxes[g[b].position_and_shape].absolute_position().x;
                if ax <= bx { -1.0 } else { 1.0 }
            });
            match gse_arr.first() {
                Some(&gse) => {
                    x = g.boxes[g[gse].position_and_shape].absolute_position().x;
                    music_system = g[g[gse].parent_measure].parent_music_system;
                }
                None => music_system = None,
            }
        }
        let Some(music_system) = music_system else { return };
        if g[music_system].staff_lines.is_empty() {
            return;
        }
        let system_y = g.boxes[g[music_system].position_and_shape].absolute_position().y;
        let first_staff_line = g[music_system].staff_lines[0];
        let y = system_y + g.boxes[g[first_staff_line].position_and_shape].relative_position().y;
        let mut end_y = system_y;
        let bottom_staffline = *g[music_system].staff_lines.last().expect("checked above");
        end_y +=
            g.boxes[g[bottom_staffline].position_and_shape].relative_position().y + g[bottom_staffline].staff_height;
        let height = end_y - y;
        let Some(visible_measure) = self.find_visible_graphical_measure(g, current_measure_index) else {
            return;
        };
        let measure_position_and_shape = g[visible_measure].position_and_shape;
        self.update_width_and_style(g, measure_position_and_shape, x, y, height, zoom);
        self.image.display = true;
    }

    fn current_measure_is_reduced_to_multi_rest(&self, sheet: &MusicSheet) -> bool {
        let m = self.iterator().current_measure().expect("Cursor.update: iterator without current measure");
        sheet.source_measure(m).is_reduced_to_multi_rest
    }

    /// OSMD ignores `measure_index` and looks at the iterator's current measure.
    fn find_visible_graphical_measure(
        &self,
        g: &GraphicalMusicSheet,
        _measure_index: usize,
    ) -> Option<GraphicalMeasureIx> {
        for i in 0..g.number_of_staves {
            let Some(measure) = g.find_graphical_measure(self.iterator().current_measure_index(), i) else {
                continue;
            };
            let staff = g[measure].parent_staff.expect("measure without ParentStaff");
            if g.sheet.staff(staff).is_visible(&g.sheet) {
                return Some(measure);
            }
        }
        None
    }

    pub fn update_width_and_style(
        &mut self,
        g: &GraphicalMusicSheet,
        measure_position_and_shape: BoundingBoxIx,
        x: f64,
        y: f64,
        height: f64,
        zoom: f64,
    ) {
        let bb = &g.boxes[measure_position_and_shape];
        let new_width = match self.cursor_options.r#type {
            CursorType::ThinLeft => {
                self.image.top = y * 10.0 * zoom;
                self.image.left = (x - 1.5) * 10.0 * zoom;
                self.image.height = js_unsigned_long(height * 10.0 * zoom);
                5.0 * zoom
            }
            CursorType::ShortThinTopLeft => {
                self.image.top = (y - 2.5) * 10.0 * zoom;
                self.image.left = x * 10.0 * zoom;
                self.image.height = js_unsigned_long(1.5 * 10.0 * zoom);
                5.0 * zoom
            }
            CursorType::CurrentArea => {
                self.image.top = bb.absolute_position().y * 10.0 * zoom;
                self.image.left = bb.absolute_position().x * 10.0 * zoom;
                self.image.height = js_unsigned_long(height * 10.0 * zoom);
                bb.size().width * 10.0 * zoom
            }
            CursorType::CurrentAreaLeft => {
                self.image.top = bb.absolute_position().y * 10.0 * zoom;
                self.image.left = bb.absolute_position().x * 10.0 * zoom;
                self.image.height = js_unsigned_long(height * 10.0 * zoom);
                (x - bb.absolute_position().x) * 10.0 * zoom
            }
            CursorType::Standard => {
                self.image.top = y * 10.0 * zoom;
                self.image.left = (x - 1.5) * 10.0 * zoom;
                self.image.height = js_unsigned_long(height * 10.0 * zoom);
                3.0 * 10.0 * zoom
            }
        };
        self.image.width = js_unsigned_long(new_width);
        // OSMD compares with a clone of the options, which is never identical: the style is
        // repainted on every update
        self.update_style(new_width, None);
    }

    pub fn hide(&mut self) {
        self.image.display = false;
        self.hidden = true;
    }

    /// To the previous visible entry (hidden cursor: no `update`).
    pub fn previous(&mut self, sheet: &mut MusicSheet) {
        self.iterator_mut().move_to_previous_visible_voice_entry(sheet, false);
    }

    /// To the next visible entry (`moveToNext` would not skip hidden parts; hidden cursor: no
    /// `update`).
    pub fn next(&mut self, sheet: &mut MusicSheet) {
        self.iterator_mut().move_to_next_visible_voice_entry(sheet, false);
    }

    /// Back to the start (of the sheet or the selection; hidden cursor: no `update`).
    pub fn reset(&mut self, sheet: &mut MusicSheet) {
        self.reset_iterator(sheet);
    }

    /// `previous()`.
    pub fn previous_and_update(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.previous(&mut g.sheet);
        self.update(g, zoom);
    }

    /// `next()`.
    pub fn next_and_update(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.next(&mut g.sheet);
        self.update(g, zoom);
    }

    /// `reset()`.
    pub fn reset_and_update(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.reset_iterator(&mut g.sheet);
        self.update(g, zoom);
    }

    /// Repaints the gradient (`updateStyle(width, cursorOptions)`).
    fn update_style(&mut self, width: f64, cursor_options: Option<CursorOptions>) {
        if let Some(options) = cursor_options {
            self.cursor_options = options;
        }
        let color = self.cursor_options.color.clone();
        let color_stops = match self.cursor_options.r#type {
            CursorType::ThinLeft
            | CursorType::ShortThinTopLeft
            | CursorType::CurrentArea
            | CursorType::CurrentAreaLeft => {
                vec![(1.0, color)]
            }
            CursorType::Standard => {
                vec![(0.0, "white".to_string()), (0.2, color.clone()), (0.8, color), (1.0, "white".to_string())]
            }
        };
        self.image.style = Some(CursorImageStyle {
            width: self.image.width,
            fill_width: width,
            alpha: self.cursor_options.alpha,
            color_stops,
        });
        self.cursor_options_rendered = Some(self.cursor_options.clone());
    }

    pub fn iterator(&self) -> &MusicPartManagerIterator {
        self.iterator.as_ref().expect("Cursor.init() before use")
    }

    pub fn iterator_mut(&mut self) -> &mut MusicPartManagerIterator {
        self.iterator.as_mut().expect("Cursor.init() before use")
    }

    /// `cursor.iterator = previousIterator` (`enableOrDisableCursors` restoring a position).
    pub fn set_iterator(&mut self, iterator: Option<MusicPartManagerIterator>) {
        self.iterator = iterator;
    }

    pub fn has_iterator(&self) -> bool {
        self.iterator.is_some()
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// The visible voice entries under the cursor, of all instruments or one.
    pub fn voices_under_cursor(&self, sheet: &MusicSheet, instrument: Option<InstrumentIx>) -> Vec<VoiceEntryIx> {
        self.iterator().current_visible_voice_entries(sheet, instrument)
    }

    pub fn notes_under_cursor(&self, sheet: &MusicSheet, instrument: Option<InstrumentIx>) -> Vec<NoteIx> {
        self.voices_under_cursor(sheet, instrument)
            .into_iter()
            .flat_map(|ve| sheet.voice_entry(ve).notes.iter().copied())
            .collect()
    }

    /// The graphical notes under the cursor (`rules.GNote` of each note; `None` where a note has
    /// no graphical note, OSMD's `undefined`).
    pub fn g_notes_under_cursor(
        &self,
        g: &GraphicalMusicSheet,
        instrument: Option<InstrumentIx>,
    ) -> Vec<Option<GraphicalNoteIx>> {
        self.notes_under_cursor(&g.sheet, instrument).into_iter().map(|n| GraphicalNote::from_note(g, n)).collect()
    }

    /// The page the cursor is on (the first page whose last system ends after the cursor), or 1.
    pub fn update_current_page(&mut self, g: &GraphicalMusicSheet) -> usize {
        let mut timestamp = self.iterator().current_time_stamp;
        if timestamp.real_value() < 0.0 {
            timestamp = Fraction::new(0.0, 0.0, 0.0, true);
        }
        for &page in &g.music_pages {
            let last_system = *g[page].music_systems.last().expect("page without systems");
            let last_system_timestamp = MusicSystem::get_systems_last_time_stamp(g, last_system);
            // gt: a system's last timestamp is the first of the next page
            if last_system_timestamp.gt(&timestamp) {
                let new_page_number = g[page].page_number.expect("page without PageNumber") as usize;
                // OSMD moves the cursor element to the new page's container here
                self.current_page_number = new_page_number;
                return new_page_number;
            }
        }
        1
    }

    pub fn skip_invisible_notes(&self) -> bool {
        self.skip_invisible_notes
    }

    pub fn set_skip_invisible_notes(&mut self, value: bool) {
        self.skip_invisible_notes = value;
        self.iterator_mut().skip_invisible_notes = value;
    }

    /// Steps until the measure changes (or time stops advancing); hidden cursor.
    pub fn next_measure(&mut self, sheet: &mut MusicSheet) {
        self.next_measure_with(sheet, &mut |c, s| c.next(s));
    }

    /// Steps back into the previous measure, then to its start; hidden cursor.
    pub fn previous_measure(&mut self, sheet: &mut MusicSheet) {
        self.previous_measure_with(sheet, &mut |c, s| c.previous(s));
    }

    /// `nextMeasure()`.
    pub fn next_measure_and_update(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.next_measure_with(g, &mut |c, g| c.next_and_update(g, zoom));
    }

    /// `previousMeasure()`.
    pub fn previous_measure_and_update(&mut self, g: &mut GraphicalMusicSheet, zoom: f64) {
        self.previous_measure_with(g, &mut |c, g| c.previous_and_update(g, zoom));
    }

    fn next_measure_with<T>(&mut self, host: &mut T, next: &mut dyn FnMut(&mut Cursor, &mut T)) {
        let start_measure = self.iterator().current_measure();
        let mut previous_time = self.iterator().current_time_stamp.real_value();
        next(self, host);
        let mut iterations = 0;
        // guards against an endless loop (not expected)
        while self.iterator().current_measure() == start_measure
            && self.iterator().current_time_stamp.real_value() != previous_time
            && iterations < 999
        {
            previous_time = self.iterator().current_time_stamp.real_value();
            next(self, host);
            iterations += 1;
        }
    }

    fn previous_measure_with<T>(&mut self, host: &mut T, previous: &mut dyn FnMut(&mut Cursor, &mut T)) {
        let start_measure = self.iterator().current_measure();
        let mut previous_time = self.iterator().current_time_stamp.real_value();
        previous(self, host);
        let mut iterations = 0;
        while self.iterator().current_measure() == start_measure
            && self.iterator().current_time_stamp.real_value() != previous_time
            && iterations < 999
        {
            previous_time = self.iterator().current_time_stamp.real_value();
            previous(self, host);
            iterations += 1;
        }
        iterations = 0;
        while self.iterator().current_relative_in_measure_timestamp().real_value() != 0.0 && iterations < 999 {
            previous(self, host);
            iterations += 1;
        }
    }
}

/// WebIDL `unsigned long` conversion (`img.width = x`): truncate toward zero, modulo 2^32;
/// NaN and infinities become 0.
fn js_unsigned_long(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    x.trunc().rem_euclid(4294967296.0) as u32
}

/// V8's `Array.prototype.sort` for fewer than 64 elements (one run of its TimSort: the initial
/// run, reversed if strictly descending, then binary insertion). Reproduces the order an
/// inconsistent comparator (one that never returns 0) produces.
pub(crate) fn v8_sort_small<T: Copy>(a: &mut [T], mut compare: impl FnMut(&T, &T) -> f64) {
    let high = a.len();
    if high < 2 {
        return;
    }
    assert!(high < 64, "v8_sort_small: {high} elements need TimSort's merges");
    // CountAndMakeRun
    let mut run_length = 2;
    let is_descending = compare(&a[1], &a[0]) < 0.0;
    let mut previous = a[1];
    for &current in &a[2..high] {
        let order = compare(&current, &previous);
        if is_descending {
            if order >= 0.0 {
                break;
            }
        } else if order < 0.0 {
            break;
        }
        previous = current;
        run_length += 1;
    }
    if is_descending {
        a[..run_length].reverse();
    }
    // BinaryInsertionSort
    for start in run_length..high {
        let pivot = a[start];
        let (mut left, mut right) = (0, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if compare(&pivot, &a[mid]) < 0.0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        a.copy_within(left..start, left + 1);
        a[left] = pivot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::PointF2D;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_page::GraphicalMusicPage;
    use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
    use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use crate::musical_score::voice_data::expressions::OctaveEnum;
    use crate::musical_score::voice_data::instructions::clef_instruction::{ClefEnum, ClefInstruction};
    use crate::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};

    const TWO_MEASURES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1"><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
<part id="P1">
<measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>
<clef><sign>G</sign><line>2</line></clef></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>
<note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note></measure>
<measure number="2">
<note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>
<note><pitch><step>F</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note></measure>
</part></score-partwise>"#;

    /// Loads [`TWO_MEASURES`] and lays it out by hand: page 1 > system at (5, 10) > staff line at
    /// (0, 2) > measure i at x 20 i (20 wide) > staff entry j at x 3 + 10 j, with graphical
    /// voice entries and notes.
    fn laid_out() -> OpenSheetMusicDisplay {
        let mut osmd = OpenSheetMusicDisplay::new();
        osmd.load(LoadContent::Str(TWO_MEASURES), "t").unwrap();
        let g = osmd.graphic_sheet_mut().unwrap();
        // drop what load()'s initialize prepared; the layout below is by hand
        g.initialize();
        let staff = g.sheet.staves[0];
        let page = GraphicalMusicPage::create(g);
        g.music_pages.push(page);
        g[page].page_number = Some(1.0);
        let system = MusicSystem::create(g, 0);
        g[system].parent = Some(page);
        g[page].music_systems.push(system);
        let (page_bb, system_bb) = (g[page].position_and_shape, g[system].position_and_shape);
        g.boxes.set_parent(system_bb, page_bb);
        g.boxes[system_bb].set_relative_position(PointF2D::new(5.0, 10.0));
        let staff_line = StaffLine::create(g, system, staff);
        g[system].staff_lines.push(staff_line);
        let sl_bb = g[staff_line].position_and_shape;
        g.boxes[sl_bb].set_relative_position(PointF2D::new(0.0, 2.0));
        let clef = ClefInstruction::new(ClefEnum::G, 0.0, 2.0);
        for i in 0..2 {
            let sm = SourceMeasureIx::new(i);
            let m = GraphicalMeasure::create(g, MeasureKind::Normal, Some(staff), Some(sm), Some(staff_line));
            g[m].parent_music_system = Some(system);
            let m_bb = g[m].position_and_shape;
            g.boxes[m_bb].set_relative_position(PointF2D::new(20.0 * i as f64, 0.0));
            g.boxes[m_bb].set_border_right(20.0);
            g[staff_line].measures.push(m);
            g[system].graphical_measures.push(vec![m]);
            g.measure_list.push(vec![Some(m)]);
            let containers = g.sheet.source_measures[i].vertical_source_staff_entry_containers.clone();
            for (j, vc) in containers.into_iter().enumerate() {
                let sse = g.sheet.vertical_container(vc).staff_entries[0].unwrap();
                let gse = GraphicalStaffEntry::create(g, m, Some(sse), None);
                g[m].staff_entries.push(gse);
                let bb = g[gse].position_and_shape;
                g.boxes[bb].set_relative_position(PointF2D::new(3.0 + 10.0 * j as f64, 0.0));
                for ve in g.sheet.source_staff_entry(sse).voice_entries.clone() {
                    let gve = GraphicalVoiceEntry::create(g, ve, Some(gse));
                    g[gse].graphical_voice_entries.push(gve);
                    for note in g.sheet.voice_entry(ve).notes.clone() {
                        let gn = GraphicalNote::create(g, note, gve, clef.clone(), OctaveEnum::None, None);
                        g[gve].notes.push(gn);
                    }
                }
            }
        }
        g.transform_relative_to_absolute_position();
        osmd
    }

    #[test]
    fn standard_cursor_follows_staff_entries_and_measure_ends() {
        let mut osmd = laid_out();
        let (cursor, g) = osmd.cursor_and_graphic().unwrap();
        cursor.reset_and_update(g, 1.0);
        assert!(!cursor.image.display);
        cursor.show(g, 1.0);
        // x 5 + 3, y 10 + 2, height = staff height 4
        assert_eq!(
            (cursor.image.left, cursor.image.top, cursor.image.height, cursor.image.width),
            (65.0, 120.0, 40, 30)
        );
        assert!(cursor.image.display);
        assert_eq!(cursor.image.z_index, "-1");
        let style = cursor.image.style.clone().unwrap();
        assert_eq!(style.color_stops.len(), 4);
        assert_eq!(style.alpha, 0.5);
        cursor.next_and_update(g, 2.0);
        assert_eq!((cursor.image.left, cursor.image.top, cursor.image.height), (330.0, 240.0, 80));
        for _ in 0..3 {
            cursor.next_and_update(g, 1.0);
        }
        // past the last note: the end of the last measure (x 5 + 20 + 20)
        assert!(cursor.iterator().end_reached());
        assert_eq!(cursor.image.left, 435.0);
        cursor.reset_and_update(g, 1.0);
        cursor.previous_and_update(g, 1.0);
        // before the first note: the start of the first measure, iterator back at the front
        assert!(cursor.iterator().front_reached());
        assert_eq!(cursor.image.left, 35.0);
        assert_eq!(cursor.update_current_page(g), 1);
        cursor.hide();
        assert!(!cursor.image.display && cursor.hidden());
    }

    #[test]
    fn cursor_types_and_graphical_notes_under_cursor() {
        let mut osmd = laid_out();
        let (cursor, g) = osmd.cursor_and_graphic().unwrap();
        cursor.cursor_options.r#type = CursorType::CurrentArea;
        cursor.show(g, 1.0);
        // the measure's box: x 5, y 12, 20 wide
        assert_eq!((cursor.image.left, cursor.image.top, cursor.image.width), (50.0, 120.0, 200));
        assert_eq!(cursor.image.style.clone().unwrap().color_stops, vec![(1.0, "#33e02f".to_string())]);
        cursor.cursor_options.r#type = CursorType::CurrentAreaLeft;
        cursor.next_and_update(g, 1.0);
        assert_eq!(cursor.image.width, 130);
        cursor.cursor_options.r#type = CursorType::ShortThinTopLeft;
        cursor.update(g, 1.0);
        assert_eq!(
            (cursor.image.left, cursor.image.top, cursor.image.height, cursor.image.width),
            (180.0, 95.0, 15, 5)
        );
        let g_notes = cursor.g_notes_under_cursor(g, None);
        let notes = cursor.notes_under_cursor(&g.sheet, None);
        assert_eq!(g_notes.len(), 1);
        assert_eq!(g[g_notes[0].unwrap()].source_note, notes[0]);
        g.sheet.rules.page_background_color = Some("#000000".to_string());
        cursor.show(g, 1.0);
        assert_eq!(cursor.image.z_index, "1");
    }

    #[test]
    fn unsigned_long_truncates_and_wraps() {
        assert_eq!(js_unsigned_long(12.9), 12);
        assert_eq!(js_unsigned_long(-0.5), 0);
        assert_eq!(js_unsigned_long(-1.0), u32::MAX);
        assert_eq!(js_unsigned_long(f64::NAN), 0);
    }

    #[test]
    fn v8_sort_with_never_equal_comparator() {
        // x positions; the comparator says "a first" when a.x <= b.x
        let cmp = |a: &(u8, f64), b: &(u8, f64)| if a.1 <= b.1 { -1.0 } else { 1.0 };
        let mut two = [(0, 1.0), (1, 1.0)];
        v8_sort_small(&mut two, cmp);
        assert_eq!(two.map(|e| e.0), [1, 0]);
        let mut three = [(0, 2.0), (1, 1.0), (2, 1.0)];
        v8_sort_small(&mut three, cmp);
        assert_eq!(three.map(|e| e.0), [2, 1, 0]);
        let mut asc = [(0, 1.0), (1, 2.0), (2, 0.5), (3, 2.0)];
        v8_sort_small(&mut asc, cmp);
        assert_eq!(asc.map(|e| e.0), [2, 0, 3, 1]);
    }
}
