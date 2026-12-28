use crate::config::AeroMonitorLayout;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const TOP: u8 = 4;
const BOTTOM: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Applies the configured gap around internal SNAPAERO dividers. Positive
/// values separate neighboring snapped windows; negative values overlap their
/// invisible resize borders to close a visible seam. Monitor edges stay flush.
pub fn apply_gap(mut rect: Rect, bounds: Rect, gap: i8) -> Rect {
    let gap = gap as i32;
    if gap == 0 {
        return rect;
    }

    let (left_inset, right_inset) = gap_pair(
        (rect.right - rect.left).max(0),
        rect.left > bounds.left,
        rect.right < bounds.right,
        gap,
    );
    let (top_inset, bottom_inset) = gap_pair(
        (rect.bottom - rect.top).max(0),
        rect.top > bounds.top,
        rect.bottom < bounds.bottom,
        gap,
    );
    rect.left += left_inset;
    rect.right -= right_inset;
    rect.top += top_inset;
    rect.bottom -= bottom_inset;
    rect
}

fn gap_pair(length: i32, low_internal: bool, high_internal: bool, gap: i32) -> (i32, i32) {
    let low = gap / 2;
    let high = gap - low;
    let mut low_inset = if low_internal { low } else { 0 };
    let mut high_inset = if high_internal { high } else { 0 };
    let total = low_inset + high_inset;
    let available = (length - 32).max(0);
    if gap > 0 && total > available {
        low_inset = low_inset * available / total;
        high_inset = available - low_inset;
    }
    (low_inset, high_inset)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKey {
    A,
    D,
    W,
    S,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub rect: Rect,
    pub edge: u8,
    pub segment: usize,
    side_x: u8,
    side_y: u8,
    corner: bool,
    coarse_x: Vec<i32>,
    fine_x: Vec<i32>,
    coarse_y: Vec<i32>,
    fine_y: Vec<i32>,
}

pub fn full_screen_preview(bounds: Rect) -> Option<Preview> {
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
        return None;
    }
    empty_candidate(bounds, TOP, "FullScreen")
}

/// Double a snapped region away from its screen edge, staying within the work area.
pub fn double_from_edge(mut rect: Rect, bounds: Rect) -> Rect {
    let width = rect.right.saturating_sub(rect.left).max(0);
    let height = rect.bottom.saturating_sub(rect.top).max(0);
    if rect.left == bounds.left && rect.right < bounds.right {
        rect.right = rect.right.saturating_add(width).min(bounds.right);
    } else if rect.right == bounds.right && rect.left > bounds.left {
        rect.left = rect.left.saturating_sub(width).max(bounds.left);
    }
    if rect.top == bounds.top && rect.bottom < bounds.bottom {
        rect.bottom = rect.bottom.saturating_add(height).min(bounds.bottom);
    } else if rect.bottom == bounds.bottom && rect.top > bounds.top {
        rect.top = rect.top.saturating_sub(height).max(bounds.top);
    }
    rect
}

/// Set the split positions used by the half-screen fallback for an empty layout.
pub fn set_empty_split(preview: &mut Preview, bounds: Rect, x_percent: u8, y_percent: u8) {
    let mid_x = bounds.left + (bounds.right - bounds.left) * x_percent.clamp(1, 99) as i32 / 100;
    let mid_y = bounds.top + (bounds.bottom - bounds.top) * y_percent.clamp(1, 99) as i32 / 100;
    if preview.edge & LEFT != 0 {
        preview.rect.right = mid_x;
    }
    if preview.edge & RIGHT != 0 {
        preview.rect.left = mid_x;
    }
    if preview.edge & TOP != 0 {
        preview.rect.bottom = mid_y;
    }
    if preview.edge & BOTTOM != 0 {
        preview.rect.top = mid_y;
    }
    preview.coarse_x = vec![bounds.left, mid_x, bounds.right];
    preview.fine_x = preview.coarse_x.clone();
    preview.coarse_y = vec![bounds.top, mid_y, bounds.bottom];
    preview.fine_y = preview.coarse_y.clone();
}

pub fn is_empty_layout(profile: &AeroMonitorLayout) -> bool {
    profile.main_x.is_empty()
        && profile.main_y.is_empty()
        && profile.top.dividers.is_empty()
        && profile.bottom.dividers.is_empty()
        && profile.left.dividers.is_empty()
        && profile.right.dividers.is_empty()
}

/// Computes the exact initial snap rectangle from the editor's monitor model.
/// Main guides divide the full work area; edge ticks only affect their own edge.
pub fn compute_initial_rect(
    bounds: Rect,
    profile: &AeroMonitorLayout,
    pointer: Point,
    threshold: i32,
    empty_behavior: &str,
) -> Option<Preview> {
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    if width <= 0 || height <= 0 {
        return None;
    }
    if threshold <= 0 {
        return None;
    }
    let radius = threshold.saturating_mul(2);
    let near_left = near_axis(pointer.x, bounds.left, threshold);
    let near_right = near_axis(pointer.x, bounds.right, threshold);
    let near_top = near_axis(pointer.y, bounds.top, threshold);
    let near_bottom = near_axis(pointer.y, bounds.bottom, threshold);
    let corner_tl = in_corner(pointer, bounds.left, bounds.top, radius);
    let corner_tr = in_corner(pointer, bounds.right, bounds.top, radius);
    let corner_bl = in_corner(pointer, bounds.left, bounds.bottom, radius);
    let corner_br = in_corner(pointer, bounds.right, bounds.bottom, radius);
    let left = near_left || corner_tl || corner_bl;
    let right = near_right || corner_tr || corner_br;
    let top = near_top || corner_tl || corner_tr;
    let bottom = near_bottom || corner_bl || corner_br;
    if !left && !right && !top && !bottom {
        return None;
    }

    let has_guides = !profile.main_x.is_empty()
        || !profile.main_y.is_empty()
        || !profile.top.dividers.is_empty()
        || !profile.bottom.dividers.is_empty()
        || !profile.left.dividers.is_empty()
        || !profile.right.dividers.is_empty();
    let edge = (if left { LEFT } else { 0 })
        | (if right { RIGHT } else { 0 })
        | (if top { TOP } else { 0 })
        | (if bottom { BOTTOM } else { 0 });
    if !has_guides {
        return empty_candidate(bounds, edge, empty_behavior);
    }

    // At a rounded corner, choose the nearest side once and latch it for the
    // whole Alt-drag. Along an edge this picks which opposite edge owns return ticks.
    let side_x = if left && right {
        if pointer.x - bounds.left <= bounds.right - pointer.x {
            LEFT
        } else {
            RIGHT
        }
    } else if left {
        LEFT
    } else if right {
        RIGHT
    } else if pointer.x - bounds.left <= bounds.right - pointer.x {
        LEFT
    } else {
        RIGHT
    };
    let side_y = if top && bottom {
        if pointer.y - bounds.top <= bounds.bottom - pointer.y {
            TOP
        } else {
            BOTTOM
        }
    } else if top {
        TOP
    } else if bottom {
        BOTTOM
    } else if pointer.y - bounds.top <= bounds.bottom - pointer.y {
        TOP
    } else {
        BOTTOM
    };
    let corner = (left || right) && (top || bottom);

    let main_x = coords(bounds.left, width, &profile.main_x);
    let main_y = coords(bounds.top, height, &profile.main_y);
    let coarse_x = stops(bounds.left, bounds.right, &main_x, &[]);
    let coarse_y = stops(bounds.top, bounds.bottom, &main_y, &[]);
    let top_ticks = coords(bounds.left, width, &profile.top.dividers);
    let bottom_ticks = coords(bounds.left, width, &profile.bottom.dividers);
    let left_ticks = coords(bounds.top, height, &profile.left.dividers);
    let right_ticks = coords(bounds.top, height, &profile.right.dividers);

    let (active_x_ticks, active_y_ticks) = if corner {
        (
            if top { &top_ticks } else { &bottom_ticks },
            if left { &left_ticks } else { &right_ticks },
        )
    } else if top {
        (
            &top_ticks,
            if side_x == LEFT {
                &left_ticks
            } else {
                &right_ticks
            },
        )
    } else if bottom {
        (
            &bottom_ticks,
            if side_x == LEFT {
                &left_ticks
            } else {
                &right_ticks
            },
        )
    } else if left {
        (
            if side_y == TOP {
                &top_ticks
            } else {
                &bottom_ticks
            },
            &left_ticks,
        )
    } else {
        (
            if side_y == TOP {
                &top_ticks
            } else {
                &bottom_ticks
            },
            &right_ticks,
        )
    };
    let fine_x = stops(bounds.left, bounds.right, &main_x, active_x_ticks);
    let fine_y = stops(bounds.top, bounds.bottom, &main_y, active_y_ticks);
    let mut rect = bounds;
    let mut x_slot = 0;
    let mut y_slot = 0;

    if corner {
        if left {
            rect.left = bounds.left;
            rect.right = fine_x.get(1).copied().unwrap_or(bounds.right);
            x_slot = 0;
        } else {
            rect.left = fine_x
                .get(fine_x.len().saturating_sub(2))
                .copied()
                .unwrap_or(bounds.left);
            rect.right = bounds.right;
            x_slot = fine_x.len().saturating_sub(2);
        }
        if top {
            rect.top = bounds.top;
            rect.bottom = fine_y.get(1).copied().unwrap_or(bounds.bottom);
            y_slot = 0;
        } else {
            rect.top = fine_y
                .get(fine_y.len().saturating_sub(2))
                .copied()
                .unwrap_or(bounds.top);
            rect.bottom = bounds.bottom;
            y_slot = fine_y.len().saturating_sub(2);
        }
    } else if top || bottom {
        x_slot = interval_at(&fine_x, pointer.x);
        rect.left = fine_x[x_slot];
        rect.right = fine_x[x_slot + 1];
        if top {
            rect.top = bounds.top;
            rect.bottom = coarse_y.get(1).copied().unwrap_or(bounds.bottom);
        } else {
            let slot = coarse_y.len().saturating_sub(2);
            rect.top = coarse_y[slot];
            rect.bottom = bounds.bottom;
        }
    } else {
        y_slot = interval_at(&fine_y, pointer.y);
        rect.top = fine_y[y_slot];
        rect.bottom = fine_y[y_slot + 1];
        if left {
            rect.left = bounds.left;
            rect.right = coarse_x.get(1).copied().unwrap_or(bounds.right);
        } else {
            let slot = coarse_x.len().saturating_sub(2);
            rect.left = coarse_x[slot];
            rect.right = bounds.right;
        }
    }

    Some(Preview {
        rect,
        edge,
        segment: (edge as usize) * 1_000_000 + x_slot * 1000 + y_slot,
        side_x,
        side_y,
        corner,
        coarse_x,
        fine_x,
        coarse_y,
        fine_y,
    })
}

/// Applies a single configured key step to the snapped rectangle.
pub fn step_rect(preview: &mut Preview, key: StepKey) -> bool {
    let rect = &mut preview.rect;
    if preview.corner {
        let changed = match key {
            StepKey::A | StepKey::D => {
                let low = preview.side_x == RIGHT;
                move_boundary(rect, true, low, key == StepKey::A, &preview.fine_x)
            }
            StepKey::W | StepKey::S => {
                let low = preview.side_y == BOTTOM;
                move_boundary(rect, false, low, key == StepKey::W, &preview.fine_y)
            }
        };
        return changed;
    }

    if preview.edge & (TOP | BOTTOM) != 0 {
        match key {
            StepKey::A | StepKey::D => {
                let low = if rect.right == preview.coarse_x.last().copied().unwrap_or(rect.right) {
                    true
                } else if rect.left == preview.coarse_x.first().copied().unwrap_or(rect.left) {
                    false
                } else {
                    key == StepKey::A
                };
                move_boundary(rect, true, low, key == StepKey::A, &preview.fine_x)
            }
            StepKey::S if preview.edge & TOP != 0 => {
                move_boundary(rect, false, false, false, &preview.coarse_y)
            }
            StepKey::W if preview.edge & TOP != 0 => {
                move_boundary(rect, false, false, true, &preview.fine_y)
            }
            StepKey::W if preview.edge & BOTTOM != 0 => {
                move_boundary(rect, false, true, true, &preview.coarse_y)
            }
            StepKey::S if preview.edge & BOTTOM != 0 => {
                move_boundary(rect, false, true, false, &preview.fine_y)
            }
            _ => false,
        }
    } else {
        match key {
            StepKey::A if preview.edge & RIGHT != 0 => {
                move_boundary(rect, true, true, true, &preview.coarse_x)
            }
            StepKey::D if preview.edge & RIGHT != 0 => {
                move_boundary(rect, true, true, false, &preview.fine_x)
            }
            StepKey::D if preview.edge & LEFT != 0 => {
                move_boundary(rect, true, false, false, &preview.coarse_x)
            }
            StepKey::A if preview.edge & LEFT != 0 => {
                move_boundary(rect, true, false, true, &preview.fine_x)
            }
            StepKey::W | StepKey::S => {
                let low = if rect.bottom == preview.coarse_y.last().copied().unwrap_or(rect.bottom)
                {
                    true
                } else if rect.top == preview.coarse_y.first().copied().unwrap_or(rect.top) {
                    false
                } else {
                    key == StepKey::W
                };
                move_boundary(rect, false, low, key == StepKey::W, &preview.fine_y)
            }
            _ => false,
        }
    }
}

fn move_boundary(
    rect: &mut Rect,
    horizontal: bool,
    low: bool,
    toward_low: bool,
    guides: &[i32],
) -> bool {
    let (current, opposite) = match (horizontal, low) {
        (true, true) => (rect.left, rect.right),
        (true, false) => (rect.right, rect.left),
        (false, true) => (rect.top, rect.bottom),
        (false, false) => (rect.bottom, rect.top),
    };
    let target = if toward_low {
        guides
            .iter()
            .copied()
            .filter(|value| *value < current)
            .max()
    } else {
        guides
            .iter()
            .copied()
            .filter(|value| *value > current)
            .min()
    };
    let Some(target) = target else { return false };
    let valid = if low {
        target < opposite
    } else {
        target > opposite
    };
    if !valid {
        return false;
    }
    match (horizontal, low) {
        (true, true) => rect.left = target,
        (true, false) => rect.right = target,
        (false, true) => rect.top = target,
        (false, false) => rect.bottom = target,
    }
    true
}

fn empty_candidate(bounds: Rect, edge: u8, behavior: &str) -> Option<Preview> {
    if behavior == "NoOp" {
        return None;
    }
    let mut rect = bounds;
    let mid_x = (bounds.left + bounds.right) / 2;
    let mid_y = (bounds.top + bounds.bottom) / 2;
    if behavior == "WindowsHalf" {
        if edge & LEFT != 0 {
            rect.right = mid_x;
        } else if edge & RIGHT != 0 {
            rect.left = mid_x;
        }
        if edge & TOP != 0 {
            rect.bottom = mid_y;
        } else if edge & BOTTOM != 0 {
            rect.top = mid_y;
        }
    }
    Some(Preview {
        rect,
        edge,
        segment: edge as usize,
        side_x: if edge & LEFT != 0 { LEFT } else { RIGHT },
        side_y: if edge & TOP != 0 { TOP } else { BOTTOM },
        corner: edge & (LEFT | RIGHT) != 0 && edge & (TOP | BOTTOM) != 0,
        coarse_x: vec![bounds.left, mid_x, bounds.right],
        fine_x: vec![bounds.left, mid_x, bounds.right],
        coarse_y: vec![bounds.top, mid_y, bounds.bottom],
        fine_y: vec![bounds.top, mid_y, bounds.bottom],
    })
}

fn coords(start: i32, length: i32, values: &[u8]) -> Vec<i32> {
    values
        .iter()
        .map(|value| start + length * (*value as i32) / 100)
        .collect()
}

fn stops(min: i32, max: i32, main: &[i32], ticks: &[i32]) -> Vec<i32> {
    let mut values = vec![min, max];
    values.extend(
        main.iter()
            .chain(ticks)
            .copied()
            .filter(|value| *value > min && *value < max),
    );
    values.sort_unstable();
    let mut merged = Vec::with_capacity(values.len());
    for value in values {
        if let Some(last) = merged.last_mut() {
            if value - *last <= 3 {
                if value == max {
                    *last = max;
                }
                continue;
            }
        }
        merged.push(value);
    }
    if merged.first().copied() != Some(min) {
        merged.insert(0, min);
    }
    if merged.last().copied() != Some(max) {
        merged.push(max);
    }
    merged
}

fn interval_at(stops: &[i32], coordinate: i32) -> usize {
    stops
        .windows(2)
        .position(|pair| coordinate < pair[1])
        .unwrap_or_else(|| stops.len().saturating_sub(2))
}

fn near_axis(value: i32, edge: i32, threshold: i32) -> bool {
    (value - edge).abs() <= threshold
}

fn in_corner(point: Point, x: i32, y: i32, radius: i32) -> bool {
    let dx = point.x as i64 - x as i64;
    let dy = point.y as i64 - y as i64;
    dx * dx + dy * dy <= radius as i64 * radius as i64
}
