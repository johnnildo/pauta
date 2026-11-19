//! Port of `src/MusicalScore/Graphical/BoundingBox.ts` (OSMD 1.9.7).
//!
//! Boxes form a tree (parent, children). Here every box that is part of the tree lives in
//! [`BoundingBoxArena`] and links are [`BoundingBoxIx`]; the tree methods live on the arena,
//! the methods that only read one or two boxes (collision tests) on [`BoundingBox`], so a
//! detached box (OSMD's `new BoundingBox()` used only for a test) need not enter the arena.
//! `dataObject` is a [`GraphicalObjectRef`]; OSMD's `isInstanceOfClass(name)` filters become
//! predicates over it.

use std::ops::{Index, IndexMut};

use crate::common::data_objects::{PointF2D, RectangleF2D, SizeF2D};
use crate::common::js::{NUMBER_MIN_VALUE, js_max, js_min};
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::BoundingBoxIx;

#[derive(Clone, Debug)]
pub struct BoundingBox {
    is_symbol: bool,
    relative_position_has_been_set: bool,
    pub x_borders_have_been_set: bool,
    pub y_borders_have_been_set: bool,
    absolute_position: PointF2D,
    relative_position: PointF2D,
    /// ALIAS: `setAbsolutePositionFromParent` on a box without parent assigns
    /// `absolutePosition = relativePosition`; until either is replaced, writing one writes both.
    absolute_is_relative: bool,
    size: SizeF2D,
    margin_size: SizeF2D,
    upper_left_corner: PointF2D,
    upper_left_margin_corner: PointF2D,
    border_left: f64,
    border_right: f64,
    border_top: f64,
    border_bottom: f64,
    border_margin_left: f64,
    border_margin_right: f64,
    border_margin_top: f64,
    border_margin_bottom: f64,
    bounding_rectangle: Option<RectangleF2D>,
    bounding_margin_rectangle: Option<RectangleF2D>,
    child_elements: Vec<BoundingBoxIx>,
    parent: Option<BoundingBoxIx>,
    data_object: Option<GraphicalObjectRef>,
}

impl Default for BoundingBox {
    fn default() -> Self {
        BoundingBox::new(None, false)
    }
}

impl BoundingBox {
    /// A box outside any tree (`new BoundingBox(dataObject, undefined, isSymbol)`); use
    /// [`BoundingBoxArena::create`] for one with a parent.
    pub fn new(data_object: Option<GraphicalObjectRef>, is_symbol: bool) -> BoundingBox {
        BoundingBox {
            is_symbol,
            relative_position_has_been_set: false,
            x_borders_have_been_set: false,
            y_borders_have_been_set: false,
            absolute_position: PointF2D::default(),
            relative_position: PointF2D::default(),
            absolute_is_relative: false,
            size: SizeF2D::default(),
            margin_size: SizeF2D::default(),
            upper_left_corner: PointF2D::default(),
            upper_left_margin_corner: PointF2D::default(),
            border_left: 0.0,
            border_right: 0.0,
            border_top: 0.0,
            border_bottom: 0.0,
            border_margin_left: 0.0,
            border_margin_right: 0.0,
            border_margin_top: 0.0,
            border_margin_bottom: 0.0,
            bounding_rectangle: None,
            bounding_margin_rectangle: None,
            child_elements: Vec::new(),
            parent: None,
            data_object,
        }
    }

    pub fn relative_position_has_been_set(&self) -> bool {
        self.relative_position_has_been_set
    }

    pub fn is_symbol(&self) -> bool {
        self.is_symbol
    }

    pub fn absolute_position(&self) -> PointF2D {
        self.absolute_position
    }

    /// `AbsolutePosition = value`: the box gets its own point again.
    pub fn set_absolute_position(&mut self, value: PointF2D) {
        self.absolute_position = value;
        self.absolute_is_relative = false;
    }

    /// `AbsolutePosition.x = x`
    pub fn set_absolute_x(&mut self, x: f64) {
        self.absolute_position.x = x;
        if self.absolute_is_relative {
            self.relative_position.x = x;
        }
    }

    /// `AbsolutePosition.y = y`
    pub fn set_absolute_y(&mut self, y: f64) {
        self.absolute_position.y = y;
        if self.absolute_is_relative {
            self.relative_position.y = y;
        }
    }

    pub fn relative_position(&self) -> PointF2D {
        self.relative_position
    }

    /// `RelativePosition = value`: also marks the position as set.
    pub fn set_relative_position(&mut self, value: PointF2D) {
        self.relative_position = value;
        self.absolute_is_relative = false;
        self.relative_position_has_been_set = true;
    }

    /// `RelativePosition.x = x` (does not mark the position as set).
    pub fn set_relative_x(&mut self, x: f64) {
        self.relative_position.x = x;
        if self.absolute_is_relative {
            self.absolute_position.x = x;
        }
    }

    /// `RelativePosition.y = y` (does not mark the position as set).
    pub fn set_relative_y(&mut self, y: f64) {
        self.relative_position.y = y;
        if self.absolute_is_relative {
            self.absolute_position.y = y;
        }
    }

    pub fn size(&self) -> SizeF2D {
        self.size
    }

    pub fn set_size(&mut self, value: SizeF2D) {
        self.size = value;
    }

    pub fn margin_size(&self) -> SizeF2D {
        self.margin_size
    }

    pub fn upper_left_corner(&self) -> PointF2D {
        self.upper_left_corner
    }

    pub fn upper_left_margin_corner(&self) -> PointF2D {
        self.upper_left_margin_corner
    }

    pub fn border_left(&self) -> f64 {
        self.border_left
    }

    pub fn set_border_left(&mut self, value: f64) {
        self.border_left = value;
        self.calculate_rectangle();
    }

    pub fn border_right(&self) -> f64 {
        self.border_right
    }

    pub fn set_border_right(&mut self, value: f64) {
        self.border_right = value;
        self.calculate_rectangle();
    }

    pub fn border_top(&self) -> f64 {
        self.border_top
    }

    pub fn set_border_top(&mut self, value: f64) {
        self.border_top = value;
        self.calculate_rectangle();
    }

    pub fn border_bottom(&self) -> f64 {
        self.border_bottom
    }

    pub fn set_border_bottom(&mut self, value: f64) {
        self.border_bottom = value;
        self.calculate_rectangle();
    }

    pub fn border_margin_left(&self) -> f64 {
        if self.border_margin_left > self.border_left { self.border_left } else { self.border_margin_left }
    }

    pub fn set_border_margin_left(&mut self, value: f64) {
        self.border_margin_left = value;
        self.calculate_margin_rectangle();
    }

    pub fn border_margin_right(&self) -> f64 {
        if self.border_margin_right < self.border_right { self.border_right } else { self.border_margin_right }
    }

    pub fn set_border_margin_right(&mut self, value: f64) {
        self.border_margin_right = value;
        self.calculate_margin_rectangle();
    }

    pub fn border_margin_top(&self) -> f64 {
        if self.border_margin_top > self.border_top { self.border_top } else { self.border_margin_top }
    }

    pub fn set_border_margin_top(&mut self, value: f64) {
        self.border_margin_top = value;
        self.calculate_margin_rectangle();
    }

    pub fn border_margin_bottom(&self) -> f64 {
        if self.border_margin_bottom < self.border_bottom { self.border_bottom } else { self.border_margin_bottom }
    }

    pub fn set_border_margin_bottom(&mut self, value: f64) {
        self.border_margin_bottom = value;
        self.calculate_margin_rectangle();
    }

    /// `undefined` until a border has been set.
    pub fn bounding_rectangle(&self) -> Option<RectangleF2D> {
        self.bounding_rectangle
    }

    pub fn bounding_margin_rectangle(&self) -> Option<RectangleF2D> {
        self.bounding_margin_rectangle
    }

    pub fn child_elements(&self) -> &[BoundingBoxIx] {
        &self.child_elements
    }

    /// `ChildElements = value` (the children's `parent` links are left as they are, as in OSMD).
    pub fn set_child_elements(&mut self, value: Vec<BoundingBoxIx>) {
        self.child_elements = value;
    }

    pub fn parent(&self) -> Option<BoundingBoxIx> {
        self.parent
    }

    pub fn data_object(&self) -> Option<GraphicalObjectRef> {
        self.data_object
    }

    pub fn set_data_object(&mut self, value: Option<GraphicalObjectRef>) {
        self.data_object = value;
    }

    /// `Center`: OSMD adds the borders instead of averaging them; reproduced.
    pub fn center(&self) -> PointF2D {
        PointF2D::new(
            self.relative_position.x + (self.border_margin_right() + self.border_margin_left()),
            self.relative_position.y + (self.border_margin_bottom() + self.border_margin_top()),
        )
    }

    /// Collision without margins (touching counts).
    pub fn collision_detection(&self, psi: &BoundingBox) -> bool {
        let overlap_width =
            js_min(self.absolute_position.x + self.border_right, psi.absolute_position.x + psi.border_right)
                - js_max(self.absolute_position.x + self.border_left, psi.absolute_position.x + psi.border_left);
        let overlap_height =
            js_min(self.absolute_position.y + self.border_bottom, psi.absolute_position.y + psi.border_bottom)
                - js_max(self.absolute_position.y + self.border_top, psi.absolute_position.y + psi.border_top);
        overlap_width >= 0.0 && overlap_height >= 0.0
    }

    /// Whether `psi`'s borders lie inside this box's borders.
    pub fn lies_inside_borders(&self, psi: &BoundingBox) -> bool {
        let (ax, ay) = (self.absolute_position.x, self.absolute_position.y);
        let (px, py) = (psi.absolute_position.x, psi.absolute_position.y);
        let left_border_inside =
            (ax + self.border_left) <= (px + psi.border_left) && (px + psi.border_left) <= (ax + self.border_right);
        let right_border_inside =
            (ax + self.border_left) <= (px + psi.border_right) && (px + psi.border_right) <= (ax + self.border_right);
        if left_border_inside && right_border_inside {
            let top_border_inside =
                (ay + self.border_top) <= (py + psi.border_top) && (py + psi.border_top) <= (ay + self.border_bottom);
            let bottom_border_inside = (ay + self.border_top) <= (py + psi.border_bottom)
                && (py + psi.border_bottom) <= (ay + self.border_bottom);
            if top_border_inside && bottom_border_inside {
                return true;
            }
        }
        false
    }

    pub fn point_lies_inside_borders(&self, position: PointF2D) -> bool {
        let x_inside = (self.absolute_position.x + self.border_left) <= position.x
            && position.x <= (self.absolute_position.x + self.border_right);
        if x_inside {
            let y_inside = (self.absolute_position.y + self.border_top) <= position.y
                && position.y <= (self.absolute_position.y + self.border_bottom);
            if y_inside {
                return true;
            }
        }
        false
    }

    /// Collision including margins (touching does not count). Uses the raw margin fields,
    /// not the clamped `BorderMargin*` getters.
    pub fn margin_collision_detection(&self, psi: &BoundingBox) -> bool {
        let overlap_width = js_min(
            self.absolute_position.x + self.border_margin_right,
            psi.absolute_position.x + psi.border_margin_right,
        ) - js_max(
            self.absolute_position.x + self.border_margin_left,
            psi.absolute_position.x + psi.border_margin_left,
        );
        let overlap_height = js_min(
            self.absolute_position.y + self.border_margin_bottom,
            psi.absolute_position.y + psi.border_margin_bottom,
        ) - js_max(
            self.absolute_position.y + self.border_margin_top,
            psi.absolute_position.y + psi.border_margin_top,
        );
        overlap_width > 0.0 && overlap_height > 0.0
    }

    /// Whether `psi`'s margins lie inside this box's margins.
    pub fn lies_inside_margins(&self, psi: &BoundingBox) -> bool {
        let (ax, ay) = (self.absolute_position.x, self.absolute_position.y);
        let (px, py) = (psi.absolute_position.x, psi.absolute_position.y);
        let left_margin_inside = (ax + self.border_margin_left) <= (px + psi.border_margin_left)
            && (px + psi.border_margin_left) <= (ax + self.border_margin_right);
        let right_margin_inside = (ax + self.border_margin_left) <= (px + psi.border_margin_right)
            && (px + psi.border_margin_right) <= (ax + self.border_margin_right);
        if left_margin_inside && right_margin_inside {
            let top_margin_inside = (ay + self.border_margin_top) <= (py + psi.border_margin_top)
                && (py + psi.border_margin_top) <= (ay + self.border_margin_bottom);
            let bottom_margin_inside = (ay + self.border_margin_top) <= (py + psi.border_margin_bottom)
                && (py + psi.border_margin_bottom) <= (ay + self.border_margin_bottom);
            if top_margin_inside && bottom_margin_inside {
                return true;
            }
        }
        false
    }

    pub fn point_lies_inside_margins(&self, position: PointF2D) -> bool {
        let x_inside = (self.absolute_position.x + self.border_margin_left) <= position.x
            && position.x <= (self.absolute_position.x + self.border_margin_right);
        if x_inside {
            let y_inside = (self.absolute_position.y + self.border_margin_top) <= position.y
                && position.y <= (self.absolute_position.y + self.border_margin_bottom);
            if y_inside {
                return true;
            }
        }
        false
    }

    fn calculate_rectangle(&mut self) {
        self.upper_left_corner = PointF2D::new(self.border_left, self.border_top);
        self.size = SizeF2D::new(self.border_right - self.border_left, self.border_bottom - self.border_top);
        self.bounding_rectangle =
            Some(RectangleF2D::create_from_location_and_size(&self.upper_left_corner, &self.size));
    }

    fn calculate_margin_rectangle(&mut self) {
        self.upper_left_margin_corner = PointF2D::new(self.border_margin_left(), self.border_margin_top());
        self.margin_size = SizeF2D::new(
            self.border_margin_right() - self.border_margin_left(),
            self.border_margin_bottom() - self.border_margin_top(),
        );
        self.bounding_margin_rectangle =
            Some(RectangleF2D::create_from_location_and_size(&self.upper_left_margin_corner, &self.margin_size));
    }

    fn shift_x(&mut self, d: f64) {
        // `relativePosition.x += d; absolutePosition.x += d;` (twice on the same point if aliased)
        let rx = self.relative_position.x + d;
        self.set_relative_x(rx);
        let ax = self.absolute_position.x + d;
        self.set_absolute_x(ax);
    }

    fn shift_y(&mut self, d: f64) {
        let ry = self.relative_position.y + d;
        self.set_relative_y(ry);
        let ay = self.absolute_position.y + d;
        self.set_absolute_y(ay);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColDirEnum {
    Left = 0,
    Right = 1,
    Up = 2,
    Down = 3,
    NotYetDefined = 4,
}

/// Every box that takes part in a tree. Owned by `GraphicalMusicSheet`.
#[derive(Clone, Debug, Default)]
pub struct BoundingBoxArena {
    boxes: Vec<BoundingBox>,
}

impl Index<BoundingBoxIx> for BoundingBoxArena {
    type Output = BoundingBox;
    fn index(&self, ix: BoundingBoxIx) -> &BoundingBox {
        &self.boxes[ix.ix()]
    }
}

impl IndexMut<BoundingBoxIx> for BoundingBoxArena {
    fn index_mut(&mut self, ix: BoundingBoxIx) -> &mut BoundingBox {
        &mut self.boxes[ix.ix()]
    }
}

impl BoundingBoxArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    /// `new BoundingBox(dataObject, parent, isSymbol)`.
    pub fn create(
        &mut self,
        data_object: Option<GraphicalObjectRef>,
        parent: Option<BoundingBoxIx>,
        is_symbol: bool,
    ) -> BoundingBoxIx {
        let ix = self.add(BoundingBox::new(data_object, is_symbol));
        if let Some(parent) = parent {
            self.set_parent(ix, parent);
        }
        ix
    }

    /// Moves a detached box into the arena (keeps its links as they are).
    pub fn add(&mut self, bb: BoundingBox) -> BoundingBoxIx {
        self.boxes.push(bb);
        BoundingBoxIx::new(self.boxes.len() - 1)
    }

    /// `Parent = value`: removes the box from its old parent's children, appends it to the new
    /// parent's (OSMD logs an error and keeps the list if it is already there).
    pub fn set_parent(&mut self, ix: BoundingBoxIx, value: BoundingBoxIx) {
        if let Some(old) = self.boxes[ix.ix()].parent {
            let children = &mut self.boxes[old.ix()].child_elements;
            if let Some(index) = children.iter().position(|&c| c == ix) {
                children.remove(index);
            }
        }
        self.boxes[ix.ix()].parent = Some(value);
        let children = &mut self.boxes[value.ix()].child_elements;
        if !children.contains(&ix) {
            children.push(ix);
        }
    }

    pub fn set_absolute_position_from_parent(&mut self, ix: BoundingBoxIx) {
        match self[ix].parent {
            Some(parent) => {
                let p = self[parent].absolute_position;
                let bb = &mut self[ix];
                let x = p.x + bb.relative_position.x;
                bb.set_absolute_x(x);
                let y = p.y + bb.relative_position.y;
                bb.set_absolute_y(y);
            }
            None => {
                let bb = &mut self[ix];
                bb.absolute_position = bb.relative_position;
                bb.absolute_is_relative = true;
            }
        }
    }

    /// Adds up the relative positions of the box and all its parents.
    pub fn calculate_absolute_position(&mut self, ix: BoundingBoxIx) {
        let rel = self[ix].relative_position;
        self[ix].set_absolute_x(rel.x);
        self[ix].set_absolute_y(rel.y);
        let mut parent = self[ix].parent;
        while let Some(p) = parent {
            let prel = self[p].relative_position;
            let ax = self[ix].absolute_position.x + prel.x;
            self[ix].set_absolute_x(ax);
            let ay = self[ix].absolute_position.y + prel.y;
            self[ix].set_absolute_y(ay);
            parent = self[p].parent;
        }
    }

    pub fn calculate_absolute_positions_recursive_without_topelement(&mut self, ix: BoundingBoxIx) {
        self[ix].set_absolute_x(0.0);
        self[ix].set_absolute_y(0.0);
        self.calculate_absolute_positions_of_children(ix);
    }

    /// Absolute positions from this box down to the leaves.
    pub fn calculate_absolute_positions_recursive(&mut self, ix: BoundingBoxIx, x: f64, y: f64) {
        let rel = self[ix].relative_position;
        self[ix].set_absolute_x(rel.x + x);
        self[ix].set_absolute_y(rel.y + y);
        self.calculate_absolute_positions_of_children(ix);
    }

    pub fn calculate_absolute_positions_of_children(&mut self, ix: BoundingBoxIx) {
        let len = self[ix].child_elements.len();
        for idx in 0..len {
            let child = self[ix].child_elements[idx];
            let abs = self[ix].absolute_position;
            self.calculate_absolute_positions_recursive(child, abs.x, abs.y);
        }
    }

    /// `calculateBoundingBox(ignoreClasses)`: `ignore` says whether a child's data object is of
    /// an ignored class (only consulted when OSMD's list is non-empty, so pass `None` for `[]`).
    pub fn calculate_bounding_box(&mut self, ix: BoundingBoxIx, ignore: Option<&dyn Fn(GraphicalObjectRef) -> bool>) {
        if self[ix].child_elements.is_empty() {
            return;
        }
        let len = self[ix].child_elements.len();
        for idx in 0..len {
            let child = self[ix].child_elements[idx];
            if let Some(ignore) = ignore {
                // a child without data object crashes OSMD here (`undefined.isInstanceOfClass`)
                let data = self[child].data_object.expect("BoundingBox.calculateBoundingBox: child without dataObject");
                if ignore(data) {
                    continue;
                }
            }
            self.calculate_bounding_box(child, ignore);
        }
        let mut min_left = f64::MAX;
        let mut max_right = NUMBER_MIN_VALUE;
        let mut min_top = f64::MAX;
        let mut max_bottom = NUMBER_MIN_VALUE;
        let mut min_margin_left = f64::MAX;
        let mut max_margin_right = NUMBER_MIN_VALUE;
        let mut min_margin_top = f64::MAX;
        let mut max_margin_bottom = NUMBER_MIN_VALUE;
        if self[ix].is_symbol {
            let bb = &self[ix];
            min_left = bb.border_left;
            max_right = bb.border_right;
            min_top = bb.border_top;
            max_bottom = bb.border_bottom;
            min_margin_left = bb.border_margin_left;
            max_margin_right = bb.border_margin_right;
            min_margin_top = bb.border_margin_top;
            max_margin_bottom = bb.border_margin_bottom;
        }
        for &child in &self[ix].child_elements {
            let c = &self[child];
            let (rx, ry) = (c.relative_position.x, c.relative_position.y);
            min_left = js_min(min_left, rx + c.border_left);
            max_right = js_max(max_right, rx + c.border_right);
            min_top = js_min(min_top, ry + c.border_top);
            max_bottom = js_max(max_bottom, ry + c.border_bottom);
            min_margin_left = js_min(min_margin_left, rx + c.border_margin_left);
            max_margin_right = js_max(max_margin_right, rx + c.border_margin_right);
            min_margin_top = js_min(min_margin_top, ry + c.border_margin_top);
            max_margin_bottom = js_max(max_margin_bottom, ry + c.border_margin_bottom);
        }
        let bb = &mut self[ix];
        bb.border_left = min_left;
        bb.border_right = max_right;
        bb.border_top = min_top;
        bb.border_bottom = max_bottom;
        bb.border_margin_left = min_margin_left;
        bb.border_margin_right = max_margin_right;
        bb.border_margin_top = min_margin_top;
        bb.border_margin_bottom = max_margin_bottom;
        bb.calculate_rectangle();
        bb.calculate_margin_rectangle();
        bb.x_borders_have_been_set = true;
        bb.y_borders_have_been_set = true;
    }

    pub fn calculate_top_bottom_borders(&mut self, ix: BoundingBoxIx) {
        if self[ix].child_elements.is_empty() {
            return;
        }
        let len = self[ix].child_elements.len();
        for idx in 0..len {
            let child = self[ix].child_elements[idx];
            self.calculate_top_bottom_borders(child);
        }
        let mut min_top = f64::MAX;
        let mut max_bottom = NUMBER_MIN_VALUE;
        let mut min_margin_top = f64::MAX;
        let mut max_margin_bottom = NUMBER_MIN_VALUE;
        if self[ix].y_borders_have_been_set {
            let bb = &self[ix];
            min_top = bb.border_top;
            max_bottom = bb.border_bottom;
            min_margin_top = bb.border_margin_top;
            max_margin_bottom = bb.border_margin_bottom;
        }
        for &child in &self[ix].child_elements {
            let c = &self[child];
            let ry = c.relative_position.y;
            min_top = js_min(min_top, ry + c.border_top);
            max_bottom = js_max(max_bottom, ry + c.border_bottom);
            min_margin_top = js_min(min_margin_top, ry + c.border_margin_top);
            max_margin_bottom = js_max(max_margin_bottom, ry + c.border_margin_bottom);
        }
        let bb = &mut self[ix];
        bb.border_top = min_top;
        bb.border_bottom = max_bottom;
        bb.border_margin_top = min_margin_top;
        bb.border_margin_bottom = max_margin_bottom;
        bb.calculate_rectangle();
        bb.calculate_margin_rectangle();
    }

    /// Moves `ix` (starting at `position`) along `direction` until its margins no longer
    /// overlap any symbol box in `placement_psi`'s subtree.
    pub fn compute_non_overlapping_position_with_margin(
        &mut self,
        ix: BoundingBoxIx,
        placement_psi: BoundingBoxIx,
        direction: ColDirEnum,
        position: PointF2D,
    ) {
        self[ix].set_relative_position(PointF2D::new(position.x, position.y));
        self.set_absolute_position_from_parent(ix);
        loop {
            let has_been_moved = match direction {
                ColDirEnum::Left | ColDirEnum::Right => {
                    let current_position = self[ix].relative_position.x;
                    self.calculate_margin_position_along_direction(placement_psi, ix, direction);
                    (current_position - self[ix].relative_position.x).abs() > 0.001
                }
                ColDirEnum::Up | ColDirEnum::Down => {
                    let current_position = self[ix].relative_position.y;
                    self.calculate_margin_position_along_direction(placement_psi, ix, direction);
                    (current_position - self[ix].relative_position.y).abs() > 0.001
                }
                ColDirEnum::NotYetDefined => panic!("ArgumentOutOfRangeException: direction"),
            };
            if !has_been_moved {
                break;
            }
        }
    }

    /// As [`Self::compute_non_overlapping_position_with_margin`], without margins.
    pub fn compute_non_overlapping_position(
        &mut self,
        ix: BoundingBoxIx,
        placement_psi: BoundingBoxIx,
        direction: ColDirEnum,
        position: PointF2D,
    ) {
        self[ix].set_relative_position(PointF2D::new(position.x, position.y));
        self.set_absolute_position_from_parent(ix);
        loop {
            let has_been_moved = match direction {
                ColDirEnum::Left | ColDirEnum::Right => {
                    let current_position = self[ix].relative_position.x;
                    self.calculate_position_along_direction(placement_psi, ix, direction);
                    (current_position - self[ix].relative_position.x).abs() > 0.0001
                }
                ColDirEnum::Up | ColDirEnum::Down => {
                    let current_position = self[ix].relative_position.y;
                    self.calculate_position_along_direction(placement_psi, ix, direction);
                    (current_position - self[ix].relative_position.y).abs() > 0.0001
                }
                ColDirEnum::NotYetDefined => panic!("ArgumentOutOfRangeException: direction"),
            };
            if !has_been_moved {
                break;
            }
        }
    }

    /// `getClickedObjectOfType<T>`: the TS cast filters nothing, so this is the first data object
    /// (pre-order) whose box contains the point.
    pub fn get_clicked_object_of_type(
        &self,
        ix: BoundingBoxIx,
        click_position: PointF2D,
    ) -> Option<GraphicalObjectRef> {
        let bb = &self[ix];
        if bb.point_lies_inside_borders(click_position)
            && let Some(obj) = bb.data_object
        {
            return Some(obj);
        }
        for &psi in &bb.child_elements {
            if let Some(inner) = self.get_clicked_object_of_type(psi, click_position) {
                return Some(inner);
            }
        }
        None
    }

    /// `getObjectsInRegion(region, liesInside, className)`; `is_of_class` replaces the class name
    /// (`GraphicalObject` by default, i.e. every data object).
    pub fn get_objects_in_region(
        &self,
        ix: BoundingBoxIx,
        region: &BoundingBox,
        lies_inside: bool,
        is_of_class: &dyn Fn(GraphicalObjectRef) -> bool,
    ) -> Vec<GraphicalObjectRef> {
        let mut result = Vec::new();
        for &child in &self[ix].child_elements {
            result.extend(self.get_objects_in_region(child, region, lies_inside, is_of_class));
        }
        let bb = &self[ix];
        if let Some(obj) = bb.data_object
            && is_of_class(obj)
        {
            if lies_inside {
                if region.lies_inside_borders(bb) {
                    result.push(obj);
                }
            } else if region.collision_detection(bb) {
                result.push(obj);
            }
        }
        result
    }

    /// `placement` is the "known" element (e.g. a staff entry) and `to_be_placed` one of its
    /// descendants (e.g. an accidental): shifts `to_be_placed` out of every colliding symbol.
    fn calculate_margin_position_along_direction(
        &mut self,
        placement: BoundingBoxIx,
        to_be_placed: BoundingBoxIx,
        direction: ColDirEnum,
    ) {
        if placement == to_be_placed {
            return;
        }
        let this = &self[placement];
        let tbp = &self[to_be_placed];
        if this.is_symbol && this.margin_collision_detection(tbp) {
            let shift_distance = match direction {
                ColDirEnum::Left => {
                    (this.absolute_position.x + this.border_margin_left)
                        - (tbp.absolute_position.x + tbp.border_margin_right)
                }
                ColDirEnum::Right => {
                    (this.absolute_position.x + this.border_margin_right)
                        - (tbp.absolute_position.x + tbp.border_margin_left)
                }
                ColDirEnum::Up => {
                    (this.absolute_position.y + this.border_margin_top)
                        - (tbp.absolute_position.y + tbp.border_margin_bottom)
                }
                ColDirEnum::Down => {
                    (this.absolute_position.y + this.border_margin_bottom)
                        - (tbp.absolute_position.y + tbp.border_margin_top)
                }
                ColDirEnum::NotYetDefined => panic!("ArgumentOutOfRangeException: direction"),
            };
            match direction {
                ColDirEnum::Left | ColDirEnum::Right => self[to_be_placed].shift_x(shift_distance),
                _ => self[to_be_placed].shift_y(shift_distance),
            }
            return;
        }
        let len = self[placement].child_elements.len();
        for idx in 0..len {
            let child = self[placement].child_elements[idx];
            self.calculate_margin_position_along_direction(child, to_be_placed, direction);
        }
    }

    fn calculate_position_along_direction(
        &mut self,
        placement: BoundingBoxIx,
        to_be_placed: BoundingBoxIx,
        direction: ColDirEnum,
    ) {
        if placement == to_be_placed {
            return;
        }
        let this = &self[placement];
        let tbp = &self[to_be_placed];
        if this.is_symbol && this.collision_detection(tbp) {
            let shift_distance = match direction {
                ColDirEnum::Left => {
                    (this.absolute_position.x + this.border_left) - (tbp.absolute_position.x + tbp.border_right)
                }
                ColDirEnum::Right => {
                    (this.absolute_position.x + this.border_right) - (tbp.absolute_position.x + tbp.border_left)
                }
                ColDirEnum::Up => {
                    (this.absolute_position.y + this.border_top) - (tbp.absolute_position.y + tbp.border_bottom)
                }
                ColDirEnum::Down => {
                    (this.absolute_position.y + this.border_bottom) - (tbp.absolute_position.y + tbp.border_top)
                }
                ColDirEnum::NotYetDefined => panic!("ArgumentOutOfRangeException: direction"),
            };
            match direction {
                ColDirEnum::Left | ColDirEnum::Right => self[to_be_placed].shift_x(shift_distance),
                _ => self[to_be_placed].shift_y(shift_distance),
            }
            return;
        }
        let len = self[placement].child_elements.len();
        for idx in 0..len {
            let child = self[placement].child_elements[idx];
            self.calculate_position_along_direction(child, to_be_placed, direction);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bordered(left: f64, right: f64, top: f64, bottom: f64) -> BoundingBox {
        let mut bb = BoundingBox::new(None, false);
        bb.set_border_left(left);
        bb.set_border_right(right);
        bb.set_border_top(top);
        bb.set_border_bottom(bottom);
        bb
    }

    fn at(mut bb: BoundingBox, x: f64, y: f64) -> BoundingBox {
        bb.set_absolute_position(PointF2D::new(x, y));
        bb
    }

    #[test]
    fn collision_counts_touching_margin_collision_does_not() {
        let mut a = at(bordered(0.0, 2.0, 0.0, 2.0), 0.0, 0.0);
        let mut b = at(bordered(0.0, 2.0, 0.0, 2.0), 2.0, 0.0);
        assert!(a.collision_detection(&b));
        a.set_border_margin_left(0.0);
        a.set_border_margin_right(2.0);
        a.set_border_margin_top(0.0);
        a.set_border_margin_bottom(2.0);
        b.set_border_margin_left(0.0);
        b.set_border_margin_right(2.0);
        b.set_border_margin_top(0.0);
        b.set_border_margin_bottom(2.0);
        assert!(!a.margin_collision_detection(&b));
        b.set_absolute_position(PointF2D::new(1.5, 1.0));
        assert!(a.margin_collision_detection(&b));
        b.set_absolute_position(PointF2D::new(2.5, 0.0));
        assert!(!a.collision_detection(&b));
    }

    #[test]
    fn margin_collision_uses_raw_margins_not_clamped_getters() {
        // margins never set (0) while borders are wider: the getters clamp to the borders,
        // the collision test does not
        let a = at(bordered(-1.0, 1.0, -1.0, 1.0), 0.0, 0.0);
        let b = at(bordered(-1.0, 1.0, -1.0, 1.0), 0.5, 0.5);
        assert!(a.collision_detection(&b));
        assert!(!a.margin_collision_detection(&b));
        assert_eq!(a.border_margin_left(), -1.0);
        assert_eq!(a.border_margin_right(), 1.0);
    }

    #[test]
    fn lies_inside_and_points() {
        let outer = at(bordered(0.0, 10.0, 0.0, 10.0), 0.0, 0.0);
        let inner = at(bordered(0.0, 2.0, 0.0, 2.0), 3.0, 3.0);
        let crossing = at(bordered(0.0, 2.0, 0.0, 2.0), 9.0, 3.0);
        assert!(outer.lies_inside_borders(&inner));
        assert!(!outer.lies_inside_borders(&crossing));
        assert!(outer.point_lies_inside_borders(PointF2D::new(10.0, 0.0)));
        assert!(!outer.point_lies_inside_borders(PointF2D::new(10.1, 0.0)));
        // zero margins: the margin box is the point at the origin
        assert!(outer.point_lies_inside_margins(PointF2D::new(0.0, 0.0)));
        assert!(!outer.point_lies_inside_margins(PointF2D::new(0.1, 0.0)));
        assert!(!outer.lies_inside_margins(&inner));
    }

    #[test]
    fn rectangles_follow_borders() {
        let mut bb = bordered(-1.0, 3.0, -2.0, 2.0);
        assert_eq!(bb.size(), SizeF2D::new(4.0, 4.0));
        assert_eq!(bb.bounding_rectangle(), Some(RectangleF2D::new(-1.0, -2.0, 4.0, 4.0)));
        assert_eq!(bb.bounding_margin_rectangle(), None);
        bb.set_border_margin_left(-1.5);
        assert_eq!(bb.upper_left_margin_corner(), PointF2D::new(-1.5, -2.0));
        assert_eq!(bb.margin_size(), SizeF2D::new(4.5, 4.0));
        assert_eq!(bb.center(), PointF2D::new(1.5, 0.0));
    }

    #[test]
    fn parent_links_and_absolute_positions() {
        let mut a = BoundingBoxArena::new();
        let root = a.create(None, None, false);
        let mid = a.create(None, Some(root), false);
        let leaf = a.create(None, Some(mid), false);
        a[root].set_relative_position(PointF2D::new(1.0, 2.0));
        a[mid].set_relative_position(PointF2D::new(10.0, 20.0));
        a[leaf].set_relative_position(PointF2D::new(100.0, 200.0));
        a.calculate_absolute_position(leaf);
        assert_eq!(a[leaf].absolute_position(), PointF2D::new(111.0, 222.0));
        a.calculate_absolute_positions_recursive(root, 0.5, 0.5);
        assert_eq!(a[mid].absolute_position(), PointF2D::new(11.5, 22.5));
        assert_eq!(a[leaf].absolute_position(), PointF2D::new(111.5, 222.5));
        a.calculate_absolute_positions_recursive_without_topelement(root);
        assert_eq!(a[root].absolute_position(), PointF2D::new(0.0, 0.0));
        assert_eq!(a[leaf].absolute_position(), PointF2D::new(110.0, 220.0));

        // re-parenting moves the child
        a.set_parent(leaf, root);
        assert_eq!(a[root].child_elements(), &[mid, leaf]);
        assert!(a[mid].child_elements().is_empty());
        a.set_parent(leaf, root);
        assert_eq!(a[root].child_elements(), &[mid, leaf]);
    }

    #[test]
    fn absolute_position_from_missing_parent_aliases_relative() {
        let mut a = BoundingBoxArena::new();
        let bb = a.create(None, None, false);
        a[bb].set_relative_position(PointF2D::new(1.0, 1.0));
        a.set_absolute_position_from_parent(bb);
        a[bb].set_relative_x(5.0);
        assert_eq!(a[bb].absolute_position().x, 5.0);
        a[bb].set_absolute_y(7.0);
        assert_eq!(a[bb].relative_position().y, 7.0);
        // the shift in calculate*PositionAlongDirection hits the shared point twice
        a[bb].shift_x(1.0);
        assert_eq!(a[bb].relative_position().x, 7.0);
        // assigning a new relative position ends the aliasing
        a[bb].set_relative_position(PointF2D::new(0.0, 0.0));
        assert_eq!(a[bb].absolute_position(), PointF2D::new(7.0, 7.0));
        a[bb].set_relative_x(3.0);
        assert_eq!(a[bb].absolute_position().x, 7.0);
    }

    #[test]
    fn calculate_bounding_box_unions_children_and_keeps_min_value_quirk() {
        let mut a = BoundingBoxArena::new();
        let root = a.create(None, None, false);
        let c1 = a.create(None, Some(root), false);
        let c2 = a.create(None, Some(root), false);
        a[c1] = {
            let mut bb = bordered(-1.0, -0.5, -3.0, -2.0);
            bb.parent = Some(root);
            bb
        };
        a[c2].set_border_left(-4.0);
        a[c2].set_border_right(-2.0);
        a[c2].set_border_top(-1.0);
        a[c2].set_border_bottom(-0.5);
        a[c2].set_relative_position(PointF2D::new(1.0, 0.0));
        a.calculate_bounding_box(root, None);
        let r = &a[root];
        assert_eq!(r.border_left(), -3.0);
        // every right/bottom is negative: Number.MIN_VALUE (5e-324) wins
        assert_eq!(r.border_right(), NUMBER_MIN_VALUE);
        assert_eq!(r.border_top(), -3.0);
        assert_eq!(r.border_bottom(), NUMBER_MIN_VALUE);
        assert!(r.x_borders_have_been_set && r.y_borders_have_been_set);
        // margins were never set on the children: raw 0 values are used
        assert_eq!(r.border_margin_left, 0.0);
    }

    #[test]
    fn calculate_bounding_box_symbol_starts_from_own_borders_and_ignores() {
        let mut a = BoundingBoxArena::new();
        let root = a.create(None, None, true);
        a[root].set_border_left(-1.0);
        a[root].set_border_right(1.0);
        a[root].set_border_top(-1.0);
        a[root].set_border_bottom(1.0);
        let child = a.create(
            Some(GraphicalObjectRef::Page(crate::musical_score::graphical::ix::GraphicalMusicPageIx(0))),
            Some(root),
            false,
        );
        let grandchild = a.create(None, Some(child), false);
        a[grandchild].set_border_right(10.0);
        a[child].set_relative_position(PointF2D::new(0.5, 0.0));
        a[child].set_border_right(2.0);
        let ignore_pages = |o: GraphicalObjectRef| matches!(o, GraphicalObjectRef::Page(_));
        a.calculate_bounding_box(root, Some(&ignore_pages));
        // the child was not recalculated (its grandchild would widen it) but still counts
        assert_eq!(a[child].border_right(), 2.0);
        assert_eq!(a[root].border_right(), 2.5);
        assert_eq!(a[root].border_left(), -1.0);
        a.calculate_bounding_box(root, None);
        assert_eq!(a[child].border_right(), 10.0);
    }

    #[test]
    fn calculate_top_bottom_borders_respects_y_borders_flag() {
        let mut a = BoundingBoxArena::new();
        let root = a.create(None, None, false);
        let c = a.create(None, Some(root), false);
        a[c].set_border_top(-2.0);
        a[c].set_border_bottom(3.0);
        a[c].set_relative_position(PointF2D::new(0.0, 1.0));
        a[root].set_border_top(-5.0);
        a.calculate_top_bottom_borders(root);
        assert_eq!(a[root].border_top(), -1.0);
        assert_eq!(a[root].border_bottom(), 4.0);
        a[root].set_border_top(-5.0);
        a[root].y_borders_have_been_set = true;
        a.calculate_top_bottom_borders(root);
        assert_eq!(a[root].border_top(), -5.0);
    }

    fn placement_tree() -> (BoundingBoxArena, BoundingBoxIx, BoundingBoxIx, BoundingBoxIx) {
        // a staff entry with one notehead symbol at x 0..2 and an accidental to place left of it
        let mut a = BoundingBoxArena::new();
        let entry = a.create(None, None, false);
        let head = a.create(None, Some(entry), true);
        a[head].set_border_left(0.0);
        a[head].set_border_right(2.0);
        a[head].set_border_top(-0.5);
        a[head].set_border_bottom(0.5);
        a[head].set_border_margin_left(-0.2);
        a[head].set_border_margin_right(2.2);
        a[head].set_border_margin_top(-0.7);
        a[head].set_border_margin_bottom(0.7);
        let acc = a.create(None, Some(entry), false);
        a[acc].set_border_left(-1.0);
        a[acc].set_border_right(0.0);
        a[acc].set_border_top(-1.0);
        a[acc].set_border_bottom(1.0);
        a[acc].set_border_margin_left(-1.1);
        a[acc].set_border_margin_right(0.1);
        a[acc].set_border_margin_top(-1.1);
        a[acc].set_border_margin_bottom(1.1);
        a.calculate_absolute_positions_recursive(entry, 0.0, 0.0);
        (a, entry, head, acc)
    }

    #[test]
    fn non_overlapping_position_left() {
        let (mut a, entry, _head, acc) = placement_tree();
        a.compute_non_overlapping_position(acc, entry, ColDirEnum::Left, PointF2D::new(1.0, 0.0));
        // touching the head is a collision: moved to its left border, then once more by 0
        assert_eq!(a[acc].relative_position().x, 0.0);
        assert!(a[acc].relative_position_has_been_set());
        a.compute_non_overlapping_position_with_margin(acc, entry, ColDirEnum::Left, PointF2D::new(1.0, 0.0));
        let x = a[acc].relative_position().x;
        assert!((x - -0.3).abs() < 1e-12, "{x}");
    }

    #[test]
    fn non_overlapping_position_up_and_down() {
        let (mut a, entry, _head, acc) = placement_tree();
        a.compute_non_overlapping_position_with_margin(acc, entry, ColDirEnum::Up, PointF2D::new(1.0, 0.0));
        let y = a[acc].relative_position().y;
        assert!((y - -1.8).abs() < 1e-12, "{y}");
        a.compute_non_overlapping_position_with_margin(acc, entry, ColDirEnum::Down, PointF2D::new(1.0, 0.0));
        let y = a[acc].relative_position().y;
        assert!((y - 1.8).abs() < 1e-12, "{y}");
        // without a parent the shift is applied twice to the aliased point
        let lone = a.create(None, None, false);
        a[lone] = a[acc].clone();
        a[lone].parent = None;
        a.compute_non_overlapping_position(lone, entry, ColDirEnum::Right, PointF2D::new(1.0, 0.0));
        assert_eq!(a[lone].relative_position().x, 5.0);
    }

    #[test]
    fn objects_in_region_and_clicked_object() {
        use crate::musical_score::graphical::ix::{GraphicalMusicPageIx, GraphicalNoteIx};
        let mut a = BoundingBoxArena::new();
        let page = a.create(Some(GraphicalObjectRef::Page(GraphicalMusicPageIx(0))), None, false);
        let n1 = a.create(Some(GraphicalObjectRef::Note(GraphicalNoteIx(1))), Some(page), false);
        let n2 = a.create(Some(GraphicalObjectRef::Note(GraphicalNoteIx(2))), Some(page), false);
        for (n, x) in [(n1, 1.0), (n2, 5.0)] {
            a[n].set_border_right(1.0);
            a[n].set_border_bottom(1.0);
            a[n].set_relative_position(PointF2D::new(x, 0.0));
        }
        a[page].set_border_right(10.0);
        a[page].set_border_bottom(10.0);
        a.calculate_absolute_positions_recursive(page, 0.0, 0.0);
        let region = bordered(0.0, 3.0, 0.0, 3.0);
        let notes = |o: GraphicalObjectRef| matches!(o, GraphicalObjectRef::Note(_));
        assert_eq!(
            a.get_objects_in_region(page, &region, true, &notes),
            vec![GraphicalObjectRef::Note(GraphicalNoteIx(1))]
        );
        let all = a.get_objects_in_region(page, &bordered(0.0, 5.5, 0.0, 0.5), false, &|_| true);
        // children first, then the box itself
        assert_eq!(
            all,
            vec![
                GraphicalObjectRef::Note(GraphicalNoteIx(1)),
                GraphicalObjectRef::Note(GraphicalNoteIx(2)),
                GraphicalObjectRef::Page(GraphicalMusicPageIx(0))
            ]
        );
        assert_eq!(
            a.get_clicked_object_of_type(page, PointF2D::new(5.5, 0.5)),
            Some(GraphicalObjectRef::Page(GraphicalMusicPageIx(0)))
        );
        assert_eq!(a.get_clicked_object_of_type(n1, PointF2D::new(5.5, 0.5)), None);
    }
}
