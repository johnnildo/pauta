//! Port of `src/Common/DataObjects/PlaybackSettings.ts` (OSMD 1.9.7).

use crate::common::data_objects::fraction::{Fraction, js_round};

#[derive(Clone, Debug)]
pub struct PlaybackSettings {
    beats_per_minute: f64,
    beat_length_in_milliseconds: f64,
    beat_real_value: f64,
    pub rhythm: Fraction,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        PlaybackSettings::new(Fraction::default(), 100.0)
    }
}

impl PlaybackSettings {
    pub fn new(rhythm: Fraction, beats_per_minute: f64) -> Self {
        PlaybackSettings {
            beats_per_minute,
            beat_length_in_milliseconds: 60000.0 / beats_per_minute,
            beat_real_value: 1.0 / 4.0,
            rhythm,
        }
    }

    pub fn create_from(from: &PlaybackSettings) -> Self {
        PlaybackSettings::new(from.rhythm, from.beats_per_minute)
    }

    pub fn beats_per_minute(&self) -> f64 {
        self.beats_per_minute
    }

    pub fn set_beats_per_minute(&mut self, value: f64) {
        self.beats_per_minute = value;
        self.beat_length_in_milliseconds = 60000.0 / self.beats_per_minute;
    }

    pub fn beat_real_value(&self) -> f64 {
        self.beat_real_value
    }

    pub fn beat_length_in_milliseconds(&self) -> f64 {
        self.beat_length_in_milliseconds
    }

    /// `duration` is a real value (pass `fraction.real_value()` for a Fraction).
    pub fn get_duration_in_milliseconds(&self, duration: f64) -> f64 {
        duration * self.beat_length_in_milliseconds / self.beat_real_value
    }

    pub fn get_duration_as_note_duration(&self, milliseconds: f64, fraction_precision: f64) -> Fraction {
        let num_beats = milliseconds / self.beat_length_in_milliseconds;
        let mut numerator = num_beats.floor();
        let mut ret = Fraction::of(numerator, 4.0);
        let tmp = num_beats - numerator;
        numerator = js_round(tmp / (1.0 / fraction_precision) / 4.0);
        if tmp != 0.0 && numerator == 0.0 && milliseconds > 0.0 {
            numerator = 1.0;
        }
        ret.add(&Fraction::of(numerator, fraction_precision));
        ret
    }
}
