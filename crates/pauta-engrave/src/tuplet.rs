//! Port of `src/tuplet.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Lives in [`Vf::tuplets`].
//!
//! The patch's `RenderTupletNumber` (OSMD sets it to hide the number) is
//! [`Tuplet::render_tuplet_number`]. Left out: the `beats_occupied` deprecation warning (a
//! console message); `getBeatsOccupied`/`setBeatsOccupied` are kept.

use crate::beam::has_null_beam;
use crate::element::Element;
use crate::formatter::Formatter;
use crate::glyph::Glyph;
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::stavetie::{tie_left_x, tie_right_x};
use crate::stem::Stem;
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, TupletId, Vf};

/// The `options` of `new Tuplet(notes, options)`. `None` is an absent key (`'num_notes' in
/// options` and friends test presence).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TupletOptions {
    pub num_notes: Option<f64>,
    pub notes_occupied: Option<f64>,
    /// Deprecated alias of `notes_occupied`.
    pub beats_occupied: Option<f64>,
    pub bracketed: Option<bool>,
    pub ratioed: Option<bool>,
    pub location: Option<f64>,
    pub y_offset: Option<f64>,
}

/// A tuplet in [`Vf::tuplets`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tuplet {
    pub element: Element,
    pub options: TupletOptions,
    pub notes: Vec<NoteId>,
    pub num_notes: f64,
    pub notes_occupied: f64,
    pub bracketed: bool,
    pub ratioed: bool,
    pub point: f64,
    pub y_pos: f64,
    pub x_pos: f64,
    pub width: f64,
    pub location: f64,
    pub numerator_glyphs: Vec<Glyph>,
    pub denom_glyphs: Vec<Glyph>,
    /// VexFlowPatch `RenderTupletNumber`: `false` hides the numerator (`undefined` draws it).
    pub render_tuplet_number: bool,
}

/// The digit glyphs of `n`, most significant first.
fn number_glyphs(n: f64, point: f64) -> Vec<Glyph> {
    let mut glyphs = Vec::new();
    let mut n = n;
    while n >= 1.0 {
        glyphs.insert(0, Glyph::new(&format!("v{}", vex::js_number_to_string(n % 10.0)), point));
        n = (n / 10.0).trunc();
    }
    glyphs
}

impl Tuplet {
    pub const LOCATION_TOP: f64 = 1.0;
    pub const LOCATION_BOTTOM: f64 = -1.0;
    pub const NESTING_OFFSET: f64 = 15.0;

    /// `new Tuplet(notes, options)`: aligns the rests among the notes, moves the tuplet into the
    /// arena and attaches it to the notes (which scales their ticks).
    #[allow(clippy::new_ret_no_self)]
    pub fn new(vf: &mut Vf, notes: &[NoteId], options: TupletOptions) -> vex::Result<TupletId> {
        let element = Element::with_type("Tuplet");
        if notes.is_empty() {
            return Err(RuntimeError::new("BadArguments", "No notes provided for tuplet."));
        }

        let num_notes = options.num_notes.unwrap_or(notes.len() as f64);
        let notes_occupied = options
            .notes_occupied
            .filter(|&n| vex::truthy(n))
            .or(options.beats_occupied.filter(|&n| vex::truthy(n)))
            .unwrap_or(2.0);
        let bracketed = match options.bracketed {
            Some(b) => b,
            None => notes.iter().any(|&n| has_null_beam(&vf[n])),
        };
        let ratioed = options.ratioed.unwrap_or((notes_occupied - num_notes).abs() > 1.0);
        let location = options.location.filter(|&l| vex::truthy(l)).unwrap_or(Tuplet::LOCATION_TOP);

        Formatter::align_rests_to_notes(vf, notes, true, true);

        let mut tuplet = Tuplet {
            element,
            options,
            notes: notes.to_vec(),
            num_notes,
            notes_occupied,
            bracketed,
            ratioed,
            point: 28.0,
            y_pos: 16.0,
            x_pos: 100.0,
            width: 200.0,
            location,
            numerator_glyphs: Vec::new(),
            denom_glyphs: Vec::new(),
            render_tuplet_number: true,
        };
        tuplet.resolve_glyphs();
        let id = vf.add_tuplet(tuplet);
        Tuplet::attach(vf, id);
        Ok(id)
    }

    /// `attach()`: `setTuplet` on every note.
    pub fn attach(vf: &mut Vf, tuplet: TupletId) {
        for note in vf[tuplet].notes.clone() {
            Note::set_tuplet(vf, note, Some(tuplet));
        }
    }

    /// `detach()`: `resetTuplet` on every note.
    pub fn detach(vf: &mut Vf, tuplet: TupletId) {
        for note in vf[tuplet].notes.clone() {
            Note::reset_tuplet(vf, note, Some(tuplet));
        }
    }

    /// `setBracketed(bracketed)`.
    pub fn set_bracketed(&mut self, bracketed: bool) -> &mut Self {
        self.bracketed = bracketed;
        self
    }

    /// `setRatioed(ratioed)`.
    pub fn set_ratioed(&mut self, ratioed: bool) -> &mut Self {
        self.ratioed = ratioed;
        self
    }

    /// `setTupletLocation(location)`: `None` (or 0) is the top; anything but ±1 throws.
    pub fn set_tuplet_location(&mut self, location: Option<f64>) -> vex::Result<&mut Self> {
        let location = match location.filter(|&l| vex::truthy(l)) {
            None => Tuplet::LOCATION_TOP,
            Some(l) if l != Tuplet::LOCATION_TOP && l != Tuplet::LOCATION_BOTTOM => {
                return Err(RuntimeError::new("BadArgument", format!("Invalid tuplet location: {}", vex::js_number_to_string(l))));
            }
            Some(l) => l,
        };
        self.location = location;
        Ok(self)
    }

    pub fn get_notes(&self) -> &[NoteId] {
        &self.notes
    }

    pub fn get_note_count(&self) -> f64 {
        self.num_notes
    }

    pub fn get_beats_occupied(&self) -> f64 {
        self.get_notes_occupied()
    }

    pub fn set_beats_occupied(vf: &mut Vf, tuplet: TupletId, beats: f64) {
        Tuplet::set_notes_occupied(vf, tuplet, beats);
    }

    pub fn get_notes_occupied(&self) -> f64 {
        self.notes_occupied
    }

    /// `setNotesOccupied(notes)`: re-attaches with the new ratio.
    pub fn set_notes_occupied(vf: &mut Vf, tuplet: TupletId, notes: f64) {
        Tuplet::detach(vf, tuplet);
        vf[tuplet].notes_occupied = notes;
        vf[tuplet].resolve_glyphs();
        Tuplet::attach(vf, tuplet);
    }

    /// `resolveGlyphs()`.
    pub fn resolve_glyphs(&mut self) {
        self.numerator_glyphs = number_glyphs(self.num_notes, self.point);
        self.denom_glyphs = number_glyphs(self.notes_occupied, self.point);
    }

    /// `getNestedTupletCount()`: how many more tuplets on this side some note has than another.
    pub fn get_nested_tuplet_count(&self, vf: &Vf) -> f64 {
        let location = self.location;
        let count_tuplets = |note: NoteId| vf[note].tuplet_stack.iter().filter(|&&t| vf[t].location == location).count();
        let first_note = self.notes[0];
        let mut max_tuplet_count = count_tuplets(first_note);
        let mut min_tuplet_count = count_tuplets(first_note);

        for &note in &self.notes {
            let tuplet_count = count_tuplets(note);
            max_tuplet_count = max_tuplet_count.max(tuplet_count);
            min_tuplet_count = min_tuplet_count.min(tuplet_count);
        }

        (max_tuplet_count - min_tuplet_count) as f64
    }

    /// `getYPosition()`.
    pub fn get_y_position(&self, vf: &Vf) -> f64 {
        let nested_tuplet_y_offset = self.get_nested_tuplet_count(vf) * Tuplet::NESTING_OFFSET * -self.location;

        let y_offset = self.options.y_offset.filter(|&y| vex::truthy(y)).unwrap_or(0.0);

        let first_note = &vf[self.notes[0]];
        let stave = &vf[first_note.stave.expect("tuplet.js getYPosition: the first note has no stave")];
        let mut y_pos;
        if self.location == Tuplet::LOCATION_TOP {
            y_pos = stave.get_y_for_line(0.0) - 15.0;

            for &n in &self.notes {
                let note = &vf[n];
                let top_y = if note.get_stem_direction() == Stem::UP {
                    note.get_stem_extents().top_y - 10.0
                } else {
                    note.get_stem_extents().base_y - 20.0
                };
                if top_y < y_pos {
                    y_pos = top_y;
                }
            }
        } else {
            y_pos = stave.get_y_for_line(4.0) + 20.0;

            for &n in &self.notes {
                let note = &vf[n];
                let bottom_y = if note.get_stem_direction() == Stem::UP {
                    note.get_stem_extents().base_y + 20.0
                } else {
                    note.get_stem_extents().top_y + 10.0
                };
                if bottom_y > y_pos {
                    y_pos = bottom_y;
                }
            }
        }

        y_pos + nested_tuplet_y_offset + y_offset
    }

    /// `draw()`: the bracket (if bracketed), the number and, if ratioed, the colon and the
    /// denominator.
    pub fn draw(vf: &mut Vf, tuplet: TupletId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        vf[tuplet].element.set_rendered(true);

        let t = &vf[tuplet];
        let first_note = t.notes[0];
        let last_note = t.notes[t.notes.len() - 1];
        let bracketed = t.bracketed;
        Note::format_stave(vf, first_note);
        Note::format_stave(vf, last_note);

        let (x_pos, width) = if !bracketed {
            let x_pos = vf[first_note].get_stem_x(vf);
            (x_pos, vf[last_note].get_stem_x(vf) - x_pos)
        } else {
            let x_pos = tie_left_x(vf, first_note) - 5.0;
            (x_pos, tie_right_x(vf, last_note) - x_pos + 5.0)
        };
        vf[tuplet].x_pos = x_pos;
        vf[tuplet].width = width;

        let y_pos = vf[tuplet].get_y_position(vf);
        let t = &mut vf[tuplet];
        t.y_pos = y_pos;

        let add_glyph_width = |width: f64, glyph: &Glyph| width + glyph.get_metrics().width;

        let mut width = t.numerator_glyphs.iter().fold(0.0, add_glyph_width);
        if t.ratioed {
            width = t.denom_glyphs.iter().fold(width, add_glyph_width);
            width += t.point * 0.32;
        }

        let notation_center_x = t.x_pos + (t.width / 2.0);
        let notation_start_x = notation_center_x - (width / 2.0);

        if t.bracketed {
            let line_width = t.width / 2.0 - width / 2.0 - 5.0;

            if line_width > 0.0 {
                let bottom = if t.location == Tuplet::LOCATION_BOTTOM { 1.0 } else { 0.0 };
                ctx.fill_rect(t.x_pos, t.y_pos, line_width, 1.0);
                ctx.fill_rect(t.x_pos + t.width / 2.0 + width / 2.0 + 5.0, t.y_pos, line_width, 1.0);
                ctx.fill_rect(t.x_pos, t.y_pos + bottom, 1.0, t.location * 10.0);
                ctx.fill_rect(t.x_pos + t.width, t.y_pos + bottom, 1.0, t.location * 10.0);
            }
        }

        let mut x_offset = 0.0;
        let glyph_y = t.y_pos + (t.point / 3.0) - 2.0;
        if t.render_tuplet_number {
            for glyph in &mut t.numerator_glyphs {
                glyph.render(ctx, notation_start_x + x_offset, glyph_y);
                x_offset += glyph.get_metrics().width;
            }
        }

        if t.ratioed {
            let colon_x = notation_start_x + x_offset + t.point * 0.16;
            let colon_radius = t.point * 0.06;
            ctx.begin_path();
            ctx.arc(colon_x, t.y_pos - t.point * 0.08, colon_radius, 0.0, std::f64::consts::PI * 2.0, true);
            ctx.close_path();
            ctx.fill();
            ctx.begin_path();
            ctx.arc(colon_x, t.y_pos + t.point * 0.12, colon_radius, 0.0, std::f64::consts::PI * 2.0, true);
            ctx.close_path();
            ctx.fill();
            x_offset += t.point * 0.32;
            for glyph in &mut t.denom_glyphs {
                glyph.render(ctx, notation_start_x + x_offset, glyph_y);
                x_offset += glyph.get_metrics().width;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digit_glyphs_most_significant_first() {
        let codes = |n: f64| number_glyphs(n, 28.0).iter().map(|g| g.code.clone()).collect::<Vec<_>>();
        assert_eq!(codes(3.0), vec!["v3"]);
        assert_eq!(codes(142.0), vec!["v1", "v4", "v2"]);
        assert!(codes(0.0).is_empty());
    }
}
