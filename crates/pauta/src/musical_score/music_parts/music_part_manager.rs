//! Port of `src/MusicalScore/MusicParts/MusicPartManager.ts` (OSMD 1.9.7). Stored in
//! [`MusicSheet::music_part_manager`]; the methods take the sheet instead of a back link.

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_parts::music_part_manager_iterator::MusicPartManagerIterator;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug, Default)]
pub struct MusicPartManager {
    parts: Vec<RepetitionIx>,
    timestamps: Vec<TimestampTransform>,
    sheet_start: Option<Fraction>,
    sheet_end: Option<Fraction>,
}

impl MusicPartManager {
    /// Called when the user changes a repetition's number of repetitions.
    pub fn re_init(sheet: &mut MusicSheet) {
        Self::init(sheet);
    }

    pub fn init(sheet: &mut MusicSheet) {
        let parts = sheet.repetitions.clone();
        let start = Fraction::of(0.0, 1.0);
        sheet.set_selection_start(start);
        let end = sheet.sheet_end_timestamp();
        sheet.selection_end = Some(end);
        let pm = &mut sheet.music_part_manager;
        pm.parts = parts;
        pm.sheet_start = Some(start);
        pm.sheet_end = Some(end);
        Self::calc_mapping(sheet);
    }

    pub fn get_current_repetition_timestamp_transform(
        &self,
        cur_enrolled_timestamp: &Fraction,
    ) -> Option<&TimestampTransform> {
        self.timestamps.iter().rev().find(|t| cur_enrolled_timestamp.gte(&t.from)).or(self.timestamps.first())
    }

    pub fn absolute_enrolled_to_sheet_timestamp(&self, timestamp: Fraction) -> Fraction {
        match self.get_current_repetition_timestamp_transform(&timestamp) {
            None => timestamp,
            Some(t) => Fraction::plus(timestamp, Fraction::minus(t.to, t.from)),
        }
    }

    pub fn parts(&self) -> &[RepetitionIx] {
        &self.parts
    }

    /// `getIterator(start)`: from `start`, or from the sheet's selection range.
    pub fn get_iterator(sheet: &mut MusicSheet, start: Option<Fraction>) -> MusicPartManagerIterator {
        match start {
            None => {
                let (s, e) = (sheet.selection_start(), sheet.selection_end);
                MusicPartManagerIterator::new(sheet, s, e)
            }
            Some(start) => MusicPartManagerIterator::new(sheet, Some(start), None),
        }
    }

    pub fn set_selection_start(sheet: &mut MusicSheet, beginning: Fraction) {
        sheet.set_selection_start(beginning);
        sheet.selection_end = None;
    }

    pub fn set_selection_range(sheet: &mut MusicSheet, start: Option<Fraction>, end: Option<Fraction>) {
        let pm = &sheet.music_part_manager;
        let (sheet_start, sheet_end) = (pm.sheet_start, pm.sheet_end);
        if let Some(s) = start.or(sheet_start) {
            sheet.set_selection_start(s);
        }
        sheet.selection_end = end.or(sheet_end);
    }

    fn calc_mapping(sheet: &mut MusicSheet) {
        let mut timestamps: Vec<TimestampTransform> = Vec::new();
        let mut iterator = Self::get_iterator(sheet, None);
        let mut current_repetition = iterator.current_repetition();
        timestamps.push(TimestampTransform::new(
            Fraction::create_from_fraction(&iterator.current_enrolled_timestamp()),
            Fraction::create_from_fraction(&iterator.current_source_timestamp()),
            None,
            0.0,
        ));
        while !iterator.end_reached() {
            if iterator.jump_occurred() || current_repetition != iterator.current_repetition() {
                current_repetition = iterator.current_repetition();
                if iterator.back_jump_occurred {
                    let jump_rep = iterator.jump_responsible_repetition();
                    let last = timestamps.last_mut().expect("at least one transform");
                    last.next_back_jump = Some(iterator.current_enrolled_timestamp());
                    last.cur_repetition = jump_rep;
                    last.cur_repetition_iteration =
                        iterator.current_jump_responsible_repetition_iteration_before_jump();
                    // DIVERGENCE: OSMD then back-fills from `this.timestamps.length - 2`, i.e.
                    // the previous mapping, which is undefined on the first call (TypeError).
                    // OSMD never calls init(); the back-fill is left out.
                }
                timestamps.push(TimestampTransform::new(
                    Fraction::create_from_fraction(&iterator.current_enrolled_timestamp()),
                    Fraction::create_from_fraction(&iterator.current_source_timestamp()),
                    None,
                    0.0,
                ));
            }
            iterator.move_to_next(sheet);
        }
        sheet.music_part_manager.timestamps = timestamps;
    }
}

#[derive(Clone, Debug)]
pub struct TimestampTransform {
    /// `$from`: the enrolled timestamp (OSMD's parameter names are swapped).
    pub from: Fraction,
    pub to: Fraction,
    pub next_back_jump: Option<Fraction>,
    pub next_forward_jump: Option<Fraction>,
    pub cur_repetition: Option<RepetitionIx>,
    pub cur_repetition_iteration: f64,
}

impl TimestampTransform {
    pub fn new(
        source_timestamp: Fraction,
        enrolled_timestamp: Fraction,
        repetition: Option<RepetitionIx>,
        cur_repetition_iteration: f64,
    ) -> Self {
        TimestampTransform {
            from: source_timestamp,
            to: enrolled_timestamp,
            next_back_jump: None,
            next_forward_jump: None,
            cur_repetition: repetition,
            cur_repetition_iteration,
        }
    }
}
