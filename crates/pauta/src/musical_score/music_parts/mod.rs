//! `src/MusicalScore/MusicParts`
pub mod music_part_manager;
pub mod music_part_manager_iterator;

pub use music_part_manager::{MusicPartManager, TimestampTransform};
pub use music_part_manager_iterator::MusicPartManagerIterator;
