//! Port of `src/MusicalScore/Graphical/GraphicalLabel.ts` (OSMD 1.9.7).
//!
//! The label owns its [`Label`]. ALIAS: OSMD's graphical title/subtitle/... labels share the
//! sheet's `Label` objects and the constructor writes `fontHeight` and `textAlignment` into
//! them; the sheet's copies are not updated here (nothing reads them back during layout).
//! `SVGNode` is left out (no DOM). Text is measured through
//! `GraphicalMusicSheet::text_measurer` (OSMD's static `MusicSheetCalculator.TextMeasurer`).

use crate::common::enums::TextAlignmentEnum;
use crate::common::js::{js_max, js_trim};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::label::Label;

/// An entry of `TextLines`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub x_offset: f64,
    pub width: f64,
}

#[derive(Clone, Debug)]
pub struct GraphicalLabel {
    pub position_and_shape: BoundingBoxIx,
    pub label: Label,
    /// `undefined` until `setLabelPositionAndShapeBorders` ran on a non-blank text.
    pub text_lines: Option<Vec<TextLine>>,
    /// Set once by the lyrics centering.
    pub centering_x_shift: f64,
    pub color_xml: Option<String>,
}

impl GraphicalLabel {
    /// `new GraphicalLabel(label, textHeight, alignment, rules, parent)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        mut label: Label,
        text_height: f64,
        alignment: TextAlignmentEnum,
        parent: Option<BoundingBoxIx>,
    ) -> GraphicalLabelIx {
        let ix = GraphicalLabelIx::new(g.labels.len());
        let bb = g.boxes.create(Some(GraphicalObjectRef::Label(ix)), parent, false);
        label.font_height = Some(text_height);
        label.text_alignment = alignment;
        g.labels.push(GraphicalLabel {
            position_and_shape: bb,
            label,
            text_lines: None,
            centering_x_shift: 0.0,
            color_xml: None,
        });
        ix
    }

    /// Sets the box borders from the text size and alignment and fills `TextLines`.
    pub fn set_label_position_and_shape_borders(g: &mut GraphicalMusicSheet, this: GraphicalLabelIx) {
        if js_trim(&g[this].label.text).is_empty() {
            return;
        }
        let label_margin_border_factor = g.sheet.rules.label_margin_border_factor;
        let label = g[this].label.clone();
        let font_height = label.font_height.expect("GraphicalLabel: fontHeight is set in the constructor");
        let lines = split_lines(&label.text);
        let num_of_lines = lines.len() as f64;
        let mut max_width: f64 = 0.0;
        let mut text_lines = Vec::new();
        for line in lines {
            let line = js_trim(line);
            // VexFlowTextMeasurer falls back to the (live) `rules.DefaultFontFamily` for a missing
            // or "default" family; resolved here because the measurer has no rules.
            let font_family = match label.font_family.as_deref() {
                Some(f) if !f.is_empty() && f != "default" => f.to_string(),
                _ => g.sheet.rules.default_font_family.clone(),
            };
            let width_to_height_ratio = g.text_measurer.compute_text_width_to_height_ratio(
                line,
                label.font,
                label.font_style,
                Some(&font_family),
                None,
            );
            let curr_width = font_height * width_to_height_ratio;
            max_width = js_max(max_width, curr_width);
            text_lines.push(TextLine { text: line.to_string(), x_offset: 0.0, width: curr_width });
        }
        for line in &mut text_lines {
            line.x_offset = match label.text_alignment {
                TextAlignmentEnum::RightBottom | TextAlignmentEnum::RightCenter | TextAlignmentEnum::RightTop => {
                    max_width - line.width
                }
                TextAlignmentEnum::CenterBottom | TextAlignmentEnum::CenterCenter | TextAlignmentEnum::CenterTop => {
                    (max_width - line.width) / 2.0
                }
                _ => 0.0,
            };
        }
        let mut height = font_height * num_of_lines;
        let spacing = g.sheet.rules.spacing_between_text_lines;
        if spacing > 0.0 && text_lines.len() > 1 {
            height += (spacing * num_of_lines) / 10.0;
        }
        g[this].text_lines = Some(text_lines);
        let bb = g[this].position_and_shape;
        let bbox = &mut g.boxes[bb];
        let (top, left, bottom, right) = match label.text_alignment {
            TextAlignmentEnum::CenterBottom => (-height, -max_width / 2.0, 0.0, max_width / 2.0),
            TextAlignmentEnum::CenterCenter => (-height / 2.0, -max_width / 2.0, height / 2.0, max_width / 2.0),
            TextAlignmentEnum::CenterTop => (0.0, -max_width / 2.0, height, max_width / 2.0),
            TextAlignmentEnum::LeftBottom => (-height, 0.0, 0.0, max_width),
            TextAlignmentEnum::LeftCenter => (-height / 2.0, 0.0, height / 2.0, max_width),
            TextAlignmentEnum::LeftTop => (0.0, 0.0, height, max_width),
            TextAlignmentEnum::RightBottom => (-height, -max_width, 0.0, 0.0),
            TextAlignmentEnum::RightCenter => (-height / 2.0, -max_width, height / 2.0, 0.0),
            TextAlignmentEnum::RightTop => (0.0, -max_width, height, 0.0),
        };
        bbox.set_border_top(top);
        bbox.set_border_left(left);
        bbox.set_border_bottom(bottom);
        bbox.set_border_right(right);
        bbox.set_border_margin_top(bbox.border_top() - height * label_margin_border_factor);
        bbox.set_border_margin_left(bbox.border_left() - height * label_margin_border_factor);
        bbox.set_border_margin_bottom(bbox.border_bottom() + height * label_margin_border_factor);
        bbox.set_border_margin_right(bbox.border_right() + height * label_margin_border_factor);
    }
}

/// JS `text.split(/[\n\r]+/)`: a run of line breaks is one separator.
fn split_lines(text: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' || bytes[i] == b'\r' {
            result.push(&text[start..i]);
            while i < bytes.len() && (bytes[i] == b'\n' || bytes[i] == b'\r') {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    result.push(&text[start..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;

    #[test]
    fn split_lines_merges_line_break_runs() {
        assert_eq!(split_lines("a\r\n\nb\n"), vec!["a", "b", ""]);
        assert_eq!(split_lines("abc"), vec!["abc"]);
    }

    #[test]
    fn borders_follow_alignment_and_margin_factor() {
        let mut g = empty_graphical_sheet();
        let l =
            GraphicalLabel::create(&mut g, Label::from_text("abcd\n ab "), 2.0, TextAlignmentEnum::CenterBottom, None);
        GraphicalLabel::set_label_position_and_shape_borders(&mut g, l);
        // widths 4 and 2 (half the height per char, times height 2), two lines of height 2
        let lines = g[l].text_lines.clone().unwrap();
        assert_eq!(lines[1], TextLine { text: "ab".to_string(), x_offset: 1.0, width: 2.0 });
        let bb = &g.boxes[g[l].position_and_shape];
        assert_eq!((bb.border_left(), bb.border_right(), bb.border_top(), bb.border_bottom()), (-2.0, 2.0, -4.0, 0.0));
        assert_eq!(bb.border_margin_top(), -4.4);
        assert_eq!(bb.border_margin_right(), 2.4);

        let blank = GraphicalLabel::create(&mut g, Label::from_text("  "), 2.0, TextAlignmentEnum::LeftTop, None);
        GraphicalLabel::set_label_position_and_shape_borders(&mut g, blank);
        assert!(g[blank].text_lines.is_none());
    }
}
