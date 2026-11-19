//! `src/MusicalScore/Interfaces`
pub mod i_after_sheet_reading_module;
pub mod i_text_measurer;
pub mod i_transpose_calculator;
pub mod i_voice_measure_read_plugin;

pub use i_after_sheet_reading_module::IAfterSheetReadingModule;
pub use i_text_measurer::ITextMeasurer;
pub use i_transpose_calculator::ITransposeCalculator;
pub use i_voice_measure_read_plugin::IVoiceMeasureReadPlugin;
