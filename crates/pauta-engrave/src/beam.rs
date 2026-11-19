//! Port of `src/beam.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Lives in [`Vf::beams`].
//!
//! The patch's parts are all here: flat beams with `flat_beam_offset_per_beam`, the reset of the
//! stem extensions in `postFormat` (#1636), `Stem.WIDTH` at the beam end, and the
//! `openGroup('stem' | 'beam', ...)` groups in `draw`.
//!
//! `generateBeams`' `config` is [`BeamConfig`]; its type check of the groups (`group.multiply`)
//! is the type system's. JS's never-set `unbeamable` flag (checked in `draw`) is left out.

use std::collections::HashMap;

use crate::element::{Element, ElementStyle};
use crate::fraction::Fraction;
use crate::note::{Note, NoteKind};
use crate::render_context::RenderContext;
use crate::stem::Stem;
use crate::tables;
use crate::tuplet::Tuplet;
use crate::vex::{self, RuntimeError};
use crate::vf::{BeamId, NoteId, TupletId, Vf, VoiceId};

/// `beam.render_options`. Numeric options JS leaves `undefined` hold NaN.
#[derive(Clone, Debug, PartialEq)]
pub struct BeamRenderOptions {
    pub beam_width: f64,
    pub max_slope: f64,
    pub min_slope: f64,
    pub slope_iterations: f64,
    pub slope_cost: f64,
    pub show_stemlets: bool,
    pub stemlet_extension: f64,
    pub partial_beam_length: f64,
    pub flat_beams: bool,
    pub min_flat_beam_offset: f64,
    /// Set by `generateBeams` (`config.flat_beam_offset`) or OSMD; NaN while `undefined`.
    pub flat_beam_offset: f64,
    /// VexFlowPatch, set by OSMD (`EngravingRules.FlatBeamOffsetPerBeam`); NaN while `undefined`.
    pub flat_beam_offset_per_beam: f64,
    /// Set by `generateBeams` (`config.secondary_breaks`); NaN while `undefined`.
    pub secondary_break_ticks: f64,
}

impl Default for BeamRenderOptions {
    fn default() -> Self {
        BeamRenderOptions {
            beam_width: 5.0,
            max_slope: 0.25,
            min_slope: -0.25,
            slope_iterations: 20.0,
            slope_cost: 100.0,
            show_stemlets: false,
            stemlet_extension: 7.0,
            partial_beam_length: 10.0,
            flat_beams: false,
            min_flat_beam_offset: 15.0,
            flat_beam_offset: f64::NAN,
            flat_beam_offset_per_beam: f64::NAN,
            secondary_break_ticks: f64::NAN,
        }
    }
}

/// The `config` of `Beam.generateBeams(notes, config)`. `None`/`false` is an absent key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeamConfig {
    /// Empty: `[new Fraction(2, 8)]`.
    pub groups: Vec<Fraction>,
    pub stem_direction: Option<f64>,
    pub beam_rests: bool,
    pub beam_middle_only: bool,
    pub show_stemlets: bool,
    pub maintain_stem_directions: bool,
    /// A duration (`'8'`): secondary beams break after each such span.
    pub secondary_breaks: Option<String>,
    pub flat_beams: bool,
    pub flat_beam_offset: Option<f64>,
}

/// One entry of `getBeamLines`: `{ start, end, start_note }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamLine {
    pub start: f64,
    pub end: Option<f64>,
    pub start_note: NoteId,
}

const BEAM_LEFT: char = 'L';
const BEAM_RIGHT: char = 'R';
const BEAM_BOTH: char = 'B';

/// A beam in [`Vf::beams`].
#[derive(Clone, Debug, PartialEq)]
pub struct Beam {
    pub element: Element,
    pub ticks: f64,
    pub stem_direction: f64,
    pub post_formatted: bool,
    pub notes: Vec<NoteId>,
    pub beam_count: f64,
    pub break_on_indices: Vec<usize>,
    pub render_options: BeamRenderOptions,
    /// NaN until `postFormat`.
    pub slope: f64,
    /// NaN until `postFormat`.
    pub y_shift: f64,
}

fn ticks_of(duration: &str) -> f64 {
    tables::duration_to_ticks(duration).ok().flatten().expect("beam.js: bad duration")
}

/// `calculateStemDirection(notes)`: the notes' key lines against the middle line.
fn calculate_stem_direction(vf: &Vf, notes: &[NoteId]) -> f64 {
    let mut line_sum = 0.0;
    for &n in notes {
        if let Some(s) = vf[n].stave_note() {
            for key_prop in &s.key_props {
                line_sum += key_prop.line - 3.0;
            }
        }
    }
    if line_sum >= 0.0 { Stem::DOWN } else { Stem::UP }
}

fn get_stem_slope(vf: &Vf, first_note: NoteId, last_note: NoteId) -> f64 {
    let first_stem_tip_y = vf[first_note].get_stem_extents().top_y;
    let first_stem_x = vf[first_note].get_stem_x(vf);
    let last_stem_tip_y = vf[last_note].get_stem_extents().top_y;
    let last_stem_x = vf[last_note].get_stem_x(vf);
    (last_stem_tip_y - first_stem_tip_y) / (last_stem_x - first_stem_x)
}

/// `note.beam === null`: true for stemmable notes without a beam (others have no `beam`).
pub(crate) fn has_null_beam(note: &Note) -> bool {
    matches!(note.kind, NoteKind::Stave(_) | NoteKind::Ghost(_) | NoteKind::Tab(_)) && note.beam.is_none()
}

impl Beam {
    /// `Beam.getDefaultBeamGroups(time_sig)`.
    pub fn get_default_beam_groups(time_sig: Option<&str>) -> Vec<Fraction> {
        let time_sig = match time_sig {
            None | Some("") | Some("c") => "4/4",
            Some(t) => t,
        };
        let defaults: &[(&str, &[&str])] = &[
            ("1/2", &["1/2"]),
            ("2/2", &["1/2"]),
            ("3/2", &["1/2"]),
            ("4/2", &["1/2"]),
            ("1/4", &["1/4"]),
            ("2/4", &["1/4"]),
            ("3/4", &["1/4"]),
            ("4/4", &["1/4"]),
            ("1/8", &["1/8"]),
            ("2/8", &["2/8"]),
            ("3/8", &["3/8"]),
            ("4/8", &["2/8"]),
            ("1/16", &["1/16"]),
            ("2/16", &["2/16"]),
            ("3/16", &["3/16"]),
            ("4/16", &["2/16"]),
        ];

        match defaults.iter().find(|(k, _)| *k == time_sig) {
            Some((_, groups)) => groups
                .iter()
                .map(|g| {
                    let mut f = Fraction::default();
                    f.parse(g);
                    f
                })
                .collect(),
            None => {
                let mut parts = time_sig.split('/');
                let beat_total = vex::js_parse_int(parts.next().unwrap_or(""));
                let beat_value = vex::js_parse_int(parts.next().unwrap_or("undefined"));
                let triple_meter = beat_total % 3.0 == 0.0;
                if triple_meter {
                    vec![Fraction::new(3.0, beat_value)]
                } else if beat_value > 4.0 {
                    vec![Fraction::new(2.0, beat_value)]
                } else if beat_value <= 4.0 {
                    vec![Fraction::new(1.0, beat_value)]
                } else {
                    vec![Fraction::new(1.0, 4.0)]
                }
            }
        }
    }

    /// `Beam.applyAndGetBeams(voice, stem_direction, groups)`.
    pub fn apply_and_get_beams(
        vf: &mut Vf,
        voice: VoiceId,
        stem_direction: Option<f64>,
        groups: Option<&[Fraction]>,
    ) -> vex::Result<Vec<BeamId>> {
        Beam::apply_and_get_beams_ctx(vf, voice, stem_direction, groups, None)
    }

    /// `apply_and_get_beams` with the context of the notes' staves (see `generate_beams_ctx`).
    pub fn apply_and_get_beams_ctx(
        vf: &mut Vf,
        voice: VoiceId,
        stem_direction: Option<f64>,
        groups: Option<&[Fraction]>,
        ctx: Option<&mut dyn RenderContext>,
    ) -> vex::Result<Vec<BeamId>> {
        let notes = vf[voice].get_tickables().to_vec();
        let config = BeamConfig { groups: groups.map(<[Fraction]>::to_vec).unwrap_or_default(), stem_direction, ..BeamConfig::default() };
        Beam::generate_beams_ctx(vf, &notes, config, ctx)
    }

    /// `Beam.generateBeams(notes, config)`: groups the notes by `config.groups`, sets their stem
    /// directions, beams each group and re-places the tuplets among them.
    pub fn generate_beams(vf: &mut Vf, notes: &[NoteId], config: BeamConfig) -> vex::Result<Vec<BeamId>> {
        Beam::generate_beams_ctx(vf, notes, config, None)
    }

    /// `generate_beams` for notes whose staves have the context `ctx` (JS `stave.context`, which
    /// a TabNote measures its frets with again when its stem direction is set).
    pub fn generate_beams_ctx(
        vf: &mut Vf,
        notes: &[NoteId],
        mut config: BeamConfig,
        mut ctx: Option<&mut dyn RenderContext>,
    ) -> vex::Result<Vec<BeamId>> {
        if config.groups.is_empty() {
            config.groups = vec![Fraction::new(2.0, 8.0)];
        }
        let tick_groups: Vec<Fraction> = config
            .groups
            .iter()
            .map(|g| {
                let mut g = *g;
                g.multiply_n(tables::RESOLUTION, 1.0);
                g
            })
            .collect();

        let get_total_ticks = |vf: &Vf, group: &[NoteId]| {
            group.iter().fold(Fraction::new(0.0, 1.0), |memo, &n| {
                let mut t = vf[n].get_ticks();
                t.add(memo);
                t
            })
        };

        // createGroups
        let mut current_tick_group = 0;
        let mut note_groups: Vec<Vec<NoteId>> = Vec::new();
        let mut current_group: Vec<NoteId> = Vec::new();
        for &unprocessed_note in notes {
            let mut next_group = Vec::new();
            if vf[unprocessed_note].should_ignore_ticks() {
                note_groups.push(std::mem::take(&mut current_group));
                continue;
            }

            current_group.push(unprocessed_note);
            let mut ticks_per_group = tick_groups[current_tick_group];
            let total_ticks = get_total_ticks(vf, &current_group);

            let unbeamable = tables::duration_to_number(&vf[unprocessed_note].duration).expect("beam.js: bad duration") < 8.0;
            if unbeamable && vf[unprocessed_note].tuplet.is_some() {
                ticks_per_group.numerator *= 2.0;
            }

            let next_tick_group = |current: &mut usize| {
                if tick_groups.len() - 1 > *current {
                    *current += 1;
                } else {
                    *current = 0;
                }
            };
            if total_ticks.greater_than(ticks_per_group) {
                if !unbeamable {
                    next_group.push(current_group.pop().expect("just pushed"));
                }
                note_groups.push(std::mem::replace(&mut current_group, next_group));
                next_tick_group(&mut current_tick_group);
            } else if total_ticks.equals(ticks_per_group) {
                note_groups.push(std::mem::replace(&mut current_group, next_group));
                next_tick_group(&mut current_tick_group);
            }
        }
        if !current_group.is_empty() {
            note_groups.push(current_group);
        }

        // sanitizeGroups
        let mut sanitized_groups = Vec::new();
        for group in &note_groups {
            let mut temp_group = Vec::new();
            for (index, &note_id) in group.iter().enumerate() {
                let note = &vf[note_id];
                let is_first_or_last = index == 0 || index == group.len() - 1;
                let prev_note = index.checked_sub(1).map(|i| &vf[group[i]]);

                let breaks_on_each_rest = !config.beam_rests && note.is_rest();
                let breaks_on_first_or_last_rest = config.beam_rests && config.beam_middle_only && note.is_rest() && is_first_or_last;

                let mut break_on_stem_change = false;
                if let Some(prev_note) = prev_note
                    && config.maintain_stem_directions
                    && !note.is_rest()
                    && !prev_note.is_rest()
                {
                    break_on_stem_change = note.get_stem_direction() != prev_note.get_stem_direction();
                }

                let is_unbeamable_duration = vex::js_parse_int(&note.duration) < 8.0;
                let should_break = breaks_on_each_rest || breaks_on_first_or_last_rest || break_on_stem_change || is_unbeamable_duration;
                if should_break {
                    if !temp_group.is_empty() {
                        sanitized_groups.push(temp_group);
                    }
                    temp_group = if break_on_stem_change { vec![note_id] } else { Vec::new() };
                } else {
                    temp_group.push(note_id);
                }
            }
            if !temp_group.is_empty() {
                sanitized_groups.push(temp_group);
            }
        }
        let note_groups = sanitized_groups;

        // formatStems
        for group in &note_groups {
            let stem_direction = if config.maintain_stem_directions {
                group.iter().find(|&&n| !vf[n].is_rest()).map_or(Stem::UP, |&n| vf[n].get_stem_direction())
            } else if let Some(d) = config.stem_direction.filter(|&d| vex::truthy(d)) {
                d
            } else {
                calculate_stem_direction(vf, group)
            };
            for &note in group {
                Note::set_stem_direction_ctx(vf, note, Some(stem_direction), ctx.as_mut().map(|c| &mut **c as &mut dyn RenderContext))?;
            }
        }

        // getBeamGroups
        let quarter = ticks_of("4");
        let beamed_note_groups: Vec<&Vec<NoteId>> = note_groups
            .iter()
            .filter(|group| group.len() > 1 && group.iter().all(|&n| vf[n].get_intrinsic_ticks() < quarter))
            .collect();

        // getTuplets
        let mut all_tuplets: Vec<TupletId> = Vec::new();
        for group in &note_groups {
            let mut tuplet = None;
            for &note in group {
                if let Some(t) = vf[note].tuplet
                    && tuplet != Some(t)
                {
                    tuplet = Some(t);
                    all_tuplets.push(t);
                }
            }
        }

        let mut beams = Vec::new();
        for group in beamed_note_groups {
            let beam = Beam::new(vf, group, false)?;
            let ro = &mut vf[beam].render_options;
            if config.show_stemlets {
                ro.show_stemlets = true;
            }
            if let Some(d) = config.secondary_breaks.as_deref().filter(|d| !d.is_empty()) {
                ro.secondary_break_ticks = tables::duration_to_ticks(d)?.unwrap_or(f64::NAN);
            }
            if config.flat_beams {
                ro.flat_beams = true;
                ro.flat_beam_offset = config.flat_beam_offset.unwrap_or(f64::NAN);
            }
            beams.push(beam);
        }

        for tuplet in all_tuplets {
            let first = vf[tuplet].notes[0];
            let direction = if vf[first].stem_direction == Stem::DOWN { Tuplet::LOCATION_BOTTOM } else { Tuplet::LOCATION_TOP };
            vf[tuplet].set_tuplet_location(Some(direction))?;

            let bracketed = vf[tuplet].notes.iter().any(|&n| has_null_beam(&vf[n]));
            vf[tuplet].set_bracketed(bracketed);
        }

        Ok(beams)
    }

    /// `new Beam(notes, auto_stem)`: moves the beam into the arena and attaches it to the notes
    /// (setting their stem direction first with `auto_stem`).
    #[allow(clippy::new_ret_no_self)]
    pub fn new(vf: &mut Vf, notes: &[NoteId], auto_stem: bool) -> vex::Result<BeamId> {
        Beam::new_ctx(vf, notes, auto_stem, None)
    }

    /// `new Beam(notes, auto_stem)` on notes whose staves have the context `ctx` (see
    /// `generate_beams_ctx`).
    pub fn new_ctx(vf: &mut Vf, notes: &[NoteId], auto_stem: bool, mut ctx: Option<&mut dyn RenderContext>) -> vex::Result<BeamId> {
        let element = Element::with_type("Beam");
        if notes.len() == 1 {
            return Err(RuntimeError::new("BadArguments", "Too few notes for beam."));
        }
        let &first = notes.first().ok_or_else(|| RuntimeError::new("BadArguments", "No notes provided for beam."))?;

        let ticks = vf[first].get_intrinsic_ticks();
        if ticks >= ticks_of("4") {
            return Err(RuntimeError::new("BadArguments", "Beams can only be applied to notes shorter than a quarter note."));
        }

        let mut beam_stem_direction = Stem::UP;
        for &note in notes {
            if vf[note].has_stem() {
                beam_stem_direction = vf[note].get_stem_direction();
                break;
            }
        }

        let mut stem_direction = beam_stem_direction;
        if auto_stem && vf[first].get_category() == "stavenotes" {
            stem_direction = calculate_stem_direction(vf, notes);
        } else if auto_stem && vf[first].get_category() == "tabnotes" {
            let stem_weight = notes.iter().fold(0.0, |memo, &n| memo + vf[n].stem_direction);
            stem_direction = if stem_weight > -1.0 { Stem::UP } else { Stem::DOWN };
        }

        let id = vf.add_beam(Beam {
            element,
            ticks,
            stem_direction: beam_stem_direction,
            post_formatted: false,
            notes: notes.to_vec(),
            beam_count: f64::NAN,
            break_on_indices: Vec::new(),
            render_options: BeamRenderOptions::default(),
            slope: f64::NAN,
            y_shift: f64::NAN,
        });

        for &note in notes {
            if auto_stem {
                Note::set_stem_direction_ctx(vf, note, Some(stem_direction), ctx.as_mut().map(|c| &mut **c as &mut dyn RenderContext))?;
                vf[id].stem_direction = stem_direction;
            }
            vf[note].set_beam(Some(id));
        }

        vf[id].beam_count = vf[id].get_beam_count(vf);
        Ok(id)
    }

    /// `beam.notes`.
    pub fn get_notes(&self) -> &[NoteId] {
        &self.notes
    }

    /// `getBeamCount()`: the largest `beam_count` of the notes' glyphs (JS `reduce`, so an
    /// `undefined` count never wins).
    pub fn get_beam_count(&self, vf: &Vf) -> f64 {
        let counts =
            self.notes.iter().map(|&n| vf[n].glyph.as_ref().expect("beam.js getBeamCount: no glyph").beam_count.unwrap_or(f64::NAN));
        counts.reduce(|max, beam_count| if beam_count > max { beam_count } else { max }).expect("beam.js: no notes")
    }

    /// `breakSecondaryAt(indices)`.
    pub fn break_secondary_at(&mut self, indices: &[usize]) -> &mut Self {
        self.break_on_indices = indices.to_vec();
        self
    }

    /// `getSlopeY(x, first_x_px, first_y_px, slope)`.
    pub fn get_slope_y(x: f64, first_x_px: f64, first_y_px: f64, slope: f64) -> f64 {
        first_y_px + ((x - first_x_px) * slope)
    }

    /// `beam.slope`.
    pub fn get_slope(&self) -> f64 {
        self.slope
    }

    /// `beam.postFormatted`.
    pub fn is_post_formatted(&self) -> bool {
        self.post_formatted
    }

    pub fn set_style(&mut self, style: Option<ElementStyle>) {
        self.element.style = style;
    }

    pub fn get_style(&self) -> Option<&ElementStyle> {
        self.element.get_style()
    }

    /// `calculateSlope()`: the slope within `min_slope..max_slope` closest to half the stems'
    /// slope that needs the least stem extension.
    pub fn calculate_slope(vf: &mut Vf, beam: BeamId) {
        let b = &vf[beam];
        let notes = &b.notes;
        let stem_direction = b.stem_direction;
        let BeamRenderOptions { max_slope, min_slope, slope_iterations, slope_cost, .. } = b.render_options;

        let first_note = &vf[notes[0]];
        let initial_slope = get_stem_slope(vf, notes[0], notes[notes.len() - 1]);
        let increment = (max_slope - min_slope) / slope_iterations;
        let mut min_cost = f64::MAX;
        let mut best_slope = 0.0;
        let mut y_shift = 0.0;

        let mut slope = min_slope;
        while slope <= max_slope {
            let mut total_stem_extension = 0.0;
            let mut y_shift_temp = 0.0;

            for (i, &note_id) in notes.iter().enumerate().skip(1) {
                let note = &vf[note_id];
                let adjusted_stem_tip_y = Beam::get_slope_y(
                    note.get_stem_x(vf),
                    first_note.get_stem_x(vf),
                    first_note.get_stem_extents().top_y,
                    slope,
                ) + y_shift_temp;

                let stem_tip_y = note.get_stem_extents().top_y;
                if stem_tip_y * stem_direction < adjusted_stem_tip_y * stem_direction {
                    let diff = (stem_tip_y - adjusted_stem_tip_y).abs();
                    y_shift_temp += diff * -stem_direction;
                    total_stem_extension += diff * i as f64;
                } else {
                    total_stem_extension += (stem_tip_y - adjusted_stem_tip_y) * stem_direction;
                }
            }

            let ideal_slope = initial_slope / 2.0;
            let distance_from_ideal = (ideal_slope - slope).abs();
            let cost = slope_cost * distance_from_ideal + total_stem_extension.abs();
            if cost < min_cost {
                min_cost = cost;
                best_slope = slope;
                y_shift = y_shift_temp;
            }
            slope += increment;
        }

        let b = &mut vf[beam];
        b.slope = best_slope;
        b.y_shift = y_shift;
    }

    /// `calculateFlatSlope()`: slope 0; works out `flat_beam_offset` from the notes unless set.
    pub fn calculate_flat_slope(vf: &mut Vf, beam: BeamId) {
        let b = &vf[beam];
        let stem_direction = b.stem_direction;
        let BeamRenderOptions { beam_width, min_flat_beam_offset, flat_beam_offset, flat_beam_offset_per_beam, flat_beams, .. } =
            b.render_options;

        let mut total = 0.0;
        let mut extreme_y = 0.0;
        let mut extreme_beam_count = 0.0;
        let mut current_extreme = 0.0;
        for &note_id in &b.notes {
            let note = &vf[note_id];
            let stem_tip_y = note.get_stem_extents().top_y;
            total += stem_tip_y;

            if stem_direction == Stem::DOWN && current_extreme < stem_tip_y {
                current_extreme = stem_tip_y;
                extreme_y = note.get_ys().expect("beam.js calculateFlatSlope").iter().fold(f64::NEG_INFINITY, |a, &b| crate::boundingbox::js_max(a, b));
                extreme_beam_count = note.get_beam_count();
            } else if stem_direction == Stem::UP && (current_extreme == 0.0 || current_extreme > stem_tip_y) {
                current_extreme = stem_tip_y;
                extreme_y = note.get_ys().expect("beam.js calculateFlatSlope").iter().fold(f64::INFINITY, |a, &b| crate::boundingbox::js_min(a, b));
                extreme_beam_count = note.get_beam_count();
            }
        }

        let mut offset = total / b.notes.len() as f64;

        let beam_width = beam_width * 1.5;
        let extreme_test = min_flat_beam_offset + (extreme_beam_count * beam_width);
        let new_offset = extreme_y + (extreme_test * -stem_direction);
        if stem_direction == Stem::DOWN && offset < new_offset {
            offset = extreme_y + extreme_test;
        } else if stem_direction == Stem::UP && offset > new_offset {
            offset = extreme_y - extreme_test;
        }

        let b = &mut vf[beam];
        if (flat_beam_offset + flat_beam_offset_per_beam).is_nan() || flat_beam_offset + flat_beam_offset_per_beam <= 0.0
            || (stem_direction == Stem::DOWN && offset > flat_beam_offset && !flat_beams)
            || (stem_direction == Stem::UP && offset < flat_beam_offset && !flat_beams)
        {
            b.render_options.flat_beam_offset = offset;
        }

        b.slope = 0.0;
        b.y_shift = 0.0;
    }

    /// `getBeamYToDraw()`: the first stem tip, or (flat beams with an offset) the offset from the
    /// outermost note head.
    pub fn get_beam_y_to_draw(&self, vf: &Vf) -> f64 {
        let first_note = &vf[self.notes[0]];
        let mut beam_y = first_note.get_stem_extents().top_y;

        let ro = &self.render_options;
        if ro.flat_beams && ro.flat_beam_offset + ro.flat_beam_offset_per_beam > 0.0 {
            let mut offset = ro.flat_beam_offset;
            if vex::truthy(ro.flat_beam_offset_per_beam) {
                offset += ro.flat_beam_offset_per_beam * self.get_beam_count(vf);
            }
            let heads = |n: NoteId| &vf[n].stave_note().expect("beam.js getBeamYToDraw: note_heads of a non-StaveNote").note_heads;
            let head_y = |h: &Note| crate::notehead::NoteHead::head(h).y;
            let mut max_y = head_y(&heads(self.notes[0])[0]);
            let min_or_max: fn(f64, f64) -> f64 =
                if self.stem_direction > 0.0 { crate::boundingbox::js_min } else { crate::boundingbox::js_max };
            for &note in &self.notes {
                for note_head in heads(note) {
                    max_y = min_or_max(max_y, head_y(note_head));
                }
            }
            beam_y = max_y + (offset * -self.stem_direction);
        }
        beam_y
    }

    /// `applyStemExtensions()`: lengthens each stem to the beam (and turns rests' stems into
    /// stemlets with `show_stemlets`).
    pub fn apply_stem_extensions(vf: &mut Vf, beam: BeamId) {
        let b = &vf[beam];
        let notes = b.notes.clone();
        let (slope, y_shift, stem_direction, beam_count) = (b.slope, b.y_shift, b.stem_direction, b.beam_count);
        let BeamRenderOptions { show_stemlets, stemlet_extension, beam_width, .. } = b.render_options;

        let first_stem_tip_y = b.get_beam_y_to_draw(vf);
        let first_stem_x = vf[notes[0]].get_stem_x(vf);

        for note_id in notes {
            let note = &vf[note_id];
            let stem_x = note.get_stem_x(vf);
            let stem_tip_y = note.get_stem_extents().top_y;
            let beamed_stem_tip_y = Beam::get_slope_y(stem_x, first_stem_x, first_stem_tip_y, slope) + y_shift;
            let pre_beam_extension = note.get_stem().expect("beam.js applyStemExtensions: no stem").get_extension();
            let beam_extension =
                if stem_direction == Stem::UP { stem_tip_y - beamed_stem_tip_y } else { beamed_stem_tip_y - stem_tip_y };
            let is_rest = note.is_rest();

            let stem = vf[note_id].stem.as_mut().expect("checked");
            stem.set_extension(pre_beam_extension + beam_extension);
            stem.render_height_adjustment = -Stem::WIDTH / 2.0;

            if is_rest && show_stemlets {
                let total_beam_width = ((beam_count - 1.0) * beam_width * 1.5) + beam_width;
                stem.set_visibility(true).set_stemlet(true, total_beam_width + stemlet_extension);
            }
        }
    }

    /// `lookupBeamDirection(duration, prev_tick, tick, next_tick)`: the side a lone partial beam
    /// points to (`'L'`, `'R'` or `'B'`).
    pub fn lookup_beam_direction(duration: &str, prev_tick: f64, tick: f64, next_tick: f64) -> char {
        if duration == "4" {
            return BEAM_LEFT;
        }

        let lookup_duration =
            vex::js_number_to_string(tables::duration_to_number(duration).expect("beam.js: bad duration") / 2.0);
        let lookup_ticks = ticks_of(&lookup_duration);
        let prev_note_gets_beam = prev_tick < lookup_ticks;
        let next_note_gets_beam = next_tick < lookup_ticks;
        let note_gets_beam = tick < lookup_ticks;

        if prev_note_gets_beam && next_note_gets_beam && note_gets_beam {
            return BEAM_BOTH;
        } else if prev_note_gets_beam && !next_note_gets_beam && note_gets_beam {
            return BEAM_LEFT;
        } else if !prev_note_gets_beam && next_note_gets_beam && note_gets_beam {
            return BEAM_RIGHT;
        }

        Beam::lookup_beam_direction(&lookup_duration, prev_tick, tick, next_tick)
    }

    /// `getBeamLines(duration)`: the x extents of the beam lines at the level of `duration`.
    pub fn get_beam_lines(&self, vf: &Vf, duration: &str) -> Vec<BeamLine> {
        let tick_of_duration = ticks_of(duration);
        let mut beam_lines: Vec<BeamLine> = Vec::new();
        let mut beam_started = false;
        let partial_beam_length = self.render_options.partial_beam_length;
        let mut previous_should_break = false;
        let mut tick_tally = 0.0;
        let secondary_break_ticks = self.render_options.secondary_break_ticks;

        for (i, &note_id) in self.notes.iter().enumerate() {
            let note = &vf[note_id];

            let ticks = note.ticks.value();
            tick_tally += ticks;
            let mut should_break = false;

            if vex::js_parse_int(duration) >= 8.0 {
                should_break = self.break_on_indices.contains(&i);

                if vex::truthy(secondary_break_ticks) && tick_tally >= secondary_break_ticks {
                    tick_tally = 0.0;
                    should_break = true;
                }
            }
            let note_gets_beam = note.get_intrinsic_ticks() < tick_of_duration;

            let stem_x = note.get_stem_x(vf) - (Stem::WIDTH / 2.0);

            let prev_note = i.checked_sub(1).map(|p| &vf[self.notes[p]]);
            let next_note = self.notes.get(i + 1).map(|&n| &vf[n]);
            let next_note_gets_beam = next_note.is_some_and(|n| n.get_intrinsic_ticks() < tick_of_duration);
            let prev_note_gets_beam = prev_note.is_some_and(|n| n.get_intrinsic_ticks() < tick_of_duration);
            let beam_alone =
                prev_note.is_some() && next_note.is_some() && note_gets_beam && !prev_note_gets_beam && !next_note_gets_beam;
            if note_gets_beam {
                if beam_started {
                    let current_beam = beam_lines.last_mut().expect("a beam is started");
                    current_beam.end = Some(stem_x);

                    if should_break {
                        beam_started = false;
                        if next_note.is_some() && !next_note_gets_beam && current_beam.end.is_none() {
                            current_beam.end = Some(current_beam.start - partial_beam_length);
                        }
                    }
                } else {
                    let mut current_beam = BeamLine { start: stem_x, end: None, start_note: note_id };
                    beam_started = true;

                    if beam_alone {
                        let prev_tick = prev_note.expect("beam_alone").get_intrinsic_ticks();
                        let next_tick = next_note.expect("beam_alone").get_intrinsic_ticks();
                        let tick = note.get_intrinsic_ticks();
                        let beam_direction = Beam::lookup_beam_direction(duration, prev_tick, tick, next_tick);

                        if [BEAM_LEFT, BEAM_BOTH].contains(&beam_direction) {
                            current_beam.end = Some(current_beam.start - partial_beam_length);
                        } else {
                            current_beam.end = Some(current_beam.start + partial_beam_length);
                        }
                    } else if !next_note_gets_beam {
                        if (previous_should_break || i == 0) && next_note.is_some() {
                            current_beam.end = Some(current_beam.start + partial_beam_length);
                        } else {
                            current_beam.end = Some(current_beam.start - partial_beam_length);
                        }
                    } else if should_break {
                        current_beam.end = Some(current_beam.start - partial_beam_length);
                        beam_started = false;
                    }
                    beam_lines.push(current_beam);
                }
            } else {
                beam_started = false;
            }

            previous_should_break = should_break;
        }

        if let Some(last_beam) = beam_lines.last_mut()
            && last_beam.end.is_none()
        {
            last_beam.end = Some(last_beam.start - partial_beam_length);
        }
        beam_lines
    }

    /// `drawStems()`.
    pub fn draw_stems(vf: &mut Vf, beam: BeamId, ctx: &mut dyn RenderContext) {
        for note_id in vf[beam].notes.clone() {
            let note = &mut vf[note_id];
            let group_id = format!("{}-stem", note.element.attrs.id);
            if let Some(stem) = note.stem.as_mut() {
                ctx.open_group(Some("stem"), Some(&group_id), None);
                stem.draw(ctx);
                ctx.close_group();
            }
        }
    }

    /// `drawBeamLines()`.
    pub fn draw_beam_lines(&self, vf: &Vf, ctx: &mut dyn RenderContext) {
        const VALID_BEAM_DURATIONS: [&str; 5] = ["4", "8", "16", "32", "64"];

        let first_note = &vf[self.notes[0]];
        let mut beam_y = self.get_beam_y_to_draw(vf);
        let first_stem_x = first_note.get_stem_x(vf);
        let beam_thickness = self.render_options.beam_width * self.stem_direction;

        let mut beams_per_start_note: HashMap<&str, usize> = HashMap::new();
        for &note in &self.notes {
            beams_per_start_note.insert(&vf[note].element.attrs.id, 0);
        }

        for duration in VALID_BEAM_DURATIONS {
            let beam_lines = self.get_beam_lines(vf, duration);

            for beam_line in beam_lines {
                let start_beam_x = beam_line.start;

                let start_note_id = vf[beam_line.start_note].element.attrs.id.as_str();
                let count = beams_per_start_note.get_mut(start_note_id).expect("start note is in the beam");
                let beam_number = *count;
                *count += 1;

                let start_beam_y = Beam::get_slope_y(start_beam_x, first_stem_x, beam_y, self.slope);
                let last_beam_x = beam_line.end.expect("getBeamLines ends every line");
                let last_beam_y = Beam::get_slope_y(last_beam_x, first_stem_x, beam_y, self.slope);

                ctx.open_group(Some("beam"), Some(&format!("{start_note_id}-beam{beam_number}")), None);
                ctx.begin_path();
                ctx.move_to(start_beam_x, start_beam_y);
                ctx.line_to(start_beam_x, start_beam_y + beam_thickness);
                ctx.line_to(last_beam_x + Stem::WIDTH, last_beam_y + beam_thickness);
                ctx.line_to(last_beam_x + Stem::WIDTH, last_beam_y);
                ctx.close_path();
                ctx.fill();
                ctx.close_group();
            }

            beam_y += beam_thickness * 1.5;
        }
    }

    /// `postFormat()`: slope and stem extensions, once the notes have x and y values.
    pub fn post_format(vf: &mut Vf, beam: BeamId) {
        if vf[beam].post_formatted {
            return;
        }

        let notes = vf[beam].notes.clone();
        for &note in &notes {
            let extension = vf[note].get_stem_extension();
            if let Some(stem) = vf[note].stem.as_mut() {
                stem.set_extension(extension);
            }
        }

        // The slope reads the first and the last note's x first (formatting their staves in JS).
        Note::format_stave(vf, notes[0]);
        Note::format_stave(vf, notes[notes.len() - 1]);
        for &note in &notes {
            Note::format_stave(vf, note);
        }

        if vf[notes[0]].get_category() == "tabnotes" || vf[beam].render_options.flat_beams {
            Beam::calculate_flat_slope(vf, beam);
        } else {
            Beam::calculate_slope(vf, beam);
        }
        Beam::apply_stem_extensions(vf, beam);

        vf[beam].post_formatted = true;
    }

    /// `beam.setContext(ctx).draw()`.
    pub fn draw(vf: &mut Vf, beam: BeamId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        vf[beam].element.set_rendered(true);

        if !vf[beam].post_formatted {
            Beam::post_format(vf, beam);
        }

        Beam::draw_stems(vf, beam, ctx);
        let b = &vf[beam];
        Element::apply_style(ctx, b.element.get_style());
        b.draw_beam_lines(vf, ctx);
        Element::restore_style(ctx, b.element.get_style());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_beam_groups() {
        let g = |t: &str| Beam::get_default_beam_groups(Some(t)).iter().map(|f| (f.numerator, f.denominator)).collect::<Vec<_>>();
        assert_eq!(g("c"), vec![(1.0, 4.0)]);
        assert_eq!(g("6/8"), vec![(3.0, 8.0)]);
        assert_eq!(g("5/8"), vec![(2.0, 8.0)]);
        assert_eq!(g("5/4"), vec![(1.0, 4.0)]);
        assert_eq!(g("13/16"), vec![(2.0, 16.0)]);
        assert_eq!(g("4/8"), vec![(2.0, 8.0)]);
    }

    #[test]
    fn lone_partial_beams_point_by_neighbours() {
        let t = |d: &str| ticks_of(d);
        assert_eq!(Beam::lookup_beam_direction("4", 0.0, 0.0, 0.0), BEAM_LEFT);
        assert_eq!(Beam::lookup_beam_direction("16", t("8"), t("16"), t("8")), BEAM_BOTH);
        assert_eq!(Beam::lookup_beam_direction("16", t("16"), t("16"), t("8")), BEAM_LEFT);
        assert_eq!(Beam::lookup_beam_direction("16", t("4"), t("16"), t("8")), BEAM_RIGHT);
    }
}
