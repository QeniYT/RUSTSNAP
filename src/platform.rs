use crate::config::{AeroMonitorLayout, ZoneMonitorLayout};

#[cfg(target_os = "windows")]
pub fn register_instance(allow_multiple: bool) -> bool {
    use std::sync::OnceLock;
    static INSTANCE: OnceLock<isize> = OnceLock::new();
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *const std::ffi::c_void, owner: i32, name: *const u16)
        -> isize;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: isize) -> i32;
    }
    if INSTANCE.get().is_some() {
        return true;
    }
    let name: Vec<u16> = "Local\\RustSnap.Desktop.Instance\0"
        .encode_utf16()
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle == 0 {
        return true;
    }
    let exists = unsafe { GetLastError() } == 183;
    if exists && !allow_multiple {
        unsafe { CloseHandle(handle) };
        return false;
    }
    let _ = INSTANCE.set(handle);
    true
}

#[cfg(not(target_os = "windows"))]
pub fn register_instance(_: bool) -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorDescriptor {
    pub id: String,
    pub label: String,
    pub bounds: [i32; 4],
    pub work_area: [i32; 4],
    pub primary: bool,
}

#[derive(Clone, Debug)]
pub struct GeneralOptions {
    pub auto_focus: bool,
    pub aero_snap: bool,
    pub mdi_support: bool,
    pub resize_all: bool,
    pub smart_aero: bool,
    pub smarter_aero: bool,
    pub zone_enabled: bool,
    pub zone_activation_key: u16,
    pub snap_enabled: bool,
    pub snap_with_shift: bool,
    pub avoid_alt_click: bool,
    pub center_zone_percent: u8,
    pub center_zone_percent_y: u8,
    pub screen_snap_threshold: u8,
    pub window_snap_threshold: u8,
    pub screen_snap_gap: u8,
    pub window_snap_gap: u8,
    pub aero_threshold: u8,
    pub aero_gap: i8,
    pub aero_horizontal: u8,
    pub aero_vertical: u8,
    pub resize_timer: u8,
    pub enable_fullscreen: bool,
    pub disable_maximized: bool,
    pub aero_top_maximize: bool,
    pub aero_shift_double: bool,
    pub maximize_when_fitting: bool,
    pub restore_title_click: bool,
    pub watchdog_hooks: bool,
    pub notify_win_event: bool,
    pub aero_keys: [u16; 4],
    pub aero_monitors: Vec<AeroMonitorLayout>,
    pub aero_empty_behavior: String,
    pub zone_gap: u8,
    pub zone_monitors: Vec<ZoneMonitorLayout>,
    pub center_mode: String,
    pub snap_mode: String,
}

#[derive(Clone, Debug)]
pub struct MouseRuntimeOptions {
    pub bindings: [[u8; 7]; 5],
    pub title_without_hotkey: bool,
    pub title_with_hotkey: bool,
    pub alternate_modifier: u16,
    pub hotclicks: [bool; 3],
    pub long_move_action: u8,
    pub long_resize_action: u8,
    pub long_delay_ms: u16,
    pub drag_deadzone: u8,
    pub double_click: bool,
    pub drag_opacity: u8,
    pub opacity_scope_window: bool,
    pub volume_scope_system: bool,
    pub opacity_step: u8,
    pub volume_step: u8,
    pub inversion_modifier: u16,
    pub kill_safety: u8,
    pub long_left_click_move: bool,
    pub ghost_resize: bool,
}

impl Default for MouseRuntimeOptions {
    fn default() -> Self {
        Self {
            bindings: [[1, 2, 7, 8, 10, 28, 27]; 5],
            title_without_hotkey: false,
            title_with_hotkey: true,
            alternate_modifier: 0x10,
            hotclicks: [false; 3],
            long_move_action: 0,
            long_resize_action: 0,
            long_delay_ms: 300,
            drag_deadzone: 5,
            double_click: true,
            drag_opacity: 85,
            opacity_scope_window: true,
            volume_scope_system: true,
            opacity_step: 5,
            volume_step: 5,
            inversion_modifier: 0,
            kill_safety: 0,
            long_left_click_move: false,
            ghost_resize: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct KeyboardHotkey {
    pub key: u16,
    pub modifiers: u8,
    pub action: u8,
    pub apply_to_pointed_window: bool,
}

#[derive(Clone, Debug, Default)]
pub struct KeyboardRuntimeOptions {
    pub hotkeys: Vec<KeyboardHotkey>,
    pub action_without_click: u8,
    pub pause_scroll_lock: bool,
    pub block_alt_menu: bool,
}

const RESIZE_LEFT: u8 = 1;
const RESIZE_RIGHT: u8 = 2;
const RESIZE_TOP: u8 = 4;
const RESIZE_BOTTOM: u8 = 8;

fn modifier_mask(pressed: [bool; 8]) -> u8 {
    pressed
        .into_iter()
        .enumerate()
        .fold(0, |mask, (index, is_pressed)| {
            mask | (u8::from(is_pressed) << index)
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResizeRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResizePoint {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResizeZone {
    Edges(u8),
    CenterAll { sign_x: i8, sign_y: i8 },
    Move,
}

#[derive(Clone, Copy, Debug)]
struct ResizeSnapSettings {
    screen_enabled: bool,
    windows_enabled: bool,
    windows_inside: bool,
    screen_threshold: i32,
    window_threshold: i32,
    screen_gap: i32,
    window_gap: i32,
}

#[cfg(test)]
fn hit_test_resize_zone(
    rect: ResizeRect,
    cursor: ResizePoint,
    percent: u8,
    center_mode: u8,
) -> Option<ResizeZone> {
    hit_test_resize_zone_xy(rect, cursor, percent, percent, center_mode)
}

fn hit_test_resize_zone_xy(
    rect: ResizeRect,
    cursor: ResizePoint,
    percent_x: u8,
    percent_y: u8,
    center_mode: u8,
) -> Option<ResizeZone> {
    let width = (rect.right as f64) - (rect.left as f64);
    let height = (rect.bottom as f64) - (rect.top as f64);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let cx = (cursor.x as f64).clamp(rect.left as f64, rect.right as f64);
    let cy = (cursor.y as f64).clamp(rect.top as f64, rect.bottom as f64);
    let classify = |position: f64, low: f64, high: f64, percent: u8| {
        let fraction = percent.min(100) as f64 / 100.0;
        if fraction == 0.0 {
            return if position < (low + high) / 2.0 { -1 } else { 1 };
        }
        let margin = (high - low) * (1.0 - fraction) / 2.0;
        if position < low + margin {
            -1
        } else if position > high - margin {
            1
        } else {
            0
        }
    };
    let column = classify(cx, rect.left as f64, rect.right as f64, percent_x);
    let row = classify(cy, rect.top as f64, rect.bottom as f64, percent_y);

    let edges = match (column, row) {
        (0, 0) => {
            return Some(match center_mode {
                1 => ResizeZone::Edges(RESIZE_RIGHT | RESIZE_BOTTOM),
                2 => ResizeZone::Move,
                3 => {
                    // This is a diagonal-sector mode, not a pixel-distance test.
                    // Equal-distance ties prioritize TOP, BOTTOM, LEFT, RIGHT.
                    let u = ((cx - rect.left as f64) / width).clamp(0.0, 1.0);
                    let v = ((cy - rect.top as f64) / height).clamp(0.0, 1.0);
                    let distances = [
                        (v, RESIZE_TOP),
                        (1.0 - v, RESIZE_BOTTOM),
                        (u, RESIZE_LEFT),
                        (1.0 - u, RESIZE_RIGHT),
                    ];
                    ResizeZone::Edges(
                        distances
                            .into_iter()
                            .min_by(|a, b| a.0.total_cmp(&b.0))
                            .map(|(_, edge)| edge)
                            .unwrap_or(RESIZE_TOP),
                    )
                }
                _ => {
                    let center_x = rect.left as f64 + width / 2.0;
                    let center_y = rect.top as f64 + height / 2.0;
                    ResizeZone::CenterAll {
                        sign_x: if cx < center_x { -1 } else { 1 },
                        sign_y: if cy < center_y { -1 } else { 1 },
                    }
                }
            });
        }
        (-1, 0) => RESIZE_LEFT,
        (1, 0) => RESIZE_RIGHT,
        (0, -1) => RESIZE_TOP,
        (0, 1) => RESIZE_BOTTOM,
        (-1, -1) => RESIZE_LEFT | RESIZE_TOP,
        (1, -1) => RESIZE_RIGHT | RESIZE_TOP,
        (-1, 1) => RESIZE_LEFT | RESIZE_BOTTOM,
        (1, 1) => RESIZE_RIGHT | RESIZE_BOTTOM,
        _ => return None,
    };
    Some(ResizeZone::Edges(edges))
}

fn calculate_resize(
    start_rect: ResizeRect,
    start_cursor: ResizePoint,
    current_cursor: ResizePoint,
    zone: ResizeZone,
) -> Option<ResizeRect> {
    let dx = current_cursor.x.saturating_sub(start_cursor.x) as i64;
    let dy = current_cursor.y.saturating_sub(start_cursor.y) as i64;
    let mut result = start_rect;
    match zone {
        ResizeZone::Move => return None,
        ResizeZone::Edges(edges) => {
            if edges & RESIZE_LEFT != 0 {
                result.left =
                    (start_rect.left as i64 + dx).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            }
            if edges & RESIZE_RIGHT != 0 {
                result.right =
                    (start_rect.right as i64 + dx).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            }
            if edges & RESIZE_TOP != 0 {
                result.top =
                    (start_rect.top as i64 + dy).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            }
            if edges & RESIZE_BOTTOM != 0 {
                result.bottom =
                    (start_rect.bottom as i64 + dy).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            }
        }
        ResizeZone::CenterAll { sign_x, sign_y } => {
            let sx = dx * sign_x as i64;
            let sy = dy * sign_y as i64;
            result.left =
                (start_rect.left as i64 - sx).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            result.right =
                (start_rect.right as i64 + sx).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            result.top =
                (start_rect.top as i64 - sy).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            result.bottom =
                (start_rect.bottom as i64 + sy).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
    }
    Some(result)
}

fn clamp_resize(
    start_rect: ResizeRect,
    mut candidate: ResizeRect,
    zone: ResizeZone,
) -> Option<ResizeRect> {
    let start_width = start_rect.right as i64 - start_rect.left as i64;
    let start_height = start_rect.bottom as i64 - start_rect.top as i64;
    if start_width <= 0 || start_height <= 0 {
        return None;
    }
    let min_width = start_width.min(80);
    let min_height = start_height.min(60);
    match zone {
        ResizeZone::Move => None,
        ResizeZone::Edges(edges) => {
            if edges & RESIZE_LEFT != 0 {
                candidate.right = start_rect.right;
                candidate.left =
                    (candidate.left as i64).min(start_rect.right as i64 - min_width) as i32;
            } else if edges & RESIZE_RIGHT != 0 {
                candidate.left = start_rect.left;
                candidate.right =
                    (candidate.right as i64).max(start_rect.left as i64 + min_width) as i32;
            } else {
                candidate.left = start_rect.left;
                candidate.right = start_rect.right;
            }
            if edges & RESIZE_TOP != 0 {
                candidate.bottom = start_rect.bottom;
                candidate.top =
                    (candidate.top as i64).min(start_rect.bottom as i64 - min_height) as i32;
            } else if edges & RESIZE_BOTTOM != 0 {
                candidate.top = start_rect.top;
                candidate.bottom =
                    (candidate.bottom as i64).max(start_rect.top as i64 + min_height) as i32;
            } else {
                candidate.top = start_rect.top;
                candidate.bottom = start_rect.bottom;
            }
            Some(candidate)
        }
        ResizeZone::CenterAll { .. } => {
            let sx = start_rect.left as i64 - candidate.left as i64;
            let sy = start_rect.top as i64 - candidate.top as i64;
            let min_sx = (min_width - start_width + 1).div_euclid(2);
            let min_sy = (min_height - start_height + 1).div_euclid(2);
            let sx = sx.max(min_sx);
            let sy = sy.max(min_sy);
            candidate.left = (start_rect.left as i64 - sx) as i32;
            candidate.right = (start_rect.right as i64 + sx) as i32;
            candidate.top = (start_rect.top as i64 - sy) as i32;
            candidate.bottom = (start_rect.bottom as i64 + sy) as i32;
            Some(candidate)
        }
    }
}

fn correct_actual_resize_rect(
    start_rect: ResizeRect,
    requested_rect: ResizeRect,
    zone: ResizeZone,
    actual_rect: Option<ResizeRect>,
) -> Option<ResizeRect> {
    let actual = actual_rect?;
    let requested_width = requested_rect.right as i64 - requested_rect.left as i64;
    let requested_height = requested_rect.bottom as i64 - requested_rect.top as i64;
    let actual_width = actual.right as i64 - actual.left as i64;
    let actual_height = actual.bottom as i64 - actual.top as i64;
    let mut corrected = requested_rect;
    let edges = match zone {
        ResizeZone::Edges(edges) => edges,
        ResizeZone::CenterAll { .. } => RESIZE_LEFT | RESIZE_RIGHT | RESIZE_TOP | RESIZE_BOTTOM,
        ResizeZone::Move => return None,
    };

    if actual_width > requested_width {
        if edges & (RESIZE_LEFT | RESIZE_RIGHT) == (RESIZE_LEFT | RESIZE_RIGHT) {
            let center_twice = start_rect.left as i64 + start_rect.right as i64;
            corrected.left = ((center_twice - actual_width).div_euclid(2)) as i32;
            corrected.right = (corrected.left as i64 + actual_width) as i32;
        } else if edges & RESIZE_LEFT != 0 {
            corrected.right = start_rect.right;
            corrected.left = (start_rect.right as i64 - actual_width) as i32;
        } else if edges & RESIZE_RIGHT != 0 {
            corrected.left = start_rect.left;
            corrected.right = (start_rect.left as i64 + actual_width) as i32;
        }
    }
    if actual_height > requested_height {
        if edges & (RESIZE_TOP | RESIZE_BOTTOM) == (RESIZE_TOP | RESIZE_BOTTOM) {
            let center_twice = start_rect.top as i64 + start_rect.bottom as i64;
            corrected.top = ((center_twice - actual_height).div_euclid(2)) as i32;
            corrected.bottom = (corrected.top as i64 + actual_height) as i32;
        } else if edges & RESIZE_TOP != 0 {
            corrected.bottom = start_rect.bottom;
            corrected.top = (start_rect.bottom as i64 - actual_height) as i32;
        } else if edges & RESIZE_BOTTOM != 0 {
            corrected.top = start_rect.top;
            corrected.bottom = (start_rect.top as i64 + actual_height) as i32;
        }
    }
    (corrected != requested_rect).then_some(corrected)
}

fn snap_resize(
    mut candidate: ResizeRect,
    start_rect: ResizeRect,
    zone: ResizeZone,
    visible_offset: ResizeRect,
    screen: Option<ResizeRect>,
    windows: &[ResizeRect],
    settings: ResizeSnapSettings,
) -> ResizeRect {
    let ResizeZone::Edges(edges) = zone else {
        // Per-edge snapping would break the centered symmetry of AllDirections.
        return candidate;
    };
    if !settings.screen_enabled && !settings.windows_enabled {
        return candidate;
    }
    let before = candidate;
    let min_width = (start_rect.right as i64 - start_rect.left as i64).min(80);
    let min_height = (start_rect.bottom as i64 - start_rect.top as i64).min(60);
    let mut visible = visible_bounds(candidate, visible_offset);

    for edge in [RESIZE_LEFT, RESIZE_RIGHT, RESIZE_TOP, RESIZE_BOTTOM] {
        if edges & edge == 0 {
            continue;
        }
        let current = match edge {
            RESIZE_LEFT => visible.left,
            RESIZE_RIGHT => visible.right,
            RESIZE_TOP => visible.top,
            _ => visible.bottom,
        };
        let mut best: Option<(i32, i32)> = None;
        if settings.screen_enabled {
            let screen_target = screen.map(|rect| match edge {
                RESIZE_LEFT => rect.left + settings.screen_gap,
                RESIZE_RIGHT => rect.right - settings.screen_gap,
                RESIZE_TOP => rect.top + settings.screen_gap,
                _ => rect.bottom - settings.screen_gap,
            });
            if let Some(target) = screen_target {
                choose_snap_delta(current, target, settings.screen_threshold, &mut best);
            }
        }
        if settings.windows_enabled {
            for target in windows {
                let perpendicular_overlap = if edge & (RESIZE_LEFT | RESIZE_RIGHT) != 0 {
                    visible.bottom >= target.top && visible.top <= target.bottom
                } else {
                    visible.right >= target.left && visible.left <= target.right
                };
                if perpendicular_overlap {
                    let window_target = if settings.windows_inside {
                        match edge {
                            RESIZE_LEFT => target.left + settings.window_gap,
                            RESIZE_RIGHT => target.right - settings.window_gap,
                            RESIZE_TOP => target.top + settings.window_gap,
                            _ => target.bottom - settings.window_gap,
                        }
                    } else {
                        match edge {
                            RESIZE_LEFT => target.right + settings.window_gap,
                            RESIZE_RIGHT => target.left - settings.window_gap,
                            RESIZE_TOP => target.bottom + settings.window_gap,
                            _ => target.top - settings.window_gap,
                        }
                    };
                    choose_snap_delta(current, window_target, settings.window_threshold, &mut best);
                }
            }
        }
        if let Some((_, delta)) = best {
            match edge {
                RESIZE_LEFT => candidate.left = candidate.left.saturating_add(delta),
                RESIZE_RIGHT => candidate.right = candidate.right.saturating_add(delta),
                RESIZE_TOP => candidate.top = candidate.top.saturating_add(delta),
                RESIZE_BOTTOM => candidate.bottom = candidate.bottom.saturating_add(delta),
                _ => {}
            }
            let width = candidate.right as i64 - candidate.left as i64;
            let height = candidate.bottom as i64 - candidate.top as i64;
            if (edge & (RESIZE_LEFT | RESIZE_RIGHT) != 0 && width < min_width)
                || (edge & (RESIZE_TOP | RESIZE_BOTTOM) != 0 && height < min_height)
            {
                if edge & (RESIZE_LEFT | RESIZE_RIGHT) != 0 {
                    candidate.left = before.left;
                    candidate.right = before.right;
                }
                if edge & (RESIZE_TOP | RESIZE_BOTTOM) != 0 {
                    candidate.top = before.top;
                    candidate.bottom = before.bottom;
                }
            }
            visible = visible_bounds(candidate, visible_offset);
        }
    }
    candidate
}

fn visible_bounds(rect: ResizeRect, offset: ResizeRect) -> ResizeRect {
    ResizeRect {
        left: rect.left.saturating_add(offset.left),
        top: rect.top.saturating_add(offset.top),
        right: rect.right.saturating_add(offset.right),
        bottom: rect.bottom.saturating_add(offset.bottom),
    }
}

fn choose_snap_delta(current: i32, target: i32, threshold: i32, best: &mut Option<(i32, i32)>) {
    let delta = target.saturating_sub(current);
    let distance = delta.saturating_abs();
    if distance <= threshold && best.is_none_or(|(best_distance, _)| distance < best_distance) {
        *best = Some((distance, delta));
    }
}

#[cfg(test)]
mod resize_geometry_tests {
    use super::*;

    fn rect(width: i32, height: i32) -> ResizeRect {
        ResizeRect {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    fn hit(x: i32, y: i32, width: i32, height: i32, percent: u8, mode: u8) -> ResizeZone {
        hit_test_resize_zone(rect(width, height), ResizePoint { x, y }, percent, mode)
            .expect("valid dimensions must hit a zone")
    }

    #[test]
    fn hit_test_uses_whole_window_three_by_three_grid() {
        assert_eq!(
            hit(400, 100, 1000, 600, 33, 0),
            ResizeZone::Edges(RESIZE_TOP)
        );
        assert_eq!(
            hit(50, 30, 1000, 600, 80, 0),
            ResizeZone::Edges(RESIZE_LEFT | RESIZE_TOP)
        );
        assert_eq!(
            hit(150, 30, 1000, 600, 80, 0),
            ResizeZone::Edges(RESIZE_TOP)
        );
        assert_eq!(
            hit(150, 100, 1000, 600, 80, 0),
            ResizeZone::CenterAll {
                sign_x: -1,
                sign_y: -1
            }
        );
        assert_eq!(
            hit(950, 300, 1000, 600, 80, 0),
            ResizeZone::Edges(RESIZE_RIGHT)
        );
        assert_eq!(
            hit(0, 0, 1000, 600, 100, 0),
            ResizeZone::CenterAll {
                sign_x: -1,
                sign_y: -1
            }
        );
    }

    #[test]
    fn zero_percent_has_four_corner_halves_and_no_center() {
        assert_eq!(
            hit(499, 299, 1000, 600, 0, 0),
            ResizeZone::Edges(RESIZE_LEFT | RESIZE_TOP)
        );
        assert_eq!(
            hit(500, 300, 1000, 600, 0, 0),
            ResizeZone::Edges(RESIZE_RIGHT | RESIZE_BOTTOM)
        );
    }

    #[test]
    fn center_boundary_pixels_belong_to_center_cell() {
        assert_eq!(hit(100, 60, 1000, 600, 80, 2), ResizeZone::Move);
        assert_eq!(hit(900, 540, 1000, 600, 80, 2), ResizeZone::Move);
        assert_eq!(
            hit(99, 60, 1000, 600, 80, 0),
            ResizeZone::Edges(RESIZE_LEFT)
        );
        assert_eq!(
            hit(901, 540, 1000, 600, 80, 0),
            ResizeZone::Edges(RESIZE_RIGHT)
        );
    }

    #[test]
    fn closest_side_uses_diagonal_sectors_and_top_tie_priority() {
        assert_eq!(
            hit(250, 100, 1000, 200, 100, 3),
            ResizeZone::Edges(RESIZE_LEFT)
        );
        assert_eq!(
            hit(500, 100, 1000, 200, 100, 3),
            ResizeZone::Edges(RESIZE_TOP)
        );
        assert_eq!(
            hit(150, 300, 1000, 600, 80, 3),
            ResizeZone::Edges(RESIZE_LEFT)
        );
        assert_eq!(
            hit(500, 100, 1000, 600, 80, 3),
            ResizeZone::Edges(RESIZE_TOP)
        );
        assert_eq!(
            hit(850, 300, 1000, 600, 80, 3),
            ResizeZone::Edges(RESIZE_RIGHT)
        );
        assert_eq!(
            hit(500, 500, 1000, 600, 80, 3),
            ResizeZone::Edges(RESIZE_BOTTOM)
        );
    }

    #[test]
    fn invalid_or_degenerate_window_does_not_start_resize() {
        assert_eq!(
            hit_test_resize_zone(
                ResizeRect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 60
                },
                ResizePoint { x: 0, y: 0 },
                33,
                0,
            ),
            None
        );
        assert_eq!(
            hit_test_resize_zone(
                ResizeRect {
                    left: 0,
                    top: 0,
                    right: 100,
                    bottom: -1
                },
                ResizePoint { x: 0, y: 0 },
                33,
                0,
            ),
            None
        );
    }

    #[test]
    fn all_directions_expands_outward_from_every_start_quadrant() {
        let start = ResizeRect {
            left: 100,
            top: 100,
            right: 201,
            bottom: 200,
        };
        let start_cursor = ResizePoint { x: 120, y: 120 };
        let zone = hit_test_resize_zone(start, start_cursor, 100, 0).unwrap();
        let candidate =
            calculate_resize(start, start_cursor, ResizePoint { x: 110, y: 110 }, zone).unwrap();
        assert_eq!(
            (
                candidate.left,
                candidate.top,
                candidate.right,
                candidate.bottom
            ),
            (90, 90, 211, 210)
        );

        let start_cursor = ResizePoint { x: 120, y: 180 };
        let zone = hit_test_resize_zone(start, start_cursor, 100, 0).unwrap();
        let candidate =
            calculate_resize(start, start_cursor, ResizePoint { x: 110, y: 190 }, zone).unwrap();
        assert_eq!(
            (
                candidate.left,
                candidate.top,
                candidate.right,
                candidate.bottom
            ),
            (90, 90, 211, 210)
        );

        let start_cursor = ResizePoint { x: 180, y: 180 };
        let zone = hit_test_resize_zone(start, start_cursor, 100, 0).unwrap();
        let candidate =
            calculate_resize(start, start_cursor, ResizePoint { x: 190, y: 190 }, zone).unwrap();
        assert_eq!(
            (
                candidate.left,
                candidate.top,
                candidate.right,
                candidate.bottom
            ),
            (90, 90, 211, 210)
        );

        let start_cursor = ResizePoint { x: 180, y: 120 };
        let zone = hit_test_resize_zone(start, start_cursor, 100, 0).unwrap();
        let candidate =
            calculate_resize(start, start_cursor, ResizePoint { x: 190, y: 110 }, zone).unwrap();
        assert_eq!(
            (
                candidate.left,
                candidate.top,
                candidate.right,
                candidate.bottom
            ),
            (90, 90, 211, 210)
        );
    }

    #[test]
    fn all_directions_clamp_odd_size_without_moving_center() {
        let start = ResizeRect {
            left: 100,
            top: 100,
            right: 201,
            bottom: 200,
        };
        let start_cursor = ResizePoint { x: 120, y: 120 };
        let zone = ResizeZone::CenterAll {
            sign_x: -1,
            sign_y: -1,
        };
        let candidate =
            calculate_resize(start, start_cursor, ResizePoint { x: 170, y: 120 }, zone).unwrap();
        let clamped = clamp_resize(start, candidate, zone).unwrap();
        assert_eq!((clamped.left, clamped.right), (110, 191));
        assert_eq!(clamped.left + clamped.right, start.left + start.right);
        assert_eq!(clamped.right - clamped.left, 81);
    }

    #[test]
    fn smaller_than_default_minimum_does_not_jump_on_first_drag() {
        let start = ResizeRect {
            left: 0,
            top: 0,
            right: 50,
            bottom: 40,
        };
        let zone = ResizeZone::Edges(RESIZE_RIGHT);
        let candidate = calculate_resize(
            start,
            ResizePoint { x: 45, y: 20 },
            ResizePoint { x: 40, y: 20 },
            zone,
        )
        .unwrap();
        let clamped = clamp_resize(start, candidate, zone).unwrap();
        assert_eq!((clamped.left, clamped.right, clamped.bottom), (0, 50, 40));
    }

    #[test]
    fn snap_uses_only_active_edge_and_rejects_minimum_violation() {
        let start = ResizeRect {
            left: 100,
            top: 100,
            right: 300,
            bottom: 220,
        };
        let candidate = ResizeRect {
            left: 220,
            top: 100,
            right: 300,
            bottom: 220,
        };
        let settings = ResizeSnapSettings {
            screen_enabled: true,
            windows_enabled: false,
            windows_inside: false,
            screen_threshold: 40,
            window_threshold: 20,
            screen_gap: 0,
            window_gap: 0,
        };
        let snapped = snap_resize(
            candidate,
            start,
            ResizeZone::Edges(RESIZE_LEFT),
            ResizeRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            Some(ResizeRect {
                left: 250,
                top: 0,
                right: 400,
                bottom: 300,
            }),
            &[],
            settings,
        );
        // Snap would shrink below the effective minimum, so it is discarded
        // and the pinned right edge remains unchanged.
        assert_eq!((snapped.left, snapped.right), (220, 300));

        let center = ResizeZone::CenterAll {
            sign_x: 1,
            sign_y: 1,
        };
        let candidate = ResizeRect {
            left: 110,
            top: 110,
            right: 290,
            bottom: 210,
        };
        let unsnapped_center = snap_resize(
            candidate,
            start,
            center,
            ResizeRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            Some(ResizeRect {
                left: 110,
                top: 110,
                right: 400,
                bottom: 300,
            }),
            &[],
            settings,
        );
        assert_eq!(unsnapped_center, candidate);
    }

    #[test]
    fn actual_windows_minimum_keeps_pinned_opposite_edge() {
        let start = ResizeRect {
            left: 100,
            top: 100,
            right: 300,
            bottom: 220,
        };
        let requested = ResizeRect {
            left: 250,
            top: 100,
            right: 300,
            bottom: 220,
        };
        let actual = ResizeRect {
            left: 250,
            top: 100,
            right: 650,
            bottom: 220,
        };
        let corrected = correct_actual_resize_rect(
            start,
            requested,
            ResizeZone::Edges(RESIZE_LEFT),
            Some(actual),
        )
        .unwrap();
        assert_eq!((corrected.left, corrected.right), (-100, 300));
    }
}

#[cfg(test)]
mod modifier_state_tests {
    use super::modifier_mask;

    #[test]
    fn modifier_mask_clears_released_alt_and_tracks_sides_separately() {
        assert_eq!(modifier_mask([false; 8]), 0);
        assert_eq!(
            modifier_mask([true, false, false, false, false, false, false, false]),
            1
        );
        assert_eq!(
            modifier_mask([false, true, false, false, false, false, false, false]),
            2
        );
        assert_eq!(
            modifier_mask([false, false, false, false, true, false, true, false]),
            0b0101_0000
        );
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{
        AeroMonitorLayout, ResizePoint, ResizeRect, ResizeSnapSettings, ResizeZone,
        calculate_resize, clamp_resize, correct_actual_resize_rect, hit_test_resize_zone_xy,
        snap_resize,
    };
    use crate::aero::{self, Preview as AeroPreview, StepKey as AeroStepKey};
    use crate::config::{ListMode, WindowRule, ZoneMonitorLayout};
    use crate::matcher::{EffectivePolicy, RuleMatcher};
    use crate::window_probe;
    use std::ptr::null;
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
    use std::sync::mpsc::{SyncSender, sync_channel};
    use std::sync::{Mutex, OnceLock, RwLock};

    const WH_KEYBOARD_LL: i32 = 13;
    const WH_MOUSE_LL: i32 = 14;
    const HC_ACTION: i32 = 0;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_KEYUP: usize = 0x0101;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const WM_SYSKEYUP: usize = 0x0105;
    const WM_MOUSEMOVE: usize = 0x0200;
    const WM_LBUTTONDOWN: usize = 0x0201;
    const WM_LBUTTONUP: usize = 0x0202;
    const WM_RBUTTONDOWN: usize = 0x0204;
    const WM_RBUTTONUP: usize = 0x0205;
    const WM_MBUTTONDOWN: usize = 0x0207;
    const WM_MBUTTONUP: usize = 0x0208;
    const WM_MOUSEWHEEL: usize = 0x020A;
    const WM_XBUTTONDOWN: usize = 0x020B;
    const WM_XBUTTONUP: usize = 0x020C;
    const WM_MOUSEHWHEEL: usize = 0x020E;
    const VK_MENU: u32 = 0x12;
    const VK_LMENU: u32 = 0xA4;
    const VK_RMENU: u32 = 0xA5;
    const VK_LWIN: u32 = 0x5B;
    const VK_RWIN: u32 = 0x5C;
    const VK_LCONTROL: u32 = 0xA2;
    const VK_RCONTROL: u32 = 0xA3;
    const VK_SHIFT: u32 = 0x10;
    const VK_LSHIFT: u32 = 0xA0;
    const VK_RSHIFT: u32 = 0xA1;
    const VK_S: u32 = 0x53;
    const VK_PRINT: u32 = 0x2A;
    const VK_SNAPSHOT: u32 = 0x2C;
    const VK_ESCAPE: u32 = 0x1B;
    const LLKHF_EXTENDED: u32 = 0x01;
    const LLKHF_INJECTED: u32 = 0x10;
    const GA_ROOT: u32 = 2;
    const WM_MDIACTIVATE: u32 = 0x0222;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOSIZE: u32 = 0x0001;
    const LEFT: u8 = 1;
    const RIGHT: u8 = 2;
    const TOP: u8 = 4;
    const BOTTOM: u8 = 8;
    const HORIZONTAL: u8 = LEFT | RIGHT;
    const VERTICAL: u8 = TOP | BOTTOM;
    const IDC_CROSS: usize = 32515;
    const IDC_SIZEALL: usize = 32646;
    const IDC_SIZENS: usize = 32645;
    const IDC_SIZEWE: usize = 32644;
    const IDC_SIZENWSE: usize = 32642;
    const IDC_SIZENESW: usize = 32643;
    const IDC_ARROW: usize = 32512;
    const DRAG_OP_LONG_MOVE: u8 = 250;
    const WM_CANCELMODE: u32 = 0x001F;
    const WM_NULL: u32 = 0x0000;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    const GWL_STYLE: i32 = -16;
    const GWL_EXSTYLE: i32 = -20;
    const WS_THICKFRAME: isize = 0x0004_0000;
    const WS_CAPTION: isize = 0x00C0_0000;
    const WS_MAXIMIZE: isize = 0x0100_0000;
    const WS_EX_TOPMOST: isize = 0x0000_0008;
    const WS_EX_LAYERED: isize = 0x0008_0000;
    const LWA_ALPHA: u32 = 0x0000_0002;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const HWND_TOPMOST: isize = -1;
    const HWND_NOTOPMOST: isize = -2;
    const HWND_BOTTOM: isize = 1;
    const SC_MINIMIZE: usize = 0xF020;
    const SC_MAXIMIZE: usize = 0xF030;
    const SC_RESTORE: usize = 0xF120;
    const VK_VOLUME_MUTE: u8 = 0xAD;
    const VK_VOLUME_DOWN: u8 = 0xAE;
    const VK_VOLUME_UP: u8 = 0xAF;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const SNAP_SCREEN: u8 = 1;
    const SNAP_WINDOWS: u8 = 2;
    const SNAP_WINDOWS_INSIDE: u8 = 4;
    const OPT_AUTOFOCUS: u32 = 1 << 0;
    const OPT_AERO: u32 = 1 << 1;
    const OPT_MDI: u32 = 1 << 3;
    const OPT_RESIZE_ALL: u32 = 1 << 4;
    const OPT_SMART_AERO: u32 = 1 << 5;
    const OPT_SMARTER_AERO: u32 = 1 << 6;
    const OPT_ZONES: u32 = 1 << 8;
    const OPT_AVOID_ALT_CLICK: u32 = 1 << 9;

    static ENABLED: AtomicBool = AtomicBool::new(true);
    static READY: AtomicBool = AtomicBool::new(false);
    static STARTED: AtomicBool = AtomicBool::new(false);
    static AUTOFOCUS: AtomicBool = AtomicBool::new(false);
    static AVOID_ALT_CLICK: AtomicBool = AtomicBool::new(false);
    static ACTIVATION_MASK: std::sync::atomic::AtomicU8 =
        std::sync::atomic::AtomicU8::new(0b000011);
    static REQUIRE_ALL_ACTIVATION_KEYS: AtomicBool = AtomicBool::new(false);
    static HELD_MODIFIERS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    static MOUSE_OPTIONS: OnceLock<RwLock<super::MouseRuntimeOptions>> = OnceLock::new();
    static KEYBOARD_OPTIONS: OnceLock<RwLock<super::KeyboardRuntimeOptions>> = OnceLock::new();
    static WINDOW_RULE_MATCHER: OnceLock<RwLock<RuleMatcher>> = OnceLock::new();
    static WINDOW_POLICY_CACHE: OnceLock<
        Mutex<std::collections::HashMap<(isize, u32), (u64, EffectivePolicy)>>,
    > = OnceLock::new();
    static WINDOW_PICK_ACTIVE: AtomicBool = AtomicBool::new(false);
    static PICK_STARTED_WITH_BUTTON: AtomicBool = AtomicBool::new(false);
    static PICKED_WINDOW: OnceLock<Mutex<Option<isize>>> = OnceLock::new();
    static SWALLOW_KEY_UP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static ALT_TAB_SWITCH_ACTIVE: AtomicBool = AtomicBool::new(false);
    static KILL_CONFIRM_OPEN: AtomicBool = AtomicBool::new(false);
    static SCROLL_LOCK_TOGGLED: AtomicBool = AtomicBool::new(false);
    static SCROLL_LOCK_KEY_DOWN: AtomicBool = AtomicBool::new(false);
    static ALT_TAP_PENDING: AtomicBool = AtomicBool::new(false);
    static ACTIVATION_TAP_PENDING: AtomicBool = AtomicBool::new(false);
    static KEYBOARD_KEYS_DOWN: OnceLock<Mutex<std::collections::HashSet<u16>>> = OnceLock::new();
    static HOTKEY_CAPTURE_ACTIVE: AtomicBool = AtomicBool::new(false);
    static CAPTURED_HOTKEY: OnceLock<Mutex<Option<(u16, u8)>>> = OnceLock::new();
    static WINDOW_ALPHA: OnceLock<Mutex<std::collections::HashMap<isize, WindowAlphaState>>> =
        OnceLock::new();
    static DRAG_OPACITY: OnceLock<Mutex<std::collections::HashMap<isize, WindowAlphaState>>> =
        OnceLock::new();
    static ROLLED_WINDOWS: OnceLock<Mutex<std::collections::HashMap<isize, Rect>>> =
        OnceLock::new();
    static LAST_ALT_CLICK: OnceLock<Mutex<Option<(u64, isize, usize)>>> = OnceLock::new();
    static LAST_KILL_REQUEST: OnceLock<Mutex<Option<(u64, isize)>>> = OnceLock::new();
    static GENERAL_FLAGS: AtomicU32 =
        AtomicU32::new(OPT_AUTOFOCUS | OPT_AERO | OPT_RESIZE_ALL | OPT_SMART_AERO);
    static SNAP_MODE: AtomicU8 = AtomicU8::new(3);
    static SNAP_ENABLED: AtomicBool = AtomicBool::new(true);
    static CENTER_MODE: AtomicU8 = AtomicU8::new(0);
    static CENTER_ZONE_PERCENT: AtomicU8 = AtomicU8::new(33);
    static CENTER_ZONE_PERCENT_Y: AtomicU8 = AtomicU8::new(33);
    static SCREEN_SNAP_THRESHOLD: AtomicU8 = AtomicU8::new(20);
    static WINDOW_SNAP_THRESHOLD: AtomicU8 = AtomicU8::new(20);
    static SCREEN_SNAP_GAP: AtomicU8 = AtomicU8::new(0);
    static WINDOW_SNAP_GAP: AtomicU8 = AtomicU8::new(0);
    static SNAP_WITH_SHIFT: AtomicBool = AtomicBool::new(false);
    static SCREENSHOT_CAPTURE: AtomicBool = AtomicBool::new(false);
    static SCREENSHOT_CAPTURE_UNTIL: AtomicU64 = AtomicU64::new(0);
    static AERO_THRESHOLD: AtomicU8 = AtomicU8::new(5);
    static AERO_GAP: AtomicI32 = AtomicI32::new(0);
    static AERO_KEYS: AtomicU64 = AtomicU64::new(0x0053_0057_0044_0041);
    static AERO_HORIZONTAL: AtomicU8 = AtomicU8::new(50);
    static AERO_VERTICAL: AtomicU8 = AtomicU8::new(50);
    static MOVE_RATE: AtomicU8 = AtomicU8::new(60);
    static ALLOW_FULLSCREEN: AtomicBool = AtomicBool::new(false);
    static DISABLE_MAXIMIZED: AtomicBool = AtomicBool::new(false);
    static AERO_TOP_MAXIMIZE: AtomicBool = AtomicBool::new(false);
    static AERO_SHIFT_DOUBLE: AtomicBool = AtomicBool::new(false);
    static MAXIMIZE_WHEN_FITTING: AtomicBool = AtomicBool::new(false);
    static RESTORE_TITLE_CLICK: AtomicBool = AtomicBool::new(false);
    static WATCHDOG_HOOKS: AtomicBool = AtomicBool::new(true);
    static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
    static NOTIFY_MOVE_EVENTS: AtomicBool = AtomicBool::new(true);
    static ZONE_GAP: AtomicU8 = AtomicU8::new(6);
    static ZONE_ACTIVATION_KEY: AtomicU32 = AtomicU32::new(0x10);
    static ZONE_LAYOUTS: OnceLock<RwLock<Vec<ZoneMonitorLayout>>> = OnceLock::new();
    static ZONE_LAYOUT_OVERRIDES: OnceLock<RwLock<Vec<ZoneMonitorLayout>>> = OnceLock::new();
    static AERO_LAYOUTS: OnceLock<RwLock<Vec<AeroMonitorLayout>>> = OnceLock::new();
    static AERO_EMPTY_BEHAVIOR: AtomicU8 = AtomicU8::new(0);
    static AERO_DRAG: OnceLock<Mutex<Option<AeroDragState>>> = OnceLock::new();
    static SMART_RESTORE: OnceLock<Mutex<std::collections::HashMap<isize, (Rect, Rect)>>> =
        OnceLock::new();
    static MOVE_WORKER: OnceLock<SyncSender<()>> = OnceLock::new();
    static MOVE_X: AtomicI32 = AtomicI32::new(0);
    static MOVE_Y: AtomicI32 = AtomicI32::new(0);
    static ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    static DRAG: OnceLock<Mutex<Option<Drag>>> = OnceLock::new();
    static FINAL_DRAG: OnceLock<Mutex<Option<(Drag, Point)>>> = OnceLock::new();

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct MonitorInfo {
        cb_size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
        device: [u16; 32],
    }

    #[repr(C)]
    struct EnumContext {
        windows: *mut Vec<(isize, Rect)>,
        exclude: isize,
    }

    #[repr(C)]
    struct MouseData {
        point: Point,
        mouse_data: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    struct KeyboardData {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        point: Point,
        private: u32,
    }

    #[derive(Clone)]
    struct Drag {
        hwnd: isize,
        button: usize,
        operation: u8,
        start: Point,
        started_at: u64,
        long_drag_moved: bool,
        long_action_fired: bool,
        rect: Rect,
        visible_offset: Rect,
        edges: u8,
        resize_zone: ResizeZone,
        windows: Vec<(isize, Rect)>,
        allow_snap: bool,
        notify_events: bool,
    }

    #[derive(Clone, Copy)]
    struct WindowAlphaState {
        original_style: i32,
        alpha: u8,
        color_key: u32,
        flags: u32,
        had_attributes: bool,
    }

    #[derive(Clone)]
    struct AeroDragState {
        hwnd: isize,
        edge: u8,
        segment: usize,
        rect: Rect,
        monitor: Rect,
        preview: AeroPreview,
    }

    #[derive(Clone)]
    struct AeroCandidate {
        edge: u8,
        segment: usize,
        rect: Rect,
        monitor: Rect,
        preview: AeroPreview,
    }

    type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowsHookExW(
            id: i32,
            proc: Option<HookProc>,
            module: isize,
            thread_id: u32,
        ) -> isize;
        fn UnhookWindowsHookEx(hook: isize) -> i32;
        fn CallNextHookEx(hook: isize, code: i32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PostThreadMessageW(thread_id: u32, message: u32, wparam: usize, lparam: isize) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn WindowFromPoint(point: Point) -> isize;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn GetAncestor(hwnd: isize, flags: u32) -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn MapWindowPoints(hwnd_from: isize, hwnd_to: isize, points: *mut Point, count: u32)
        -> i32;
        fn GetWindowTextLengthW(hwnd: isize) -> i32;
        fn GetWindowTextW(hwnd: isize, text: *mut u16, max_count: i32) -> i32;
        fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn SetActiveWindow(hwnd: isize) -> isize;
        fn GetForegroundWindow() -> isize;
        fn BringWindowToTop(hwnd: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, process_id: *mut u32) -> u32;
        fn AttachThreadInput(attach_thread_id: u32, attach_to_thread_id: u32, attach: i32) -> i32;
        fn GetParent(hwnd: isize) -> isize;
        fn GetClassNameW(hwnd: isize, class_name: *mut u16, max_count: i32) -> i32;
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
        fn PostMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> i32;
        fn IsZoomed(hwnd: isize) -> i32;
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        fn SetLayeredWindowAttributes(hwnd: isize, color_key: u32, alpha: u8, flags: u32) -> i32;
        fn GetLayeredWindowAttributes(
            hwnd: isize,
            color_key: *mut u32,
            alpha: *mut u8,
            flags: *mut u32,
        ) -> i32;
        fn IsWindow(hwnd: isize) -> i32;
        fn GetDpiForWindow(hwnd: isize) -> u32;
        fn LoadCursorW(instance: isize, name: *const u16) -> isize;
        fn SetCursor(cursor: isize) -> isize;
        fn NotifyWinEvent(event: u32, hwnd: isize, object: i32, child: i32);
        fn EnumWindows(
            callback: Option<unsafe extern "system" fn(isize, isize) -> i32>,
            data: isize,
        ) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn ShowWindow(hwnd: isize, command: i32) -> i32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetKeyState(key: i32) -> i16;
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
        fn GetSystemMenu(hwnd: isize, revert: i32) -> isize;
        fn CreatePopupMenu() -> isize;
        fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
        fn DestroyMenu(menu: isize) -> i32;
        fn TrackPopupMenu(
            menu: isize,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: isize,
            rect: *const Rect,
        ) -> u32;
        fn MonitorFromPoint(point: Point, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
        fn EnumDisplayMonitors(
            hdc: isize,
            clip: *const Rect,
            callback: Option<unsafe extern "system" fn(isize, isize, *mut Rect, isize) -> i32>,
            data: isize,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcessId() -> u32;
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> isize;
        fn TerminateProcess(process: isize, exit_code: u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn GetTickCount64() -> u64;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            value: *mut std::ffi::c_void,
            size: u32,
        ) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn IsUserAnAdmin() -> i32;
    }

    pub fn start() {
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        start_move_worker();
        let _ = std::thread::Builder::new()
            .name("rustsnap-input-hooks".into())
            .spawn(run_hooks)
            .map_err(|error| {
                STARTED.store(false, Ordering::SeqCst);
                *ERROR
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(error.to_string());
            });
        static WATCHDOG_STARTED: OnceLock<()> = OnceLock::new();
        let _ = WATCHDOG_STARTED.get_or_init(|| {
            let _ = std::thread::Builder::new()
                .name("rustsnap-hook-watchdog".into())
                .spawn(|| {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        if WATCHDOG_HOOKS.load(Ordering::Relaxed) && !READY.load(Ordering::Relaxed)
                        {
                            start();
                        }
                    }
                });
        });
    }

    pub fn restart_hooks() {
        let thread_id = HOOK_THREAD_ID.load(Ordering::Relaxed);
        if thread_id == 0 || !READY.load(Ordering::Relaxed) {
            start();
            return;
        }
        unsafe { PostThreadMessageW(thread_id, 0x0012, 0, 0) };
        let _ = std::thread::Builder::new()
            .name("rustsnap-hook-restart".into())
            .spawn(|| {
                for _ in 0..100 {
                    if !STARTED.load(Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                start();
            });
    }

    pub fn topmost_window_count() -> usize {
        unsafe extern "system" fn collect(hwnd: isize, count: isize) -> i32 {
            if unsafe { IsWindowVisible(hwnd) } != 0
                && unsafe { GetWindowLongW(hwnd, -20) } & 0x0000_0008 != 0
            {
                unsafe { *(count as *mut usize) += 1 };
            }
            1
        }
        let mut count = 0usize;
        unsafe { EnumWindows(Some(collect), &mut count as *mut usize as isize) };
        count
    }

    pub fn monitors() -> Vec<super::MonitorDescriptor> {
        unsafe extern "system" fn collect(
            monitor: isize,
            _dc: isize,
            _rect: *mut Rect,
            data: isize,
        ) -> i32 {
            let monitors = unsafe { &mut *(data as *mut Vec<super::MonitorDescriptor>) };
            let mut info = MonitorInfo::default();
            info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
            if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
                let id = String::from_utf16_lossy(&info.device)
                    .trim_end_matches('\0')
                    .to_owned();
                let width = info.work.right - info.work.left;
                let height = info.work.bottom - info.work.top;
                let primary = info.flags & 1 != 0;
                monitors.push(super::MonitorDescriptor {
                    label: format!(
                        "{} · {}×{}",
                        if primary {
                            "ОСНОВНОЙ"
                        } else {
                            "МОНИТОР"
                        },
                        width,
                        height
                    ),
                    id,
                    bounds: [
                        info.monitor.left,
                        info.monitor.top,
                        info.monitor.right,
                        info.monitor.bottom,
                    ],
                    work_area: [
                        info.work.left,
                        info.work.top,
                        info.work.right,
                        info.work.bottom,
                    ],
                    primary,
                });
            }
            1
        }

        let mut monitors: Vec<super::MonitorDescriptor> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                0,
                std::ptr::null(),
                Some(collect),
                &mut monitors as *mut _ as isize,
            );
        }
        monitors.sort_by(|left, right| {
            right
                .primary
                .cmp(&left.primary)
                .then_with(|| left.id.cmp(&right.id))
        });
        monitors
    }

    fn start_move_worker() {
        if MOVE_WORKER.get().is_some() {
            return;
        }
        let (sender, receiver) = sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("rustsnap-window-mover".into())
            .spawn(move || {
                let mut last_update = std::time::Instant::now();
                while receiver.recv().is_ok() {
                    let has_final = FINAL_DRAG
                        .get_or_init(|| Mutex::new(None))
                        .lock()
                        .ok()
                        .is_some_and(|pending| pending.is_some());
                    if !has_final {
                        let rate = MOVE_RATE.load(Ordering::Relaxed);
                        let hz = if rate == 0 { 60 } else { rate.clamp(15, 144) };
                        let interval = std::time::Duration::from_secs_f64(1.0 / hz as f64);
                        if let Some(wait) = interval.checked_sub(last_update.elapsed()) {
                            std::thread::sleep(wait);
                        }
                    }
                    apply_latest_move();
                    last_update = std::time::Instant::now();
                }
            });
        match worker {
            Ok(_) => {
                let _ = MOVE_WORKER.set(sender);
            }
            Err(error) => {
                *ERROR
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) =
                    Some(format!("Не запущен поток управления окнами: {error}"));
            }
        }
    }

    fn wake_move_worker() {
        if let Some(sender) = MOVE_WORKER.get() {
            let _ = sender.try_send(());
        }
    }

    pub fn set_enabled(value: bool) {
        ENABLED.store(value, Ordering::Relaxed);
    }
    pub fn set_autofocus(value: bool) {
        AUTOFOCUS.store(value, Ordering::Relaxed);
    }
    pub fn set_general_options(options: super::GeneralOptions) {
        let mut flags = 0;
        for (enabled, bit) in [
            (options.auto_focus, OPT_AUTOFOCUS),
            (options.aero_snap, OPT_AERO),
            (options.mdi_support, OPT_MDI),
            (options.resize_all, OPT_RESIZE_ALL),
            (options.smart_aero, OPT_SMART_AERO),
            (options.smarter_aero, OPT_SMARTER_AERO),
            (options.zone_enabled, OPT_ZONES),
            (options.avoid_alt_click, OPT_AVOID_ALT_CLICK),
        ] {
            if enabled {
                flags |= bit;
            }
        }
        GENERAL_FLAGS.store(flags, Ordering::Relaxed);
        SNAP_ENABLED.store(options.snap_enabled, Ordering::Relaxed);
        SNAP_WITH_SHIFT.store(options.snap_with_shift, Ordering::Relaxed);
        AUTOFOCUS.store(options.auto_focus, Ordering::Relaxed);
        AVOID_ALT_CLICK.store(options.avoid_alt_click, Ordering::Relaxed);
        CENTER_ZONE_PERCENT.store(options.center_zone_percent.min(100), Ordering::Relaxed);
        CENTER_ZONE_PERCENT_Y.store(options.center_zone_percent_y.min(100), Ordering::Relaxed);
        SCREEN_SNAP_THRESHOLD.store(options.screen_snap_threshold, Ordering::Relaxed);
        WINDOW_SNAP_THRESHOLD.store(options.window_snap_threshold, Ordering::Relaxed);
        SCREEN_SNAP_GAP.store(options.screen_snap_gap.min(64), Ordering::Relaxed);
        WINDOW_SNAP_GAP.store(options.window_snap_gap.min(64), Ordering::Relaxed);
        AERO_THRESHOLD.store(options.aero_threshold, Ordering::Relaxed);
        AERO_GAP.store(options.aero_gap.clamp(-32, 48) as i32, Ordering::Relaxed);
        let key_bits = options
            .aero_keys
            .iter()
            .enumerate()
            .fold(0u64, |bits, (index, key)| {
                bits | ((*key as u64) << (index * 16))
            });
        AERO_KEYS.store(key_bits, Ordering::Relaxed);
        *AERO_LAYOUTS
            .get_or_init(|| RwLock::new(Vec::new()))
            .write()
            .unwrap_or_else(|error| error.into_inner()) = options.aero_monitors;
        AERO_EMPTY_BEHAVIOR.store(
            match options.aero_empty_behavior.as_str() {
                "WindowsHalf" => 1,
                "FullScreen" => 2,
                _ => 0,
            },
            Ordering::Relaxed,
        );
        AERO_HORIZONTAL.store(options.aero_horizontal.min(100), Ordering::Relaxed);
        AERO_VERTICAL.store(options.aero_vertical.min(100), Ordering::Relaxed);
        MOVE_RATE.store(options.resize_timer, Ordering::Relaxed);
        ALLOW_FULLSCREEN.store(options.enable_fullscreen, Ordering::Relaxed);
        DISABLE_MAXIMIZED.store(options.disable_maximized, Ordering::Relaxed);
        AERO_TOP_MAXIMIZE.store(options.aero_top_maximize, Ordering::Relaxed);
        AERO_SHIFT_DOUBLE.store(options.aero_shift_double, Ordering::Relaxed);
        MAXIMIZE_WHEN_FITTING.store(options.maximize_when_fitting, Ordering::Relaxed);
        RESTORE_TITLE_CLICK.store(options.restore_title_click, Ordering::Relaxed);
        WATCHDOG_HOOKS.store(options.watchdog_hooks, Ordering::Relaxed);
        NOTIFY_MOVE_EVENTS.store(options.notify_win_event, Ordering::Relaxed);
        ZONE_GAP.store(options.zone_gap, Ordering::Relaxed);
        ZONE_ACTIVATION_KEY.store(options.zone_activation_key as u32, Ordering::Relaxed);
        *ZONE_LAYOUTS
            .get_or_init(|| RwLock::new(Vec::new()))
            .write()
            .unwrap_or_else(|error| error.into_inner()) = options.zone_monitors;
        CENTER_MODE.store(
            match options.center_mode.as_str() {
                "BottomRight" | "Правый нижний угол" | "За нижний правый угол" => {
                    1
                }
                "Move" | "Перемещение" | "Перемещать" => 2,
                "ClosestSide" | "Ближайшая сторона" | "Ближайшая сторона (диагонали)" => {
                    3
                }
                _ => 0,
            },
            Ordering::Relaxed,
        );
        SNAP_MODE.store(
            match options.snap_mode.as_str() {
                "Screen" | "КРАЯ" | "Края" | "Только края" | "К краям экрана" => {
                    SNAP_SCREEN
                }
                "Applications" | "ПРИЛОЖЕНИЯ" | "Приложения" => SNAP_WINDOWS,
                "Inside" | "ПРИЛОЖЕНИЯ ВНУТРИ" => SNAP_SCREEN | SNAP_WINDOWS_INSIDE,
                "Off" | "ОТКЛЮЧИТЬ" | "Выключено" | "Disabled" => 0,
                "Outside"
                | "КРАЯ И ПРИЛОЖЕНИЯ"
                | "Края и окна"
                | "К краям и внешним границам окон"
                | "К окнам снаружи" => SNAP_SCREEN | SNAP_WINDOWS,
                _ => SNAP_SCREEN | SNAP_WINDOWS,
            },
            Ordering::Relaxed,
        );
    }

    pub fn is_elevated() -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }
    pub fn set_activation_keys(keys: [bool; 8], require_all: bool) {
        let mask = keys.iter().enumerate().fold(0u8, |mask, (index, enabled)| {
            mask | (u8::from(*enabled) << index)
        });
        ACTIVATION_MASK.store(mask, Ordering::Relaxed);
        REQUIRE_ALL_ACTIVATION_KEYS.store(require_all, Ordering::Relaxed);
    }
    pub fn set_mouse_options(options: super::MouseRuntimeOptions) {
        let lock = MOUSE_OPTIONS.get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()));
        if let Ok(mut current) = lock.write() {
            *current = options;
        }
    }

    pub fn set_window_rules(mode: ListMode, rules: &[WindowRule]) {
        let compiled = RuleMatcher::new(mode, rules);
        if let Ok(mut matcher) = WINDOW_RULE_MATCHER
            .get_or_init(|| RwLock::new(RuleMatcher::new(ListMode::Blacklist, &[])))
            .write()
        {
            *matcher = compiled;
        }
        clear_window_policy_cache();
    }

    fn clear_window_policy_cache() {
        if let Ok(mut cached) = WINDOW_POLICY_CACHE
            .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
            .lock()
        {
            cached.clear();
        }
    }

    fn window_policy(hwnd: isize) -> EffectivePolicy {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        let now = unsafe { GetTickCount64() };
        if let Ok(cache) = WINDOW_POLICY_CACHE
            .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
            .lock()
            && let Some((ts, policy)) = cache.get(&(hwnd, pid))
            && now.saturating_sub(*ts) <= 250
        {
            return *policy;
        }
        let policy = window_probe::quick_identity(hwnd).map_or(
            EffectivePolicy {
                allow_move: true,
                allow_resize: true,
                allow_snap: true,
                allow_wheel: true,
                allow_kill: true,
                allow_pause: true,
                treat_mdi_as_normal: false,
                matched_rule_index: None,
            },
            |probe| {
                WINDOW_RULE_MATCHER
                    .get_or_init(|| RwLock::new(RuleMatcher::new(ListMode::Blacklist, &[])))
                    .read()
                    .map(|matcher| matcher.evaluate(&probe))
                    .unwrap_or(EffectivePolicy {
                        allow_move: true,
                        allow_resize: true,
                        allow_snap: true,
                        allow_wheel: true,
                        allow_kill: true,
                        allow_pause: true,
                        treat_mdi_as_normal: false,
                        matched_rule_index: None,
                    })
            },
        );
        if let Ok(mut cache) = WINDOW_POLICY_CACHE
            .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
            .lock()
        {
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert((hwnd, pid), (now, policy));
        }
        policy
    }

    pub fn begin_window_pick() {
        if let Ok(mut picked) = PICKED_WINDOW.get_or_init(|| Mutex::new(None)).lock() {
            *picked = None;
        }
        WINDOW_PICK_ACTIVE.store(true, Ordering::Relaxed);
        PICK_STARTED_WITH_BUTTON.store(unsafe { GetAsyncKeyState(1) } < 0, Ordering::Relaxed);
        set_cursor(IDC_CROSS);
        crate::window_outline::start(window_picker_active);
    }

    pub fn cancel_window_pick() {
        WINDOW_PICK_ACTIVE.store(false, Ordering::Relaxed);
        set_cursor(IDC_ARROW);
    }

    pub fn take_picked_window() -> Option<isize> {
        PICKED_WINDOW
            .get_or_init(|| Mutex::new(None))
            .lock()
            .ok()?
            .take()
    }

    pub fn window_picker_active() -> bool {
        WINDOW_PICK_ACTIVE.load(Ordering::Relaxed)
    }

    pub fn reset_zone_layout_overrides() {
        if let Ok(mut layouts) = ZONE_LAYOUT_OVERRIDES
            .get_or_init(|| RwLock::new(Vec::new()))
            .write()
        {
            layouts.clear();
        }
    }

    pub fn set_keyboard_options(options: super::KeyboardRuntimeOptions) {
        let lock =
            KEYBOARD_OPTIONS.get_or_init(|| RwLock::new(super::KeyboardRuntimeOptions::default()));
        if let Ok(mut current) = lock.write() {
            *current = options;
        }
    }

    pub fn begin_hotkey_capture() {
        if let Ok(mut captured) = CAPTURED_HOTKEY.get_or_init(|| Mutex::new(None)).lock() {
            *captured = None;
        }
        HOTKEY_CAPTURE_ACTIVE.store(true, Ordering::Relaxed);
    }

    pub fn cancel_hotkey_capture() {
        HOTKEY_CAPTURE_ACTIVE.store(false, Ordering::Relaxed);
        if let Ok(mut captured) = CAPTURED_HOTKEY.get_or_init(|| Mutex::new(None)).lock() {
            *captured = None;
        }
    }

    pub fn take_hotkey_capture() -> Option<(u16, u8)> {
        let captured = CAPTURED_HOTKEY
            .get_or_init(|| Mutex::new(None))
            .lock()
            .ok()?
            .take();
        if captured.is_some() {
            HOTKEY_CAPTURE_ACTIVE.store(false, Ordering::Relaxed);
        }
        captured
    }

    fn activation_is_down(held: u8) -> bool {
        let mask = ACTIVATION_MASK.load(Ordering::Relaxed);
        mask != 0
            && if REQUIRE_ALL_ACTIVATION_KEYS.load(Ordering::Relaxed) {
                held & mask == mask
            } else {
                held & mask != 0
            }
    }

    fn mouse_input(message: usize, data: u32) -> Option<(usize, i32, bool)> {
        match message {
            WM_LBUTTONDOWN => Some((0, 0, true)),
            WM_RBUTTONDOWN => Some((1, 0, true)),
            WM_MBUTTONDOWN => Some((2, 0, true)),
            WM_XBUTTONDOWN => Some((if data >> 16 == 1 { 3 } else { 4 }, 0, true)),
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => None,
            WM_MOUSEWHEEL => Some((5, ((data >> 16) as i16 as i32).signum(), true)),
            WM_MOUSEHWHEEL => Some((6, ((data >> 16) as i16 as i32).signum(), true)),
            _ => None,
        }
    }

    fn drag_button_up(button: usize) -> usize {
        match button {
            1 => WM_LBUTTONUP,
            2 => WM_RBUTTONUP,
            3 => WM_MBUTTONUP,
            _ => WM_XBUTTONUP,
        }
    }

    fn window_alpha_state(hwnd: isize) -> WindowAlphaState {
        let original_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
        let mut color_key = 0;
        let mut alpha = 255;
        let mut flags = 0;
        let had_attributes = unsafe {
            GetLayeredWindowAttributes(hwnd, &mut color_key, &mut alpha, &mut flags) != 0
        };
        if !had_attributes || flags & LWA_ALPHA == 0 {
            alpha = 255;
        }
        WindowAlphaState {
            original_style,
            alpha,
            color_key,
            flags,
            had_attributes,
        }
    }

    fn set_window_alpha(hwnd: isize, alpha: u8, state: WindowAlphaState) -> bool {
        let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as isize;
        if style & WS_EX_LAYERED == 0 {
            unsafe { SetWindowLongW(hwnd, GWL_EXSTYLE, (style | WS_EX_LAYERED) as i32) };
        }
        let flags = if state.had_attributes {
            state.flags | LWA_ALPHA
        } else {
            LWA_ALPHA
        };
        unsafe { SetLayeredWindowAttributes(hwnd, state.color_key, alpha, flags) != 0 }
    }

    fn restore_window_alpha(hwnd: isize, state: WindowAlphaState) {
        unsafe { SetWindowLongW(hwnd, GWL_EXSTYLE, state.original_style) };
        if state.original_style as isize & WS_EX_LAYERED != 0 && state.had_attributes {
            unsafe {
                SetLayeredWindowAttributes(hwnd, state.color_key, state.alpha, state.flags);
            }
        }
    }

    fn begin_drag_opacity(hwnd: isize, percent: u8) {
        if percent >= 100 || hwnd == 0 {
            return;
        }
        let state = window_alpha_state(hwnd);
        let map = DRAG_OPACITY.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
        if let Ok(mut states) = map.lock() {
            states.insert(hwnd, state);
        }
        let alpha = ((percent as u16 * 255) / 100) as u8;
        let _ = set_window_alpha(hwnd, alpha, state);
    }

    fn restore_drag_opacity(hwnd: isize) {
        let state = DRAG_OPACITY
            .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
            .lock()
            .ok()
            .and_then(|mut states| states.remove(&hwnd));
        if let Some(state) = state {
            restore_window_alpha(hwnd, state);
            // A wheel/hotkey Transparency action may have updated
            // WINDOW_ALPHA from the temporary drag alpha. That baseline is no
            // longer valid after restoring the original window attributes.
            if let Ok(mut alpha) = WINDOW_ALPHA
                .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                .lock()
            {
                alpha.remove(&hwnd);
            }
        }
    }

    fn is_geometry_action(action: u8) -> bool {
        matches!(
            action,
            3 | 6 | 7 | 9 | 11 | 12 | 13 | 14 | 21 | 22 | 29 | 32
        )
    }

    /// Clamp a computed split without panicking when the safe range is empty
    /// (very narrow/wide monitor or two guides closer than 32 logical pixels).
    fn clamp_ordered(value: i32, min: i32, max: i32) -> i32 {
        if min <= max {
            value.clamp(min, max)
        } else {
            max
        }
    }

    /// Pure geometry for SideSnap/ExtendSnap.
    /// `side`: 0 = left, 1 = right, 2 = top, 3 = bottom.
    /// SideSnap translates the window (keeps its width/height). ExtendSnap
    /// pins the opposite edge and stretches the nearest edge to the work area.
    fn snap_side_rect(visible: Rect, area: Rect, side: usize, extend: bool) -> Rect {
        let width = (visible.right - visible.left).max(1);
        let height = (visible.bottom - visible.top).max(1);
        match side {
            0 => Rect {
                left: area.left,
                right: if extend {
                    visible.right
                } else {
                    area.left + width
                },
                ..visible
            },
            1 => Rect {
                right: area.right,
                left: if extend {
                    visible.left
                } else {
                    area.right - width
                },
                ..visible
            },
            2 => Rect {
                top: area.top,
                bottom: if extend {
                    visible.bottom
                } else {
                    area.top + height
                },
                ..visible
            },
            _ => Rect {
                bottom: area.bottom,
                top: if extend {
                    visible.top
                } else {
                    area.bottom - height
                },
                ..visible
            },
        }
    }

    /// SetWindowPos accepts screen coordinates for top-level windows but
    /// parent-client coordinates for child windows (MDI children). All
    /// geometry in RustSnap is kept in screen coordinates, so convert only at
    /// this boundary.
    fn set_window_rect(hwnd: isize, rect: Rect, flags: u32) -> bool {
        let mut target = rect;
        let is_child = unsafe { GetAncestor(hwnd, GA_ROOT) != hwnd };
        if is_child {
            let parent = unsafe { GetParent(hwnd) };
            if parent != 0 {
                let mut points = [
                    Point {
                        x: rect.left,
                        y: rect.top,
                    },
                    Point {
                        x: rect.right,
                        y: rect.bottom,
                    },
                ];
                unsafe {
                    MapWindowPoints(0, parent, points.as_mut_ptr(), 2);
                }
                target = Rect {
                    left: points[0].x,
                    top: points[0].y,
                    right: points[1].x,
                    bottom: points[1].y,
                };
            }
        }
        unsafe {
            SetWindowPos(
                hwnd,
                0,
                target.left,
                target.top,
                target.right - target.left,
                target.bottom - target.top,
                flags,
            ) != 0
        }
    }

    /// Geometry commands must leave a maximized window in a consistent normal
    /// state. SetWindowPos alone does not clear WS_MAXIMIZE / update the normal
    /// placement, so restore first and let the caller re-read the rectangle.
    fn restore_if_maximized(hwnd: isize) -> bool {
        if unsafe { IsZoomed(hwnd) } != 0 {
            unsafe { ShowWindow(hwnd, 9) }; // SW_RESTORE
            true
        } else {
            false
        }
    }

    fn outer_from_visible(visible: Rect, offset: Rect) -> Rect {
        Rect {
            left: visible.left - offset.left,
            top: visible.top - offset.top,
            right: visible.right - offset.right,
            bottom: visible.bottom - offset.bottom,
        }
    }

    fn rect_top(hwnd: isize) -> i32 {
        let mut rect = Rect::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
            rect.top
        } else {
            i32::MIN / 2
        }
    }

    // Returns false for commands that still need a native implementation;
    // the UI uses the same capability table to mark those rows.
    fn execute_mouse_action(
        hwnd: isize,
        action: u8,
        delta: i32,
        options: &super::MouseRuntimeOptions,
    ) -> bool {
        if hwnd == 0 {
            return false;
        }
        if action == 5 && !window_policy(hwnd).allow_kill {
            return false;
        }
        match action {
            3 => unsafe { PostMessageW(hwnd, 0x0112, SC_RESTORE, 0) != 0 },
            4 => unsafe { PostMessageW(hwnd, 0x0010, 0, 0) != 0 },
            5 => execute_kill_with_safety(hwnd, options.kill_safety),
            6 => unsafe { PostMessageW(hwnd, 0x0112, SC_MINIMIZE, 0) != 0 },
            7 => unsafe {
                PostMessageW(
                    hwnd,
                    0x0112,
                    if IsZoomed(hwnd) != 0 {
                        SC_RESTORE
                    } else {
                        SC_MAXIMIZE
                    },
                    0,
                ) != 0
            },
            8 => unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                ) != 0
            },
            9 => {
                let _ = restore_if_maximized(hwnd);
                let map =
                    ROLLED_WINDOWS.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
                let mut rect = Rect::default();
                if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
                    return false;
                }
                let Ok(mut rolled) = map.lock() else {
                    return false;
                };
                if let Some(old) = rolled.remove(&hwnd) {
                    set_window_rect(
                        hwnd,
                        Rect {
                            left: rect.left,
                            top: rect.top,
                            right: rect.left + (old.right - old.left),
                            bottom: rect.top + (old.bottom - old.top),
                        },
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                } else {
                    rolled.insert(hwnd, rect);
                    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
                    let title_height = ((34u32.saturating_mul(dpi)) / 96) as i32;
                    set_window_rect(
                        hwnd,
                        Rect {
                            left: rect.left,
                            top: rect.top,
                            right: rect.right,
                            bottom: rect.top + title_height.min(rect.bottom - rect.top).max(1),
                        },
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                }
            }
            10 => unsafe {
                let topmost = GetWindowLongW(hwnd, GWL_EXSTYLE) as isize & WS_EX_TOPMOST != 0;
                SetWindowPos(
                    hwnd,
                    if topmost {
                        HWND_NOTOPMOST
                    } else {
                        HWND_TOPMOST
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                ) != 0
            },
            11 => {
                static BORDERLESS_STYLES: OnceLock<Mutex<std::collections::HashMap<isize, i32>>> =
                    OnceLock::new();
                let map =
                    BORDERLESS_STYLES.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
                let Ok(mut styles) = map.lock() else {
                    return false;
                };
                styles.retain(|window, _| unsafe { IsWindow(*window) } != 0);
                let style = if let Some(original) = styles.remove(&hwnd) {
                    original
                } else {
                    let current = unsafe { GetWindowLongW(hwnd, GWL_STYLE) };
                    styles.insert(hwnd, current);
                    current & !(WS_CAPTION as i32) & !(WS_THICKFRAME as i32)
                };
                unsafe {
                    SetWindowLongW(hwnd, GWL_STYLE, style);
                    SetWindowPos(
                        hwnd,
                        0,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    ) != 0
                }
            }
            12 | 13 | 14 => {
                let _ = restore_if_maximized(hwnd);
                let mut rect = Rect::default();
                if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
                    return false;
                }
                let visible = visible_frame_rect(hwnd).unwrap_or(rect);
                let center = Point {
                    x: (visible.left + visible.right) / 2,
                    y: (visible.top + visible.bottom) / 2,
                };
                let monitor = unsafe { MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST) };
                let mut info = MonitorInfo::default();
                info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
                if monitor == 0 || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
                    return false;
                }
                let area = if action == 13 {
                    info.monitor
                } else {
                    info.work
                };
                let horizontal_maximize = action == 14 && delta < 0;
                let target = match action {
                    14 if horizontal_maximize => Rect {
                        left: area.left,
                        top: visible.top,
                        right: area.right,
                        bottom: visible.bottom,
                    },
                    14 => Rect {
                        left: visible.left,
                        top: area.top,
                        right: visible.right,
                        bottom: area.bottom,
                    },
                    12 | 13 => {
                        let placement = if action == 13 {
                            info.monitor
                        } else {
                            info.work
                        };
                        let width = visible.right - visible.left;
                        let height = visible.bottom - visible.top;
                        let left = placement.left + (placement.right - placement.left - width) / 2;
                        let top = placement.top + (placement.bottom - placement.top - height) / 2;
                        Rect {
                            left,
                            top,
                            right: left + width,
                            bottom: top + height,
                        }
                    }
                    _ => return false,
                };
                set_visible_frame_rect(hwnd, target)
            }
            15 => {
                bring_window_to_front(hwnd);
                true
            }
            16 | 17 => cycle_window(hwnd, action == 17, false),
            18 => show_window_list(hwnd, true, Some(12)),
            19 => show_window_list(hwnd, true, None),
            20 => show_window_list(hwnd, false, None),
            21 | 22 => snap_window_side(hwnd, action == 22),
            23 | 24 => cycle_zone_layout(hwnd, action == 23),
            25 => minimize_other_windows(hwnd),
            26 => show_system_menu(hwnd),
            32 => move_to_next_monitor(hwnd),
            27 if delta != 0 && options.volume_scope_system => {
                let key = if delta > 0 {
                    VK_VOLUME_UP
                } else {
                    VK_VOLUME_DOWN
                };
                for _ in 0..options.volume_step.clamp(1, 25) {
                    unsafe {
                        keybd_event(key, 0, 0, 0);
                        keybd_event(key, 0, 2, 0);
                    }
                }
                true
            }
            28 if delta != 0 && options.opacity_scope_window => {
                let map = WINDOW_ALPHA.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
                let Ok(mut alpha) = map.lock() else {
                    return false;
                };
                alpha.retain(|window, _| unsafe { IsWindow(*window) } != 0);
                let mut state = *alpha
                    .entry(hwnd)
                    .or_insert_with(|| window_alpha_state(hwnd));
                state.alpha = if delta > 0 {
                    state
                        .alpha
                        .saturating_add(options.opacity_step.clamp(1, 25))
                } else {
                    state
                        .alpha
                        .saturating_sub(options.opacity_step.clamp(1, 25))
                };
                if state.alpha == 255 && state.original_style as isize & WS_EX_LAYERED == 0 {
                    alpha.remove(&hwnd);
                    restore_window_alpha(hwnd, state);
                    true
                } else if set_window_alpha(hwnd, state.alpha, state) {
                    alpha.insert(hwnd, state);
                    true
                } else {
                    false
                }
            }
            31 => {
                unsafe {
                    keybd_event(VK_VOLUME_MUTE, 0, 0, 0);
                    keybd_event(VK_VOLUME_MUTE, 0, 2, 0);
                }
                true
            }
            29 if delta != 0 => resize_window_by_wheel(hwnd, delta),
            30 if delta != 0 => post_horizontal_wheel(hwnd, delta),
            _ => false,
        }
    }

    fn execute_kill_with_safety(hwnd: isize, safety: u8) -> bool {
        if window_probe::quick_identity(hwnd)
            .is_some_and(|probe| crate::matcher::is_protected_process(&probe.process_name))
        {
            return true;
        }
        match safety {
            1 => {
                if HELD_MODIFIERS.load(Ordering::Relaxed) & 0b1100_0000 == 0 {
                    return true;
                }
            }
            2 => {
                let now = unsafe { GetTickCount64() };
                let mut last = LAST_KILL_REQUEST
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                let confirmed = last.is_some_and(|(tick, previous)| {
                    previous == hwnd && now.saturating_sub(tick) <= 900
                });
                if !confirmed {
                    *last = Some((now, hwnd));
                    return true;
                }
                *last = None;
            }
            3 => {
                // Open and retain a handle to the *original* process before the
                // dialog becomes asynchronous. A raw HWND is not a stable
                // identity: if the window closes while the dialog is open,
                // Windows may reuse the HWND for an unrelated process. Keeping
                // the process handle open prevents that PID from being reused
                // and guarantees we terminate only the process the user saw.
                let Some(process) = open_window_process(hwnd) else {
                    return true;
                };
                if KILL_CONFIRM_OPEN.swap(true, Ordering::SeqCst) {
                    unsafe { CloseHandle(process) };
                    return true;
                }
                let spawned = std::thread::Builder::new()
                    .name("rustsnap-kill-confirm".into())
                    .spawn(move || {
                        let text: Vec<u16> =
                            "Завершить процесс этого окна?\0".encode_utf16().collect();
                        let caption: Vec<u16> =
                            "RUSTSNAP · ПОДТВЕРЖДЕНИЕ\0".encode_utf16().collect();
                        if unsafe {
                            MessageBoxW(hwnd, text.as_ptr(), caption.as_ptr(), 0x0000_0134)
                        } != 6
                        {
                            unsafe { CloseHandle(process) };
                            KILL_CONFIRM_OPEN.store(false, Ordering::SeqCst);
                            return;
                        }
                        terminate_process_handle(process);
                        KILL_CONFIRM_OPEN.store(false, Ordering::SeqCst);
                    });
                if spawned.is_err() {
                    KILL_CONFIRM_OPEN.store(false, Ordering::SeqCst);
                    unsafe { CloseHandle(process) };
                }
                return true;
            }
            _ => {}
        }
        terminate_window_process(hwnd);
        true
    }

    fn open_window_process(hwnd: isize) -> Option<isize> {
        let mut process_id = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
        if process_id == 0 || process_id == unsafe { GetCurrentProcessId() } {
            return None;
        }
        let process = unsafe { OpenProcess(0x0001, 0, process_id) };
        (process != 0).then_some(process)
    }

    fn terminate_process_handle(process: isize) {
        unsafe {
            TerminateProcess(process, 1);
            CloseHandle(process);
        }
    }

    fn terminate_window_process(hwnd: isize) {
        if let Some(process) = open_window_process(hwnd) {
            terminate_process_handle(process);
        }
    }

    fn is_window_cloaked(hwnd: isize) -> bool {
        let mut cloaked = 0u32;
        let result = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                14, // DWMWA_CLOAKED
                &mut cloaked as *mut u32 as *mut std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
        result == 0 && cloaked != 0
    }

    fn is_switchable_window(hwnd: isize, require_title: bool) -> bool {
        if hwnd == 0 || unsafe { IsWindowVisible(hwnd) } == 0 || is_own_process(hwnd) {
            return false;
        }
        if unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as isize & WS_EX_TOOLWINDOW != 0 {
            return false;
        }
        if is_window_cloaked(hwnd) {
            return false;
        }
        let Some(rect) = window_rect(hwnd) else {
            return false;
        };
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return false;
        }
        if require_title && unsafe { GetWindowTextLengthW(hwnd) } <= 0 {
            return false;
        }
        true
    }

    fn cycle_window(hwnd: isize, backwards: bool, same_monitor: bool) -> bool {
        let windows = visible_windows(0)
            .into_iter()
            .filter(|(window, rect)| {
                is_switchable_window(*window, true)
                    && (!same_monitor || {
                        let source = monitor_for_rect(window_rect(hwnd).unwrap_or(*rect));
                        let candidate = monitor_for_rect(*rect);
                        matches!((source, candidate), (Some(a), Some(b)) if a.device == b.device)
                    })
            })
            .collect::<Vec<_>>();
        if windows.is_empty() {
            return false;
        }
        // EnumWindows returns topmost first. Move one slot from the requested
        // window and wrap around when it reaches either end of the z-order.
        let current = windows.iter().position(|(window, _)| *window == hwnd);
        let target = current.map(|position| {
            let count = windows.len();
            let next = if backwards {
                (position + count - 1) % count
            } else {
                (position + 1) % count
            };
            windows[next].0
        });
        if let Some(target) = target {
            bring_window_to_front(target);
            true
        } else {
            false
        }
    }

    fn window_rect(hwnd: isize) -> Option<Rect> {
        let mut rect = Rect::default();
        (unsafe { GetWindowRect(hwnd, &mut rect) } != 0).then_some(rect)
    }

    fn minimize_other_windows(except: isize) -> bool {
        let windows = visible_windows(except);
        let mut changed = false;
        for (hwnd, _) in windows {
            if hwnd == 0 || is_own_process(hwnd) || !window_has_caption(hwnd) {
                continue;
            }
            unsafe { ShowWindow(hwnd, 6) };
            changed = true;
        }
        changed
    }

    fn is_own_process(hwnd: isize) -> bool {
        let mut process_id = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
        process_id != 0 && process_id == unsafe { GetCurrentProcessId() }
    }

    fn window_has_caption(hwnd: isize) -> bool {
        unsafe { GetWindowLongW(hwnd, GWL_STYLE) as isize & WS_CAPTION != 0 }
    }

    fn show_system_menu(hwnd: isize) -> bool {
        let mut point = Point::default();
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return false;
        }
        let mut owner_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut owner_pid) };
        if owner_pid == 0 || owner_pid == unsafe { GetCurrentProcessId() } {
            return false;
        }
        let _ = std::thread::Builder::new()
            .name("rustsnap-system-menu".into())
            .spawn(move || {
                let mut current_pid = 0u32;
                unsafe { GetWindowThreadProcessId(hwnd, &mut current_pid) };
                if unsafe { IsWindow(hwnd) } == 0 || current_pid != owner_pid {
                    return;
                }
                let menu = unsafe { GetSystemMenu(hwnd, 0) };
                if menu == 0 {
                    return;
                }
                unsafe { SetForegroundWindow(hwnd) };
                let selected = unsafe {
                    TrackPopupMenu(menu, 0x0100, point.x, point.y, 0, hwnd, std::ptr::null())
                };
                unsafe { PostMessageW(hwnd, WM_NULL, 0, 0) };
                if selected != 0 {
                    let mut current_pid = 0u32;
                    unsafe { GetWindowThreadProcessId(hwnd, &mut current_pid) };
                    if unsafe { IsWindow(hwnd) } == 0 || current_pid != owner_pid {
                        return;
                    }
                    unsafe { PostMessageW(hwnd, 0x0112, selected as usize, 0) };
                }
            });
        true
    }

    fn show_window_list(hwnd: isize, same_monitor: bool, limit: Option<usize>) -> bool {
        let Some(source_rect) = window_rect(hwnd) else {
            return false;
        };
        let source_monitor = monitor_for_rect(source_rect).map(|monitor| monitor.device);
        let mut windows = visible_windows(0)
            .into_iter()
            .filter(|(candidate, rect)| {
                *candidate != hwnd
                    && is_switchable_window(*candidate, true)
                    && (!same_monitor
                        || source_monitor.as_ref().is_some_and(|source| {
                            monitor_for_rect(*rect).is_some_and(|monitor| &monitor.device == source)
                        }))
            })
            .collect::<Vec<_>>();
        if let Some(limit) = limit {
            windows.truncate(limit);
        }
        if windows.is_empty() {
            return false;
        }
        let mut point = Point::default();
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return false;
        }
        let mut owner_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut owner_pid) };
        if owner_pid == 0 || owner_pid == unsafe { GetCurrentProcessId() } {
            return false;
        }
        let entries: Vec<(isize, u32)> = windows
            .into_iter()
            .map(|(window, _)| {
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(window, &mut pid) };
                (window, pid)
            })
            .collect();
        let _ = std::thread::Builder::new()
            .name("rustsnap-window-list".into())
            .spawn(move || {
                let menu = unsafe { CreatePopupMenu() };
                if menu == 0 {
                    return;
                }
                let mut selectable = Vec::new();
                for (window, pid) in entries {
                    if pid == 0 || unsafe { IsWindow(window) } == 0 {
                        continue;
                    }
                    let mut current_pid = 0u32;
                    unsafe { GetWindowThreadProcessId(window, &mut current_pid) };
                    if current_pid != pid {
                        continue;
                    }
                    let title_len = unsafe { GetWindowTextLengthW(window) }.clamp(0, 512) as usize;
                    let mut title = vec![0u16; title_len.saturating_add(1).max(2)];
                    let copied =
                        unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
                    if copied <= 0 {
                        continue;
                    }
                    title.truncate(copied as usize + 1);
                    let id = selectable.len() + 1;
                    if unsafe { AppendMenuW(menu, 0, id, title.as_ptr()) } != 0 {
                        selectable.push((window, pid));
                    }
                }
                if selectable.is_empty() {
                    unsafe { DestroyMenu(menu) };
                    return;
                }
                let mut current_owner_pid = 0u32;
                unsafe { GetWindowThreadProcessId(hwnd, &mut current_owner_pid) };
                if unsafe { IsWindow(hwnd) } == 0 || current_owner_pid != owner_pid {
                    unsafe { DestroyMenu(menu) };
                    return;
                }
                unsafe { SetForegroundWindow(hwnd) };
                let selected = unsafe {
                    TrackPopupMenu(menu, 0x0100, point.x, point.y, 0, hwnd, std::ptr::null())
                };
                unsafe {
                    PostMessageW(hwnd, WM_NULL, 0, 0);
                    DestroyMenu(menu);
                }
                if let Some(target) = selected
                    .checked_sub(1)
                    .and_then(|index| selectable.get(index as usize))
                    .copied()
                {
                    let (target, target_pid) = target;
                    let mut current_pid = 0u32;
                    unsafe { GetWindowThreadProcessId(target, &mut current_pid) };
                    if unsafe { IsWindow(target) } != 0 && current_pid == target_pid {
                        bring_window_to_front(target);
                    }
                }
            });
        true
    }

    fn resize_window_by_wheel(hwnd: isize, delta: i32) -> bool {
        if GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_RESIZE_ALL == 0
            && !window_has_resize_frame(hwnd)
        {
            return false;
        }
        let _ = restore_if_maximized(hwnd);
        let Some(mut rect) = visible_frame_rect(hwnd).or_else(|| window_rect(hwnd)) else {
            return false;
        };
        let step = delta.signum() * 32;
        let width = (rect.right - rect.left).saturating_add(step).max(80);
        let height = (rect.bottom - rect.top).saturating_add(step).max(60);
        let center_x = (rect.left + rect.right) / 2;
        let center_y = (rect.top + rect.bottom) / 2;
        rect.left = center_x - width / 2;
        rect.right = rect.left + width;
        rect.top = center_y - height / 2;
        rect.bottom = rect.top + height;
        set_visible_frame_rect(hwnd, rect)
    }

    fn post_horizontal_wheel(hwnd: isize, delta: i32) -> bool {
        let mut point = Point::default();
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return false;
        }
        let target = {
            let child = unsafe { WindowFromPoint(point) };
            if child != 0 { child } else { hwnd }
        };
        let wheel = ((delta * 120) as u16 as usize) << 16;
        let coordinates =
            ((point.x as i16 as u16 as usize) | ((point.y as i16 as u16 as usize) << 16)) as isize;
        unsafe { PostMessageW(target, 0x020E, wheel, coordinates) != 0 }
    }

    fn cycle_zone_layout(hwnd: isize, next: bool) -> bool {
        let Some(rect) = window_rect(hwnd) else {
            return false;
        };
        let Some(monitor) = monitor_for_rect(rect) else {
            return false;
        };
        let id = String::from_utf16_lossy(&monitor.device)
            .trim_end_matches('\0')
            .to_owned();
        let current_profile = ZONE_LAYOUT_OVERRIDES
            .get_or_init(|| RwLock::new(Vec::new()))
            .read()
            .ok()
            .and_then(|layouts| {
                layouts
                    .iter()
                    .find(|profile| profile.monitor_id == id)
                    .cloned()
            })
            .or_else(|| {
                ZONE_LAYOUTS
                    .get_or_init(|| RwLock::new(Vec::new()))
                    .read()
                    .ok()
                    .and_then(|layouts| {
                        layouts
                            .iter()
                            .find(|profile| profile.monitor_id == id)
                            .cloned()
                    })
            })
            .unwrap_or_else(|| ZoneMonitorLayout::default_for(id.clone()));
        let current = match (current_profile.columns, current_profile.rows) {
            (3, 1) => 1,
            (1, 3) => 2,
            (2, 1) => 3,
            _ => 0,
        };
        let preset = if next {
            (current + 1) % 4
        } else {
            (current + 3) % 4
        };
        let mut updated = current_profile;
        updated.apply_preset(preset);
        let overrides = ZONE_LAYOUT_OVERRIDES.get_or_init(|| RwLock::new(Vec::new()));
        let Ok(mut overrides) = overrides.write() else {
            return false;
        };
        if let Some(profile) = overrides
            .iter_mut()
            .find(|profile| profile.monitor_id == id)
        {
            *profile = updated;
        } else {
            overrides.push(updated);
        }
        true
    }

    fn snap_window_side(hwnd: isize, extend: bool) -> bool {
        let _ = restore_if_maximized(hwnd);
        let mut rect = Rect::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return false;
        }
        let visible = visible_frame_rect(hwnd).unwrap_or(rect);
        let center = Point {
            x: (visible.left + visible.right) / 2,
            y: (visible.top + visible.bottom) / 2,
        };
        let monitor = unsafe { MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST) };
        let mut info = MonitorInfo::default();
        info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
        if monitor == 0 || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return false;
        }
        let area = info.work;
        let distances = [
            (visible.left - area.left).unsigned_abs(),
            (area.right - visible.right).unsigned_abs(),
            (visible.top - area.top).unsigned_abs(),
            (area.bottom - visible.bottom).unsigned_abs(),
        ];
        let side = distances
            .iter()
            .enumerate()
            .min_by_key(|(_, value)| *value)
            .map(|(index, _)| index)
            .unwrap_or(0);
        set_visible_frame_rect(hwnd, snap_side_rect(visible, area, side, extend))
    }

    fn move_to_next_monitor(hwnd: isize) -> bool {
        let displays = monitors();
        if displays.len() < 2 {
            return false;
        }
        let _ = restore_if_maximized(hwnd);
        let mut rect = Rect::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return false;
        }
        let cx = (rect.left + rect.right) / 2;
        let cy = (rect.top + rect.bottom) / 2;
        let current = displays
            .iter()
            .position(|monitor| {
                cx >= monitor.bounds[0]
                    && cx < monitor.bounds[2]
                    && cy >= monitor.bounds[1]
                    && cy < monitor.bounds[3]
            })
            .unwrap_or(0);
        let next = &displays[(current + 1) % displays.len()];
        let width = (rect.right - rect.left).min(next.work_area[2] - next.work_area[0]);
        let height = (rect.bottom - rect.top).min(next.work_area[3] - next.work_area[1]);
        let x = next.work_area[0] + (next.work_area[2] - next.work_area[0] - width) / 2;
        let y = next.work_area[1] + (next.work_area[3] - next.work_area[1] - height) / 2;
        set_window_rect(
            hwnd,
            Rect {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            },
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    pub fn status() -> String {
        if READY.load(Ordering::Relaxed) {
            if ENABLED.load(Ordering::Relaxed) {
                "ГЛОБАЛЬНЫЙ ХУК: РАБОТАЕТ · ЖЕСТЫ ВКЛЮЧЕНЫ".into()
            } else {
                "ГЛОБАЛЬНЫЙ ХУК: ПАУЗА".into()
            }
        } else {
            let error = ERROR
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|value| value.clone());
            error
                .map(|message| format!("ХУК НЕ ЗАПУЩЕН: {message}"))
                .unwrap_or_else(|| "ГЛОБАЛЬНЫЙ ХУК: ЗАПУСК…".into())
        }
    }

    fn run_hooks() {
        HOOK_THREAD_ID.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
        unsafe {
            let module = GetModuleHandleW(null());
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), module, 0);
            let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0);
            if mouse == 0 || keyboard == 0 {
                let error = std::io::Error::last_os_error().to_string();
                *ERROR
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(error);
                if mouse != 0 {
                    UnhookWindowsHookEx(mouse);
                }
                if keyboard != 0 {
                    UnhookWindowsHookEx(keyboard);
                }
                HOOK_THREAD_ID.store(0, Ordering::Relaxed);
                STARTED.store(false, Ordering::SeqCst);
                return;
            }
            reset_input_state();
            READY.store(true, Ordering::Relaxed);
            let mut message = Msg {
                hwnd: 0,
                message: 0,
                wparam: 0,
                lparam: 0,
                time: 0,
                point: Point::default(),
                private: 0,
            };
            while GetMessageW(&mut message, 0, 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            READY.store(false, Ordering::Relaxed);
            HOOK_THREAD_ID.store(0, Ordering::Relaxed);
            STARTED.store(false, Ordering::SeqCst);
            UnhookWindowsHookEx(mouse);
            UnhookWindowsHookEx(keyboard);
        }
    }

    fn reset_input_state() {
        SWALLOW_KEY_UP.store(0, Ordering::Relaxed);
        ALT_TAP_PENDING.store(false, Ordering::Relaxed);
        ACTIVATION_TAP_PENDING.store(false, Ordering::Relaxed);
        ALT_TAB_SWITCH_ACTIVE.store(false, Ordering::Relaxed);
        SCROLL_LOCK_KEY_DOWN.store(false, Ordering::Relaxed);
        if let Ok(mut keys) = KEYBOARD_KEYS_DOWN
            .get_or_init(|| Mutex::new(std::collections::HashSet::new()))
            .lock()
        {
            keys.clear();
        }
        clear_intercepted_drag();
        sync_physical_modifiers();
    }

    unsafe extern "system" fn keyboard_hook(code: i32, wparam: usize, lparam: isize) -> isize {
        if code == HC_ACTION {
            let key = unsafe { &*(lparam as *const KeyboardData) };
            let down = matches!(wparam, WM_KEYDOWN | WM_SYSKEYDOWN);
            let up = matches!(wparam, WM_KEYUP | WM_SYSKEYUP);
            let vk = key.vk_code as u16;
            // Never react to synthetic input (our own Ctrl-tap, media keys,
            // automation). It still reaches the foreground application.
            if key.flags & LLKHF_INJECTED != 0 {
                return unsafe { CallNextHookEx(0, code, wparam, lparam) };
            }
            let swallowed_vk = SWALLOW_KEY_UP.load(Ordering::Relaxed);
            let swallow_this_up = up && swallowed_vk == vk as u32;
            let swallowed_repeat = down && swallowed_vk == vk as u32;
            if swallow_this_up {
                SWALLOW_KEY_UP.store(0, Ordering::Relaxed);
            }
            let was_activated = activation_is_down(HELD_MODIFIERS.load(Ordering::Relaxed));
            if down
                && !HOTKEY_CAPTURE_ACTIVE.load(Ordering::Relaxed)
                && (key.vk_code == VK_PRINT || key.vk_code == VK_SNAPSHOT)
            {
                begin_screenshot_capture();
            }
            if down && !HOTKEY_CAPTURE_ACTIVE.load(Ordering::Relaxed) && key.vk_code == VK_S {
                let held = HELD_MODIFIERS.load(Ordering::Relaxed);
                if held & 0b1100_0000 != 0 && held & 0b0000_1100 != 0 {
                    begin_screenshot_capture();
                }
            }
            if down && key.vk_code == VK_ESCAPE {
                if WINDOW_PICK_ACTIVE.load(Ordering::Relaxed) {
                    cancel_window_pick();
                }
                SCREENSHOT_CAPTURE.store(false, Ordering::Relaxed);
                clear_intercepted_drag();
            }
            if down || up {
                let bit = match key.vk_code {
                    VK_LMENU => Some(0),
                    VK_RMENU => Some(1),
                    VK_LWIN => Some(2),
                    VK_RWIN => Some(3),
                    VK_LCONTROL => Some(4),
                    VK_RCONTROL => Some(5),
                    VK_LSHIFT => Some(6),
                    VK_RSHIFT => Some(7),
                    VK_MENU => Some(if key.flags & LLKHF_EXTENDED != 0 {
                        1
                    } else {
                        0
                    }),
                    0x11 => Some(if key.flags & LLKHF_EXTENDED != 0 {
                        5
                    } else {
                        4
                    }),
                    VK_SHIFT => Some(if key.scan_code == 0x36 { 7 } else { 6 }),
                    _ => None,
                };
                if let Some(bit) = bit {
                    if down {
                        HELD_MODIFIERS.fetch_or(1 << bit, Ordering::Relaxed);
                    } else {
                        HELD_MODIFIERS.fetch_and(!(1 << bit), Ordering::Relaxed);
                    }
                }
            }
            if vk == 0x91 {
                if down && !SCROLL_LOCK_KEY_DOWN.swap(true, Ordering::Relaxed) {
                    let paused = !SCROLL_LOCK_TOGGLED.load(Ordering::Relaxed);
                    SCROLL_LOCK_TOGGLED.store(paused, Ordering::Relaxed);
                    if paused {
                        clear_intercepted_drag();
                    }
                } else if up {
                    SCROLL_LOCK_KEY_DOWN.store(false, Ordering::Relaxed);
                }
            }
            let key_down_once = if down {
                KEYBOARD_KEYS_DOWN
                    .get_or_init(|| Mutex::new(std::collections::HashSet::new()))
                    .lock()
                    .map(|mut keys| keys.insert(vk))
                    .unwrap_or(false)
            } else {
                if up {
                    if let Ok(mut keys) = KEYBOARD_KEYS_DOWN
                        .get_or_init(|| Mutex::new(std::collections::HashSet::new()))
                        .lock()
                    {
                        keys.remove(&vk);
                    }
                }
                false
            };
            // The bookkeeping above must run for every key-up, including the
            // key-up we intentionally hide from the foreground application.
            // Otherwise the key remains in KEYBOARD_KEYS_DOWN forever and the
            // next press is treated as a repeat (hotkeys worked every other time).
            if swallow_this_up {
                return 1;
            }
            if swallowed_repeat {
                // Suppress auto-repeat of a key whose initial press was consumed
                // by a hotkey or by hotkey capture.
                return 1;
            }
            if down
                && key_down_once
                && HOTKEY_CAPTURE_ACTIVE.load(Ordering::Relaxed)
                && !is_modifier_key(vk)
            {
                if let Ok(mut captured) = CAPTURED_HOTKEY.get_or_init(|| Mutex::new(None)).lock() {
                    *captured = Some((vk, HELD_MODIFIERS.load(Ordering::Relaxed)));
                }
                HOTKEY_CAPTURE_ACTIVE.store(false, Ordering::Relaxed);
                SWALLOW_KEY_UP.store(vk as u32, Ordering::Relaxed);
                return 1;
            }
            let options = KEYBOARD_OPTIONS
                .get_or_init(|| RwLock::new(super::KeyboardRuntimeOptions::default()))
                .read()
                .map(|options| options.clone())
                .unwrap_or_default();
            let held = HELD_MODIFIERS.load(Ordering::Relaxed);
            let activated = activation_is_down(held);
            // While the standard Windows Alt+Tab switcher is held open, all
            // mouse input belongs to it: the user must be able to hover and
            // left-click a thumbnail. Cancel any active RustSnap capture and
            // pass mouse events straight through until Alt is released.
            if down && (vk == 0x09 || vk == 0x1B) {
                if vk == 0x09 && held & 0b0000_0011 != 0 {
                    if !ALT_TAB_SWITCH_ACTIVE.swap(true, Ordering::SeqCst) {
                        clear_intercepted_drag();
                    }
                } else if vk == 0x1B && ALT_TAB_SWITCH_ACTIVE.load(Ordering::Relaxed) {
                    ALT_TAB_SWITCH_ACTIVE.store(false, Ordering::Relaxed);
                }
            }
            if up
                && matches!(vk, 0xA4 | 0xA5 | 0x12)
                && held & 0b0000_0011 == 0
                && ALT_TAB_SWITCH_ACTIVE.swap(false, Ordering::SeqCst)
            {
                // Switcher closed (Windows commits the selection on Alt-up).
            }
            let alt_key = matches!(vk, 0xA4 | 0xA5 | 0x12);
            let is_activation_key = is_modifier_key(vk) && {
                let bit = match key.vk_code {
                    VK_LMENU => 0,
                    VK_RMENU => 1,
                    VK_LWIN => 2,
                    VK_RWIN => 3,
                    VK_LCONTROL => 4,
                    VK_RCONTROL => 5,
                    VK_LSHIFT => 6,
                    VK_RSHIFT => 7,
                    VK_MENU => {
                        if key.flags & LLKHF_EXTENDED != 0 {
                            1
                        } else {
                            0
                        }
                    }
                    0x11 => {
                        if key.flags & LLKHF_EXTENDED != 0 {
                            5
                        } else {
                            4
                        }
                    }
                    VK_SHIFT => {
                        if key.scan_code == 0x36 {
                            7
                        } else {
                            6
                        }
                    }
                    _ => 8,
                };
                bit < 8 && (ACTIVATION_MASK.load(Ordering::Relaxed) & (1 << bit) != 0)
            };
            if down && !alt_key && held & 0b0000_0011 != 0 {
                ALT_TAP_PENDING.store(false, Ordering::Relaxed);
            }
            if down && alt_key && !was_activated {
                ALT_TAP_PENDING.store(true, Ordering::Relaxed);
            }
            if down && !is_activation_key {
                ACTIVATION_TAP_PENDING.store(false, Ordering::Relaxed);
            }
            if down && is_activation_key && !was_activated {
                ACTIVATION_TAP_PENDING.store(true, Ordering::Relaxed);
            }
            if up
                && alt_key
                && options.block_alt_menu
                && ALT_TAP_PENDING.swap(false, Ordering::Relaxed)
            {
                // Send a harmless Ctrl tap before releasing Alt so Windows
                // cancels the menu activation without leaving Alt stuck down.
                unsafe {
                    keybd_event(0x11, 0, 0, 0);
                    keybd_event(0x11, 0, 2, 0);
                }
            }
            let paused = options.pause_scroll_lock && (unsafe { GetKeyState(0x91) } & 1 != 0);
            if !paused && ENABLED.load(Ordering::Relaxed) {
                if up
                    && is_activation_key
                    && options.action_without_click != 0
                    && !activation_is_down(HELD_MODIFIERS.load(Ordering::Relaxed))
                    && ACTIVATION_TAP_PENDING.swap(false, Ordering::Relaxed)
                {
                    let hwnd = keyboard_target_window(true);
                    let mouse_options = MOUSE_OPTIONS
                        .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
                        .read()
                        .map(|options| options.clone())
                        .unwrap_or_default();
                    let _ =
                        execute_keyboard_action(hwnd, options.action_without_click, &mouse_options);
                }
                if key_down_once
                    && let Some(binding) = options.hotkeys.iter().find(|binding| {
                        binding.key == vk && keyboard_modifiers_match(binding.modifiers, held)
                    })
                {
                    ACTIVATION_TAP_PENDING.store(false, Ordering::Relaxed);
                    let hwnd = keyboard_target_window(binding.apply_to_pointed_window);
                    let mouse_options = MOUSE_OPTIONS
                        .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
                        .read()
                        .map(|options| options.clone())
                        .unwrap_or_default();
                    if execute_keyboard_action(hwnd, binding.action, &mouse_options) {
                        SWALLOW_KEY_UP.store(vk as u32, Ordering::Relaxed);
                        return 1;
                    }
                }
            }
            if down
                && ENABLED.load(Ordering::Relaxed)
                && !paused
                && GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_AERO != 0
                && activated
                && HELD_MODIFIERS.load(Ordering::Relaxed) & 0b1100_0000 == 0
                && handle_aero_adjustment(key.vk_code as u16)
            {
                return 1;
            }
        }
        unsafe { CallNextHookEx(0, code, wparam, lparam) }
    }

    fn keyboard_modifiers_match(required: u8, held: u8) -> bool {
        [
            (0b0000_0001, 0b0000_0010),
            (0b0000_0100, 0b0000_1000),
            (0b0001_0000, 0b0010_0000),
            (0b0100_0000, 0b1000_0000),
        ]
        .into_iter()
        .all(|(left, right)| {
            let wanted = required & (left | right);
            let actual = held & (left | right);
            match wanted {
                0 => actual == 0,
                bits if bits == left | right => actual != 0,
                bits => actual & bits == bits,
            }
        })
    }

    fn is_modifier_key(vk: u16) -> bool {
        matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
    }

    fn modifier_is_pressed(vk: u16) -> bool {
        let down = |key| unsafe { GetAsyncKeyState(key) } < 0;
        match vk {
            0 => false,
            0x10 => down(0xA0) || down(0xA1),
            0x11 => down(0xA2) || down(0xA3),
            0x12 => down(0xA4) || down(0xA5),
            0x5B => down(0x5B) || down(0x5C),
            other => down(other as i32),
        }
    }

    fn keyboard_target_window(pointed: bool) -> isize {
        if pointed {
            let mut point = Point::default();
            if unsafe { GetCursorPos(&mut point) } != 0 {
                let under_pointer = unsafe { WindowFromPoint(point) };
                let root = unsafe { GetAncestor(under_pointer, GA_ROOT) };
                if root != 0 {
                    return root;
                }
            }
        }
        unsafe { GetForegroundWindow() }
    }

    fn execute_keyboard_action(
        hwnd: isize,
        action: u8,
        options: &super::MouseRuntimeOptions,
    ) -> bool {
        match action {
            40 | 41 => {
                let packed = AERO_KEYS.load(Ordering::Relaxed);
                let key = if action == 40 {
                    (packed & 0xFFFF) as u16
                } else {
                    ((packed >> 16) & 0xFFFF) as u16
                };
                handle_aero_adjustment(key)
            }
            42 if hwnd != 0 => {
                let mut state = window_alpha_state(hwnd);
                state.alpha = 128;
                if set_window_alpha(hwnd, 128, state) {
                    WINDOW_ALPHA
                        .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                        .lock()
                        .map(|mut alpha| alpha.insert(hwnd, state))
                        .is_ok()
                } else {
                    false
                }
            }
            _ => execute_mouse_action(hwnd, action, 1, options),
        }
    }

    fn begin_screenshot_capture() {
        SCREENSHOT_CAPTURE_UNTIL.store(
            unsafe { GetTickCount64() }.saturating_add(60_000),
            Ordering::Relaxed,
        );
        SCREENSHOT_CAPTURE.store(true, Ordering::Relaxed);
        clear_intercepted_drag();
    }

    fn clear_intercepted_drag() {
        let drag = DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(drag) = drag {
            if drag.notify_events {
                unsafe { NotifyWinEvent(0x000B, drag.hwnd, 0, 0) };
            }
            restore_drag_opacity(drag.hwnd);
        }
        *FINAL_DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *AERO_DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        set_cursor(IDC_ARROW);
    }

    unsafe extern "system" fn mouse_hook(code: i32, wparam: usize, lparam: isize) -> isize {
        if code != HC_ACTION {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let mouse = unsafe { &*(lparam as *const MouseData) };
        sync_physical_modifiers();
        if wparam != WM_MOUSEMOVE {
            ALT_TAP_PENDING.store(false, Ordering::Relaxed);
            ACTIVATION_TAP_PENDING.store(false, Ordering::Relaxed);
            if matches!(
                wparam,
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
            ) {
                clear_window_policy_cache();
            }
        }
        if ALT_TAB_SWITCH_ACTIVE.load(Ordering::Relaxed) {
            if HELD_MODIFIERS.load(Ordering::Relaxed) & 0b0000_0011 == 0 {
                // Alt was released while a key-up was missed: resume normal work.
                ALT_TAB_SWITCH_ACTIVE.store(false, Ordering::Relaxed);
            } else {
                // Never start/continue a RustSnap gesture over the Windows switcher.
                return unsafe { CallNextHookEx(0, code, wparam, lparam) };
            }
        }
        if WINDOW_PICK_ACTIVE.load(Ordering::Relaxed) {
            if wparam == WM_MOUSEMOVE {
                // Keep mouse movement flowing through Windows so the pointer never freezes.
                set_cursor(IDC_CROSS);
                return unsafe { CallNextHookEx(0, code, wparam, lparam) };
            }
            if wparam == WM_LBUTTONDOWN {
                set_cursor(IDC_CROSS);
                return 1;
            }
            if wparam == WM_LBUTTONUP {
                let under_pointer = unsafe { WindowFromPoint(mouse.point) };
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(under_pointer, &mut pid) };
                let root = unsafe { GetAncestor(under_pointer, GA_ROOT) };
                if root != 0
                    && pid != unsafe { GetCurrentProcessId() }
                    && let Ok(mut picked) = PICKED_WINDOW.get_or_init(|| Mutex::new(None)).lock()
                {
                    *picked = Some(root);
                }
                WINDOW_PICK_ACTIVE.store(false, Ordering::Relaxed);
                set_cursor(IDC_ARROW);
                if PICK_STARTED_WITH_BUTTON.swap(false, Ordering::Relaxed) {
                    return unsafe { CallNextHookEx(0, code, wparam, lparam) };
                }
                return 1;
            }
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if SCREENSHOT_CAPTURE.load(Ordering::Relaxed) {
            let expired =
                unsafe { GetTickCount64() } > SCREENSHOT_CAPTURE_UNTIL.load(Ordering::Relaxed);
            if expired || matches!(wparam, WM_LBUTTONUP | WM_RBUTTONUP) {
                SCREENSHOT_CAPTURE.store(false, Ordering::Relaxed);
                clear_intercepted_drag();
            }
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let keyboard_options = KEYBOARD_OPTIONS
            .get_or_init(|| RwLock::new(super::KeyboardRuntimeOptions::default()))
            .read()
            .map(|options| options.clone())
            .unwrap_or_default();
        if keyboard_options.pause_scroll_lock && (unsafe { GetKeyState(0x91) } & 1 != 0) {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        // While a captured gesture is active, secondary buttons and wheel
        // events use the dedicated moving/resizing binding table.
        if let Some(drag) = DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .ok()
            .and_then(|d| d.clone())
        {
            if let Some((input, delta, is_down)) = mouse_input(wparam, mouse.mouse_data) {
                let expected_up = drag_button_up(drag.button);
                if is_down && wparam != expected_up {
                    if input >= 5 && !window_policy(drag.hwnd).allow_wheel {
                        return unsafe { CallNextHookEx(0, code, wparam, lparam) };
                    }
                    let options = MOUSE_OPTIONS
                        .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
                        .read()
                        .map(|options| options.clone())
                        .unwrap_or_default();
                    let context = crate::config::mouse_context_index(
                        0,
                        drag.operation == 1,
                        drag.operation == 2,
                        false,
                        false,
                    );
                    let action = options.bindings[context][input];
                    if action != 0 && is_geometry_action(action) {
                        clear_intercepted_drag();
                        if execute_mouse_action(drag.hwnd, action, delta, &options) {
                            return 1;
                        }
                    } else if action != 0
                        && execute_mouse_action(drag.hwnd, action, delta, &options)
                    {
                        return 1;
                    }
                }
            }
        }
        if let Some(result) = handle_active_drag(wparam, mouse.point, mouse.mouse_data) {
            return result;
        }
        let activated = activation_is_down(HELD_MODIFIERS.load(Ordering::Relaxed));
        if !ENABLED.load(Ordering::Relaxed) || AVOID_ALT_CLICK.load(Ordering::Relaxed) {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let Some((input, delta, is_down)) = mouse_input(wparam, mouse.mouse_data) else {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        };
        if !is_down {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let options = MOUSE_OPTIONS
            .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
            .read()
            .map(|options| options.clone())
            .unwrap_or_default();
        let hotclick = input >= 2 && input <= 4 && options.hotclicks[input - 2];
        let pointer_modifier = modifier_is_pressed(options.alternate_modifier);
        let under_pointer = unsafe { WindowFromPoint(mouse.point) };
        let root = unsafe { GetAncestor(under_pointer, GA_ROOT) };
        let hwnd = if GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_MDI != 0
            && root != 0
            && !window_policy(root).treat_mdi_as_normal
        {
            mdi_target(under_pointer)
        } else {
            root
        };
        if hwnd == 0 {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let title_height = ((40u32.saturating_mul(dpi)) / 96) as i32;
        let visible_top = visible_frame_rect(hwnd)
            .map(|r| r.top)
            .unwrap_or_else(|| rect_top(hwnd));
        let title_hit = mouse.point.y >= visible_top && mouse.point.y <= visible_top + title_height;
        let long_left_pending =
            !activated && input == 0 && title_hit && options.long_left_click_move;
        let left_icon_margin = ((40u32.saturating_mul(dpi)) / 96) as i32;
        let right_buttons_margin = ((150u32.saturating_mul(dpi)) / 96) as i32;
        let restore_click = !activated
            && input == 0
            && title_hit
            && RESTORE_TITLE_CLICK.load(Ordering::Relaxed)
            && unsafe { IsZoomed(hwnd) } != 0
            && {
                let mut bounds = Rect::default();
                (unsafe { GetWindowRect(hwnd, &mut bounds) }) != 0
                    && mouse.point.x >= bounds.left + left_icon_margin
                    && mouse.point.x < bounds.right - right_buttons_margin
            };
        if !activated
            && !hotclick
            && !(title_hit && options.title_without_hotkey)
            && !long_left_pending
            && !restore_click
        {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if !ALLOW_FULLSCREEN.load(Ordering::Relaxed) {
            let mut rect = Rect::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) } != 0
                && let Some(monitor) = monitor_info(mouse.point)
                && rect.left <= monitor.monitor.left
                && rect.top <= monitor.monitor.top
                && rect.right >= monitor.monitor.right
                && rect.bottom >= monitor.monitor.bottom
            {
                return unsafe { CallNextHookEx(0, code, wparam, lparam) };
            }
        }
        let policy = window_policy(hwnd);
        if restore_click {
            if policy.allow_resize {
                unsafe { ShowWindow(hwnd, 9) }; // SW_RESTORE
                return 1;
            }
            // A rule blocked restore: pass the click to the application instead
            // of falling through into an unrelated primary-button gesture.
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if input >= 5 && !policy.allow_wheel {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let context = if title_hit
            && ((activated && options.title_with_hotkey)
                || (!activated && options.title_without_hotkey))
        {
            crate::config::mouse_context_index(0, false, false, true, false)
        } else if activated && pointer_modifier {
            crate::config::mouse_context_index(0, false, false, false, true)
        } else {
            crate::config::mouse_context_index(0, false, false, false, false)
        };
        let mut operation = if long_left_pending {
            DRAG_OP_LONG_MOVE
        } else {
            options.bindings[context][input]
        };
        if DISABLE_MAXIMIZED.load(Ordering::Relaxed)
            && unsafe { IsZoomed(hwnd) } != 0
            && matches!(operation, 1 | 2 | DRAG_OP_LONG_MOVE)
        {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if matches!(operation, 1 | 2) && modifier_is_pressed(options.inversion_modifier) {
            operation = if operation == 1 { 2 } else { 1 };
        }
        if (matches!(operation, 1 | DRAG_OP_LONG_MOVE) && !policy.allow_move)
            || (operation == 2 && !policy.allow_resize)
        {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if activated && !title_hit && options.double_click && input == 0 && operation == 1 {
            let now = unsafe { GetTickCount64() };
            let last = LAST_ALT_CLICK.get_or_init(|| Mutex::new(None));
            let is_double = if let Ok(mut state) = last.lock() {
                let double = state.is_some_and(|(tick, old_hwnd, old_input)| {
                    now.saturating_sub(tick) <= 500 && old_hwnd == hwnd && old_input == input
                });
                *state = if double {
                    None
                } else {
                    Some((now, hwnd, input))
                };
                double
            } else {
                false
            };
            if is_double && policy.allow_resize && execute_mouse_action(hwnd, 7, 0, &options) {
                return 1;
            }
        } else {
            if let Ok(mut last) = LAST_ALT_CLICK.get_or_init(|| Mutex::new(None)).lock() {
                *last = None;
            }
        }
        if operation == 0 {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if operation != 1 && operation != 2 && operation != DRAG_OP_LONG_MOVE {
            if execute_mouse_action(hwnd, operation, delta, &options) {
                return 1;
            }
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if input >= 5 {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        let button = input + 1;
        let mut rect = Rect::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if operation == 1 && GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_SMART_AERO != 0 {
            if let Some((restore, snapped)) = SMART_RESTORE
                .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                .lock()
                .ok()
                .and_then(|mut map| map.remove(&hwnd))
            {
                if rect_near(rect, snapped, 3) {
                    let old_w = (rect.right - rect.left).max(1);
                    let old_h = (rect.bottom - rect.top).max(1);
                    let new_w = restore.right - restore.left;
                    let new_h = restore.bottom - restore.top;
                    let anchor_x = (mouse.point.x - rect.left).clamp(0, old_w) as i64;
                    let anchor_y = (mouse.point.y - rect.top).clamp(0, old_h) as i64;
                    let left = mouse.point.x - (anchor_x * new_w as i64 / old_w as i64) as i32;
                    let top = mouse.point.y - (anchor_y * new_h as i64 / old_h as i64) as i32;
                    rect = Rect {
                        left,
                        top,
                        right: left + new_w,
                        bottom: top + new_h,
                    };
                    set_window_rect(hwnd, rect, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        }
        let visible_for_hit = visible_frame_rect(hwnd).unwrap_or(rect);
        let mut operation = operation;
        let resize_zone = if operation == 1 || operation == DRAG_OP_LONG_MOVE {
            ResizeZone::Move
        } else {
            let Some(zone) = hit_test_resize_zone_xy(
                to_resize_rect(visible_for_hit),
                ResizePoint {
                    x: mouse.point.x,
                    y: mouse.point.y,
                },
                CENTER_ZONE_PERCENT.load(Ordering::Relaxed),
                CENTER_ZONE_PERCENT_Y.load(Ordering::Relaxed),
                CENTER_MODE.load(Ordering::Relaxed),
            ) else {
                return unsafe { CallNextHookEx(0, code, wparam, lparam) };
            };
            zone
        };
        if resize_zone == ResizeZone::Move && operation != DRAG_OP_LONG_MOVE {
            operation = 1;
        }
        if operation == 1 && !policy.allow_move {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if operation == 2 && !policy.allow_resize {
            return unsafe { CallNextHookEx(0, code, wparam, lparam) };
        }
        if matches!(operation, 1 | 2) && restore_if_maximized(hwnd) {
            // The gesture started on a maximized window: continue from its
            // restored rectangle/state instead of moving a WS_MAXIMIZE window
            // with an inconsistent normal placement.
        }
        if operation == 2 && GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_RESIZE_ALL == 0 {
            let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as isize;
            if style & WS_THICKFRAME == 0 || style & WS_MAXIMIZE != 0 {
                return unsafe { CallNextHookEx(0, code, wparam, lparam) };
            }
        }
        let edges = match resize_zone {
            ResizeZone::Edges(edges) => edges,
            ResizeZone::CenterAll { .. } => HORIZONTAL | VERTICAL,
            ResizeZone::Move => 0,
        };
        // Activate the target before capturing the click so the gesture can
        // continue as a drag after the window becomes foreground.
        let held = HELD_MODIFIERS.load(Ordering::Relaxed);
        if AUTOFOCUS.load(Ordering::Relaxed) || held & 0b0011_0000 != 0 {
            bring_window_to_front(hwnd);
        }
        let visible = visible_for_hit;
        let visible_offset = Rect {
            left: visible.left - rect.left,
            top: visible.top - rect.top,
            right: visible.right - rect.right,
            bottom: visible.bottom - rect.bottom,
        };
        // Take one window snapshot for this gesture instead of enumerating all windows
        // for every mouse movement.
        let windows = visible_windows(hwnd);
        // Discard a pending end-of-gesture update before a new gesture starts.
        // Otherwise a delayed worker wake can process the previous drag first.
        *FINAL_DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *AERO_DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        let started_at = unsafe { GetTickCount64() };
        let notify_events =
            NOTIFY_MOVE_EVENTS.load(Ordering::Relaxed) && operation != DRAG_OP_LONG_MOVE;
        if notify_events {
            unsafe { NotifyWinEvent(0x000A, hwnd, 0, 0) };
        }
        *DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(Drag {
            hwnd,
            button,
            operation,
            start: mouse.point,
            started_at,
            long_drag_moved: false,
            long_action_fired: false,
            rect,
            visible_offset,
            edges,
            resize_zone,
            windows,
            allow_snap: policy.allow_snap,
            notify_events,
        });
        if operation != DRAG_OP_LONG_MOVE {
            begin_drag_opacity(
                hwnd,
                if operation == 2 && !options.ghost_resize {
                    100
                } else {
                    options.drag_opacity
                },
            );
            set_drag_cursor(operation, edges);
        }
        MOVE_X.store(mouse.point.x, Ordering::Relaxed);
        MOVE_Y.store(mouse.point.y, Ordering::Relaxed);
        if operation != DRAG_OP_LONG_MOVE {
            wake_move_worker();
        }
        let long_action = if operation == 1 {
            options.long_move_action
        } else {
            options.long_resize_action
        };
        if long_action > 0 && operation != DRAG_OP_LONG_MOVE {
            let delay = options.long_delay_ms;
            let delayed_options = options.clone();
            let token = started_at;
            let _ =
                std::thread::Builder::new()
                    .name("rustsnap-long-drag-free".into())
                    .spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(delay as u64));
                        let target = DRAG.get_or_init(|| Mutex::new(None)).lock().ok().and_then(
                            |mut active| {
                                let drag = active.as_mut()?;
                                if drag.started_at == token
                                    && !drag.long_drag_moved
                                    && !drag.long_action_fired
                                {
                                    drag.long_action_fired = true;
                                    Some(drag.hwnd)
                                } else {
                                    None
                                }
                            },
                        );
                        if let Some(hwnd) = target {
                            let _ = execute_mouse_action(hwnd, long_action, 0, &delayed_options);
                        }
                    });
        }
        if operation == DRAG_OP_LONG_MOVE {
            unsafe { CallNextHookEx(0, code, wparam, lparam) }
        } else {
            1
        }
    }

    fn sync_physical_modifiers() {
        let is_down = |key| unsafe { GetAsyncKeyState(key) } < 0;
        HELD_MODIFIERS.store(
            super::modifier_mask([
                is_down(VK_LMENU as i32),
                is_down(VK_RMENU as i32),
                is_down(VK_LWIN as i32),
                is_down(VK_RWIN as i32),
                is_down(VK_LCONTROL as i32),
                is_down(VK_RCONTROL as i32),
                is_down(VK_LSHIFT as i32),
                is_down(VK_RSHIFT as i32),
            ]),
            Ordering::Relaxed,
        );
    }

    fn bring_window_to_front(hwnd: isize) {
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
        let root = if root == 0 { hwnd } else { root };
        let foreground = unsafe { GetForegroundWindow() };
        let foreground_root = unsafe { GetAncestor(foreground, GA_ROOT) };

        if root != foreground_root {
            let current_thread = unsafe { GetCurrentThreadId() };
            let foreground_thread = if foreground != 0 {
                unsafe { GetWindowThreadProcessId(foreground, std::ptr::null_mut()) }
            } else {
                0
            };
            let target_thread = unsafe { GetWindowThreadProcessId(root, std::ptr::null_mut()) };
            let attached_foreground = current_thread != 0
                && foreground_thread != 0
                && current_thread != foreground_thread
                && unsafe { AttachThreadInput(current_thread, foreground_thread, 1) } != 0;
            let attached_target = current_thread != 0
                && target_thread != 0
                && current_thread != target_thread
                && target_thread != foreground_thread
                && unsafe { AttachThreadInput(current_thread, target_thread, 1) } != 0;
            unsafe {
                BringWindowToTop(root);
                SetForegroundWindow(root);
                SetActiveWindow(root);
                let now_foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
                if now_foreground != root {
                    // Retry while the hook thread shares the foreground input
                    // queue; Windows otherwise may reject foreground requests.
                    SetWindowPos(root, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                    BringWindowToTop(root);
                    SetForegroundWindow(root);
                    SetActiveWindow(root);
                }
            }
            if attached_target {
                unsafe { AttachThreadInput(current_thread, target_thread, 0) };
            }
            if attached_foreground {
                unsafe { AttachThreadInput(current_thread, foreground_thread, 0) };
            }
        }

        if GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_MDI != 0 && hwnd != root {
            let mdi_client = unsafe { GetParent(hwnd) };
            if mdi_client != 0 {
                unsafe { PostMessageW(mdi_client, WM_MDIACTIVATE, hwnd as usize, 0) };
            }
        }
    }

    fn to_resize_rect(rect: Rect) -> ResizeRect {
        ResizeRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    fn from_resize_rect(rect: ResizeRect) -> Rect {
        Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    fn handle_active_drag(message: usize, point: Point, mouse_data: u32) -> Option<isize> {
        let mut guard = DRAG.get_or_init(|| Mutex::new(None)).lock().ok()?;
        let drag = guard.as_ref()?.clone();
        let expected_up = drag_button_up(drag.button);
        let expected_xbutton = (mouse_data >> 16) as u16;
        if message == expected_up
            && (message != WM_XBUTTONUP || expected_xbutton == (drag.button - 3) as u16)
        {
            if drag.operation == DRAG_OP_LONG_MOVE {
                *guard = None;
                return None;
            }
            let elapsed = unsafe { GetTickCount64() }.saturating_sub(drag.started_at);
            let dx = point.x.saturating_sub(drag.start.x).unsigned_abs();
            let dy = point.y.saturating_sub(drag.start.y).unsigned_abs();
            let options = MOUSE_OPTIONS
                .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
                .read()
                .map(|options| options.clone())
                .unwrap_or_default();
            let long_action = if drag.operation == 1 {
                options.long_move_action
            } else {
                options.long_resize_action
            };
            let mut fired_now = false;
            if elapsed >= options.long_delay_ms as u64
                && !drag.long_drag_moved
                && !drag.long_action_fired
                && dx.max(dy) <= options.drag_deadzone as u32
                && long_action > 0
            {
                if let Some(active) = guard.as_mut() {
                    active.long_action_fired = true;
                }
                fired_now = true;
                // Release the DRAG lock before running arbitrary actions.
                drop(guard);
                let _ = execute_mouse_action(drag.hwnd, long_action, 0, &options);
                guard = DRAG.get_or_init(|| Mutex::new(None)).lock().ok()?;
            }
            set_cursor(IDC_ARROW);
            MOVE_X.store(point.x, Ordering::Relaxed);
            MOVE_Y.store(point.y, Ordering::Relaxed);
            if drag.long_action_fired || fired_now {
                *guard = None;
                if drag.notify_events {
                    unsafe { NotifyWinEvent(0x000B, drag.hwnd, 0, 0) };
                }
                *FINAL_DRAG
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
                *AERO_DRAG
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
                restore_drag_opacity(drag.hwnd);
                return Some(1);
            }
            let drag_hwnd = drag.hwnd;
            if drag.notify_events {
                unsafe { NotifyWinEvent(0x000B, drag_hwnd, 0, 0) };
            }
            *FINAL_DRAG
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some((drag, point));
            *guard = None;
            restore_drag_opacity(drag_hwnd);
            wake_move_worker();
            return Some(1);
        }
        if drag.operation == DRAG_OP_LONG_MOVE && message == WM_MOUSEMOVE {
            let elapsed = unsafe { GetTickCount64() }.saturating_sub(drag.started_at);
            let dx = point.x.saturating_sub(drag.start.x).unsigned_abs();
            let dy = point.y.saturating_sub(drag.start.y).unsigned_abs();
            let options = MOUSE_OPTIONS
                .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
                .read()
                .map(|options| options.clone())
                .unwrap_or_default();
            if elapsed < options.long_delay_ms as u64 && dx.max(dy) > options.drag_deadzone as u32 {
                *guard = None;
                return None;
            }
            if elapsed >= options.long_delay_ms as u64 && dx.max(dy) > options.drag_deadzone as u32
            {
                if let Some(active) = guard.as_mut() {
                    active.operation = 1;
                    active.long_drag_moved = true;
                    active.notify_events = NOTIFY_MOVE_EVENTS.load(Ordering::Relaxed);
                    if active.notify_events {
                        unsafe { NotifyWinEvent(0x000A, active.hwnd, 0, 0) };
                    }
                }
                unsafe { PostMessageW(drag.hwnd, WM_CANCELMODE, 0, 0) };
                begin_drag_opacity(drag.hwnd, options.drag_opacity);
                set_drag_cursor(1, 0);
                MOVE_X.store(point.x, Ordering::Relaxed);
                MOVE_Y.store(point.y, Ordering::Relaxed);
                wake_move_worker();
            }
            // Keep WM_MOUSEMOVE flowing so the cursor never freezes during wait.
            return None;
        }
        if matches!(
            message,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        ) {
            let pressed_button = match message {
                WM_LBUTTONDOWN => 1,
                WM_RBUTTONDOWN => 2,
                WM_MBUTTONDOWN => 3,
                _ => 3 + (mouse_data >> 16) as usize,
            };
            if pressed_button != drag.button {
                return Some(1);
            }
            // A new press without the matching release means the previous
            // gesture lost its button-up. Drop the stale capture so the new
            // gesture can start normally.
            if drag.notify_events {
                unsafe { NotifyWinEvent(0x000B, drag.hwnd, 0, 0) };
            }
            *guard = None;
            *FINAL_DRAG
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *AERO_DRAG
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            restore_drag_opacity(drag.hwnd);
            set_cursor(IDC_ARROW);
            return None;
        }
        if message == WM_MOUSEMOVE {
            // Do not infer the held mouse button from GetAsyncKeyState here:
            // low-level hooks run before the input state is reliably reflected
            // there on every Windows path, especially when the down event was
            // intentionally swallowed by this hook.
            set_drag_cursor(drag.operation, drag.edges);
            if let Some(active) = guard.as_mut() {
                let dx = point.x.saturating_sub(active.start.x).unsigned_abs();
                let dy = point.y.saturating_sub(active.start.y).unsigned_abs();
                if dx.max(dy)
                    > MOUSE_OPTIONS
                        .get_or_init(|| RwLock::new(super::MouseRuntimeOptions::default()))
                        .read()
                        .map(|options| options.drag_deadzone as u32)
                        .unwrap_or(5)
                {
                    active.long_drag_moved = true;
                    if let Ok(mut last) = LAST_ALT_CLICK.get_or_init(|| Mutex::new(None)).lock() {
                        *last = None;
                    }
                }
                if active.long_action_fired || !active.long_drag_moved {
                    return None;
                }
            }
            MOVE_X.store(point.x, Ordering::Relaxed);
            MOVE_Y.store(point.y, Ordering::Relaxed);
            wake_move_worker();
            // Let Windows update the physical cursor position. Returning a
            // nonzero hook result here blocks WM_MOUSEMOVE, so subsequent
            // drag samples stop arriving and the pointer appears frozen.
            return None;
        }
        // Swallow unrelated button/wheel events while this drag owns the input.
        Some(1)
    }

    fn set_drag_cursor(operation: u8, edges: u8) {
        if operation == 1 {
            set_cursor(IDC_SIZEALL);
            return;
        }
        let horizontal = edges & (LEFT | RIGHT);
        let vertical = edges & (TOP | BOTTOM);
        let cursor = match (horizontal, vertical) {
            (0, 0) => IDC_ARROW,
            (HORIZONTAL, VERTICAL) => IDC_SIZEALL,
            (HORIZONTAL, 0) => IDC_SIZEWE,
            (0, VERTICAL) => IDC_SIZENS,
            (LEFT, TOP) | (RIGHT, BOTTOM) => IDC_SIZENWSE,
            _ => IDC_SIZENESW,
        };
        set_cursor(cursor);
    }

    fn set_cursor(resource_id: usize) {
        let cursor = unsafe { LoadCursorW(0, resource_id as *const u16) };
        if cursor != 0 {
            unsafe { SetCursor(cursor) };
        }
    }

    fn apply_latest_move() {
        let final_drag = FINAL_DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .ok()
            .and_then(|mut pending| pending.take());
        let is_final = final_drag.is_some();
        let (drag, point) = if let Some(final_drag) = final_drag {
            final_drag
        } else {
            let Some(drag) = DRAG
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|d| d.clone())
            else {
                return;
            };
            (
                drag,
                Point {
                    x: MOVE_X.load(Ordering::Relaxed),
                    y: MOVE_Y.load(Ordering::Relaxed),
                },
            )
        };
        let dx = point.x - drag.start.x;
        let dy = point.y - drag.start.y;
        if !drag.long_drag_moved {
            return;
        }
        if drag.operation == 1 {
            let mut next = Rect {
                left: drag.rect.left + dx,
                top: drag.rect.top + dy,
                right: drag.rect.right + dx,
                bottom: drag.rect.bottom + dy,
            };
            if drag.allow_snap {
                next = snap_move_rect(next, point, &drag.windows, drag.visible_offset);
            }
            let flags = GENERAL_FLAGS.load(Ordering::Relaxed);
            if is_final
                && drag.allow_snap
                && flags & OPT_ZONES != 0
                && unsafe { GetAsyncKeyState(ZONE_ACTIVATION_KEY.load(Ordering::Relaxed) as i32) }
                    < 0
            {
                if let Some(zone) = zone_rect(point) {
                    let style = unsafe { GetWindowLongW(drag.hwnd, GWL_STYLE) } as isize;
                    if flags & OPT_RESIZE_ALL == 0
                        && (style & WS_THICKFRAME == 0 || style & WS_MAXIMIZE != 0)
                    {
                        next = preserve_size_in_zone(drag.rect, zone, point, drag.visible_offset);
                    } else {
                        // Snap the visible DWM frame to the zone. GetWindowRect
                        // includes invisible resize borders, so setting it to
                        // the zone directly leaves a visible seam even at 0 px.
                        next = Rect {
                            left: zone.left - drag.visible_offset.left,
                            top: zone.top - drag.visible_offset.top,
                            right: zone.right - drag.visible_offset.right,
                            bottom: zone.bottom - drag.visible_offset.bottom,
                        };
                    }
                }
            } else if drag.allow_snap && flags & OPT_AERO != 0 {
                {
                    if let Some(mut candidate) = aero_candidate(point) {
                        if flags & OPT_SMART_AERO != 0 {
                            if candidate.edge & LEFT != 0
                                && let Some(split) = smart_split_x(
                                    drag.hwnd,
                                    &drag.windows,
                                    candidate.monitor,
                                    candidate.rect.top,
                                    candidate.rect.bottom,
                                    true,
                                    flags & OPT_SMARTER_AERO != 0,
                                )
                            {
                                candidate.rect.right = clamp_ordered(
                                    split,
                                    candidate.rect.left + 32,
                                    candidate.rect.right,
                                );
                            } else if candidate.edge & RIGHT != 0
                                && let Some(split) = smart_split_x(
                                    drag.hwnd,
                                    &drag.windows,
                                    candidate.monitor,
                                    candidate.rect.top,
                                    candidate.rect.bottom,
                                    false,
                                    flags & OPT_SMARTER_AERO != 0,
                                )
                            {
                                candidate.rect.left = clamp_ordered(
                                    split,
                                    candidate.rect.left,
                                    candidate.rect.right - 32,
                                );
                            }
                            if candidate.edge & TOP != 0
                                && let Some(split) = smart_split_y(
                                    drag.hwnd,
                                    &drag.windows,
                                    candidate.monitor,
                                    candidate.rect.left,
                                    candidate.rect.right,
                                    true,
                                    flags & OPT_SMARTER_AERO != 0,
                                )
                            {
                                candidate.rect.bottom = clamp_ordered(
                                    split,
                                    candidate.rect.top + 32,
                                    candidate.rect.bottom,
                                );
                            } else if candidate.edge & BOTTOM != 0
                                && let Some(split) = smart_split_y(
                                    drag.hwnd,
                                    &drag.windows,
                                    candidate.monitor,
                                    candidate.rect.left,
                                    candidate.rect.right,
                                    false,
                                    flags & OPT_SMARTER_AERO != 0,
                                )
                            {
                                candidate.rect.top = clamp_ordered(
                                    split,
                                    candidate.rect.top,
                                    candidate.rect.bottom - 32,
                                );
                            }
                        }
                        let mut aero = AERO_DRAG
                            .get_or_init(|| Mutex::new(None))
                            .lock()
                            .unwrap_or_else(|error| error.into_inner());
                        let state = match aero.as_mut() {
                            Some(state)
                                if state.hwnd == drag.hwnd
                                    && state.edge == candidate.edge
                                    && state.segment == candidate.segment
                                    && rect_near(state.monitor, candidate.monitor, 0) =>
                            {
                                state
                            }
                            _ => {
                                *aero = Some(AeroDragState {
                                    hwnd: drag.hwnd,
                                    edge: candidate.edge,
                                    segment: candidate.segment,
                                    rect: candidate.rect,
                                    monitor: candidate.monitor,
                                    preview: candidate.preview,
                                });
                                aero.as_mut().expect("Aero drag state was just inserted")
                            }
                        };
                        let can_resize = GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_RESIZE_ALL
                            != 0
                            || window_has_resize_frame(drag.hwnd);
                        if can_resize
                            && state.edge == TOP
                            && AERO_TOP_MAXIMIZE.load(Ordering::Relaxed)
                        {
                            if is_final {
                                unsafe { ShowWindow(drag.hwnd, 3) }; // SW_MAXIMIZE
                                *aero = None;
                                return;
                            }
                            // Non-final events fall through and apply the full
                            // work-area preview rectangle; maximize only on drop.
                        }
                        let snapped_visible = if can_resize {
                            let bounds = to_aero_rect(state.monitor);
                            let target = if AERO_SHIFT_DOUBLE.load(Ordering::Relaxed)
                                && unsafe { GetAsyncKeyState(VK_SHIFT as i32) } < 0
                            {
                                aero::double_from_edge(to_aero_rect(state.rect), bounds)
                            } else {
                                to_aero_rect(state.rect)
                            };
                            from_aero_rect(aero::apply_gap(
                                target,
                                bounds,
                                AERO_GAP.load(Ordering::Relaxed).clamp(-32, 48) as i8,
                            ))
                        } else {
                            preserve_size_in_zone(drag.rect, state.rect, point, drag.visible_offset)
                        };
                        // Aero previews are in visible/DWM coordinates. Convert
                        // to the outer GetWindowRect space only here, otherwise
                        // invisible resize borders create an edge gap and DWM
                        // frame comparisons in SMART_RESTORE fail.
                        let snapped = if can_resize {
                            outer_from_visible(snapped_visible, drag.visible_offset)
                        } else {
                            snapped_visible
                        };
                        if is_final && flags & OPT_SMART_AERO != 0 {
                            if let Ok(mut map) = SMART_RESTORE
                                .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                                .lock()
                            {
                                map.insert(drag.hwnd, (drag.rect, snapped));
                            }
                        }
                        next = snapped;
                    } else {
                        *AERO_DRAG
                            .get_or_init(|| Mutex::new(None))
                            .lock()
                            .unwrap_or_else(|error| error.into_inner()) = None;
                    }
                }
            }
            set_window_rect(drag.hwnd, next, SWP_NOZORDER | SWP_NOACTIVATE);
        } else {
            let start_rect = to_resize_rect(drag.rect);
            let start_cursor = ResizePoint {
                x: drag.start.x,
                y: drag.start.y,
            };
            let current_cursor = ResizePoint {
                x: point.x,
                y: point.y,
            };
            let Some(candidate) =
                calculate_resize(start_rect, start_cursor, current_cursor, drag.resize_zone)
                    .and_then(|candidate| clamp_resize(start_rect, candidate, drag.resize_zone))
            else {
                return;
            };
            let snap_mode = active_snap_mode();
            let screen = monitor_info(point).map(|info| to_resize_rect(info.monitor));
            let windows = drag
                .windows
                .iter()
                .map(|(_, rect)| to_resize_rect(*rect))
                .collect::<Vec<_>>();
            let next = from_resize_rect(snap_resize(
                candidate,
                start_rect,
                drag.resize_zone,
                to_resize_rect(drag.visible_offset),
                screen,
                &windows,
                ResizeSnapSettings {
                    screen_enabled: drag.allow_snap && snap_mode & SNAP_SCREEN != 0,
                    windows_enabled: drag.allow_snap
                        && snap_mode & (SNAP_WINDOWS | SNAP_WINDOWS_INSIDE) != 0,
                    windows_inside: snap_mode & SNAP_WINDOWS_INSIDE != 0,
                    screen_threshold: SCREEN_SNAP_THRESHOLD.load(Ordering::Relaxed) as i32,
                    window_threshold: WINDOW_SNAP_THRESHOLD.load(Ordering::Relaxed) as i32,
                    screen_gap: SCREEN_SNAP_GAP.load(Ordering::Relaxed) as i32,
                    window_gap: WINDOW_SNAP_GAP.load(Ordering::Relaxed) as i32,
                },
            ));
            set_window_rect(drag.hwnd, next, SWP_NOZORDER | SWP_NOACTIVATE);
            let actual = {
                let mut actual = Rect::default();
                if unsafe { GetWindowRect(drag.hwnd, &mut actual) } != 0 {
                    Some(to_resize_rect(actual))
                } else {
                    None
                }
            };
            if let Some(corrected) = correct_actual_resize_rect(
                start_rect,
                to_resize_rect(next),
                drag.resize_zone,
                actual,
            )
            .map(from_resize_rect)
            {
                set_window_rect(drag.hwnd, corrected, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            let flags = GENERAL_FLAGS.load(Ordering::Relaxed);
            if flags & OPT_SMART_AERO != 0 {
                if let Ok(mut map) = SMART_RESTORE
                    .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                    .lock()
                {
                    if let Some((restore, _)) = map.get(&drag.hwnd).copied() {
                        map.insert(drag.hwnd, (restore, next));
                    }
                }
            }
            let smart_resize = drag.allow_snap
                && flags & OPT_SMARTER_AERO != 0
                && flags & OPT_SMART_AERO != 0
                && is_near_monitor_edge(drag.rect);
            if smart_resize {
                resize_smart_aero_neighbors(
                    visible_bounds(drag.rect, drag.visible_offset),
                    visible_bounds(next, drag.visible_offset),
                    &drag.windows,
                );
            }
        }
        if is_final {
            if MAXIMIZE_WHEN_FITTING.load(Ordering::Relaxed) {
                maximize_if_fitting(drag.hwnd);
            }
            *AERO_DRAG
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = None;
        }
    }

    fn maximize_if_fitting(hwnd: isize) {
        let Some(rect) = visible_frame_rect(hwnd) else {
            return;
        };
        let center = Point {
            x: rect.left + (rect.right - rect.left) / 2,
            y: rect.top + (rect.bottom - rect.top) / 2,
        };
        let Some(monitor) = monitor_info(center) else {
            return;
        };
        let work = monitor.work;
        if (rect.left - work.left).abs() <= 8
            && (rect.top - work.top).abs() <= 8
            && (rect.right - work.right).abs() <= 8
            && (rect.bottom - work.bottom).abs() <= 8
            && unsafe { IsZoomed(hwnd) } == 0
        {
            unsafe { ShowWindow(hwnd, 3) }; // SW_MAXIMIZE
        }
    }

    unsafe extern "system" fn collect_window(hwnd: isize, data: isize) -> i32 {
        let context = unsafe { &mut *(data as *mut EnumContext) };
        if hwnd != context.exclude && unsafe { IsWindowVisible(hwnd) } != 0 {
            let mut rect = Rect::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
                unsafe { &mut *context.windows }
                    .push((hwnd, visible_frame_rect(hwnd).unwrap_or(rect)));
            }
        }
        1
    }

    fn visible_windows(exclude: isize) -> Vec<(isize, Rect)> {
        let mut result = Vec::new();
        let mut context = EnumContext {
            windows: &mut result,
            exclude,
        };
        unsafe {
            EnumWindows(
                Some(collect_window),
                (&mut context as *mut EnumContext) as isize,
            );
        }
        result
    }

    fn visible_frame_rect(hwnd: isize) -> Option<Rect> {
        let mut rect = Rect::default();
        let result = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                9, // DWMWA_EXTENDED_FRAME_BOUNDS
                &mut rect as *mut Rect as *mut std::ffi::c_void,
                std::mem::size_of::<Rect>() as u32,
            )
        };
        (result == 0 && rect.right > rect.left && rect.bottom > rect.top).then_some(rect)
    }

    fn set_visible_frame_rect(hwnd: isize, target: Rect) -> bool {
        let mut outer = Rect::default();
        if unsafe { GetWindowRect(hwnd, &mut outer) } == 0 {
            return false;
        }
        let visible = visible_frame_rect(hwnd).unwrap_or(outer);
        let offset = Rect {
            left: visible.left - outer.left,
            top: visible.top - outer.top,
            right: visible.right - outer.right,
            bottom: visible.bottom - outer.bottom,
        };
        let outer_target = Rect {
            left: target.left - offset.left,
            top: target.top - offset.top,
            right: target.right - offset.right,
            bottom: target.bottom - offset.bottom,
        };
        set_window_rect(hwnd, outer_target, SWP_NOZORDER | SWP_NOACTIVATE)
    }

    fn visible_bounds(rect: Rect, offset: Rect) -> Rect {
        Rect {
            left: rect.left + offset.left,
            top: rect.top + offset.top,
            right: rect.right + offset.right,
            bottom: rect.bottom + offset.bottom,
        }
    }

    fn rect_near(a: Rect, b: Rect, tolerance: i32) -> bool {
        (a.left - b.left).abs() <= tolerance
            && (a.top - b.top).abs() <= tolerance
            && (a.right - b.right).abs() <= tolerance
            && (a.bottom - b.bottom).abs() <= tolerance
    }

    fn monitor_info(point: Point) -> Option<MonitorInfo> {
        unsafe {
            let handle = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
            if handle == 0 {
                return None;
            }
            let mut info = MonitorInfo {
                cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(handle, &mut info) != 0 {
                Some(info)
            } else {
                None
            }
        }
    }

    fn monitor_for_rect(rect: Rect) -> Option<MonitorInfo> {
        monitor_info(Point {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        })
    }

    fn aero_candidate(point: Point) -> Option<AeroCandidate> {
        let info = monitor_info(point)?;
        let bounds = info.work;
        let threshold = AERO_THRESHOLD.load(Ordering::Relaxed) as i32;
        if threshold <= 0 {
            return None;
        }
        if AERO_TOP_MAXIMIZE.load(Ordering::Relaxed)
            && (point.y - bounds.top).abs() <= threshold
            && point.x > bounds.left + threshold * 2
            && point.x < bounds.right - threshold * 2
        {
            let preview = aero::full_screen_preview(to_aero_rect(bounds))?;
            return Some(AeroCandidate {
                edge: preview.edge,
                segment: preview.segment,
                rect: from_aero_rect(preview.rect),
                monitor: bounds,
                preview,
            });
        }
        let monitor_id = String::from_utf16_lossy(&info.device)
            .trim_end_matches('\0')
            .to_owned();
        let layouts = AERO_LAYOUTS
            .get_or_init(|| RwLock::new(Vec::new()))
            .read()
            .unwrap_or_else(|error| error.into_inner());
        let default_layout;
        let profile = if let Some(profile) = layouts.iter().find(|p| p.monitor_id == monitor_id) {
            profile
        } else {
            default_layout = AeroMonitorLayout::default_for(monitor_id);
            &default_layout
        };
        let empty_behavior = match AERO_EMPTY_BEHAVIOR.load(Ordering::Relaxed) {
            1 => "WindowsHalf",
            2 => "FullScreen",
            _ => "NoOp",
        };
        let mut preview = aero::compute_initial_rect(
            to_aero_rect(bounds),
            profile,
            aero::Point {
                x: point.x,
                y: point.y,
            },
            threshold,
            empty_behavior,
        )?;
        if empty_behavior == "WindowsHalf" && aero::is_empty_layout(profile) {
            aero::set_empty_split(
                &mut preview,
                to_aero_rect(bounds),
                AERO_HORIZONTAL.load(Ordering::Relaxed),
                AERO_VERTICAL.load(Ordering::Relaxed),
            );
        }
        Some(AeroCandidate {
            edge: preview.edge,
            segment: preview.segment,
            rect: from_aero_rect(preview.rect),
            monitor: bounds,
            preview,
        })
    }

    fn to_aero_rect(rect: Rect) -> aero::Rect {
        aero::Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    fn from_aero_rect(rect: aero::Rect) -> Rect {
        Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    fn handle_aero_adjustment(key: u16) -> bool {
        let packed = AERO_KEYS.load(Ordering::Relaxed);
        let keys = [
            (packed & 0xFFFF) as u16,
            ((packed >> 16) & 0xFFFF) as u16,
            ((packed >> 32) & 0xFFFF) as u16,
            ((packed >> 48) & 0xFFFF) as u16,
        ];
        let Some(direction) = keys.iter().position(|candidate| *candidate == key) else {
            return false;
        };
        let Some(drag) = DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
            .filter(|drag| drag.operation == 1)
            .cloned()
        else {
            return false;
        };
        let mut state_lock = AERO_DRAG
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(state) = state_lock.as_mut().filter(|state| state.hwnd == drag.hwnd) else {
            return false;
        };
        let step = match direction {
            0 => AeroStepKey::A,
            1 => AeroStepKey::D,
            2 => AeroStepKey::W,
            _ => AeroStepKey::S,
        };
        if !aero::step_rect(&mut state.preview, step) {
            return true;
        }
        state.rect = from_aero_rect(state.preview.rect);
        let rect = if GENERAL_FLAGS.load(Ordering::Relaxed) & OPT_RESIZE_ALL != 0
            || window_has_resize_frame(state.hwnd)
        {
            let bounds = to_aero_rect(state.monitor);
            let visible_target = from_aero_rect(aero::apply_gap(
                to_aero_rect(state.rect),
                bounds,
                AERO_GAP.load(Ordering::Relaxed).clamp(-32, 48) as i8,
            ));
            outer_from_visible(visible_target, drag.visible_offset)
        } else {
            let point = Point {
                x: MOVE_X.load(Ordering::Relaxed),
                y: MOVE_Y.load(Ordering::Relaxed),
            };
            preserve_size_in_zone(drag.rect, state.rect, point, drag.visible_offset)
        };
        unsafe {
            SetWindowPos(
                state.hwnd,
                0,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        true
    }

    fn window_has_resize_frame(hwnd: isize) -> bool {
        let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as isize;
        style & WS_THICKFRAME != 0 && style & WS_MAXIMIZE == 0
    }

    fn preserve_size_in_zone(original: Rect, zone: Rect, point: Point, offset: Rect) -> Rect {
        let Some(monitor) = monitor_info(point) else {
            return original;
        };
        let width = original.right - original.left;
        let height = original.bottom - original.top;
        let on_left = point.x < (monitor.work.left + monitor.work.right) / 2;
        let on_top = point.y < (monitor.work.top + monitor.work.bottom) / 2;
        let left = if on_left {
            zone.left - offset.left
        } else {
            zone.right - offset.right - width
        };
        let top = if on_top {
            zone.top - offset.top
        } else {
            zone.bottom - offset.bottom - height
        };
        Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn is_near_monitor_edge(rect: Rect) -> bool {
        let Some(info) = monitor_for_rect(rect) else {
            return false;
        };
        let work = info.work;
        let distance = 10;
        (rect.left - work.left).abs() <= distance
            || (rect.top - work.top).abs() <= distance
            || (work.right - rect.right).abs() <= distance
            || (work.bottom - rect.bottom).abs() <= distance
    }

    fn active_snap_mode() -> u8 {
        if !SNAP_ENABLED.load(Ordering::Relaxed) {
            return 0;
        }
        let shift = HELD_MODIFIERS.load(Ordering::Relaxed) & 0b1100_0000 != 0;
        if SNAP_WITH_SHIFT.load(Ordering::Relaxed) && !shift {
            return 0;
        }
        SNAP_MODE.load(Ordering::Relaxed)
    }

    fn snap_delta(current: i32, target: i32, threshold: i32) -> Option<i32> {
        let delta = target - current;
        (delta.abs() <= threshold).then_some(delta)
    }

    fn translate_rect(rect: &mut Rect, dx: i32, dy: i32) {
        rect.left += dx;
        rect.right += dx;
        rect.top += dy;
        rect.bottom += dy;
    }

    fn snap_move_rect(
        mut rect: Rect,
        point: Point,
        windows: &[(isize, Rect)],
        offset: Rect,
    ) -> Rect {
        let mode = active_snap_mode();
        if mode == 0 {
            return rect;
        }
        let screen_threshold = SCREEN_SNAP_THRESHOLD.load(Ordering::Relaxed) as i32;
        let window_threshold = WINDOW_SNAP_THRESHOLD.load(Ordering::Relaxed) as i32;
        let screen_gap = SCREEN_SNAP_GAP.load(Ordering::Relaxed) as i32;
        let window_gap = WINDOW_SNAP_GAP.load(Ordering::Relaxed) as i32;
        let mut visible = visible_bounds(rect, offset);
        if mode & SNAP_SCREEN != 0 {
            if let Some(info) = monitor_info(point) {
                let area = info.monitor;
                if let Some(delta) =
                    snap_delta(visible.left, area.left + screen_gap, screen_threshold)
                {
                    translate_rect(&mut rect, delta, 0);
                }
                visible = visible_bounds(rect, offset);
                if let Some(delta) =
                    snap_delta(visible.top, area.top + screen_gap, screen_threshold)
                {
                    translate_rect(&mut rect, 0, delta);
                }
                visible = visible_bounds(rect, offset);
                if let Some(delta) =
                    snap_delta(visible.right, area.right - screen_gap, screen_threshold)
                {
                    translate_rect(&mut rect, delta, 0);
                }
                visible = visible_bounds(rect, offset);
                if let Some(delta) =
                    snap_delta(visible.bottom, area.bottom - screen_gap, screen_threshold)
                {
                    translate_rect(&mut rect, 0, delta);
                }
            }
        }
        if mode & (SNAP_WINDOWS | SNAP_WINDOWS_INSIDE) != 0 {
            let snap_inside = mode & SNAP_WINDOWS_INSIDE != 0;
            for (_, target) in windows.iter().copied() {
                visible = visible_bounds(rect, offset);
                if visible.bottom < target.top || visible.top > target.bottom {
                    continue;
                }
                let left_target = if snap_inside {
                    target.left + window_gap
                } else {
                    target.right + window_gap
                };
                if let Some(delta) = snap_delta(visible.left, left_target, window_threshold) {
                    translate_rect(&mut rect, delta, 0);
                }
                visible = visible_bounds(rect, offset);
                let right_target = if snap_inside {
                    target.right - window_gap
                } else {
                    target.left - window_gap
                };
                if let Some(delta) = snap_delta(visible.right, right_target, window_threshold) {
                    translate_rect(&mut rect, delta, 0);
                }
            }
            for (_, target) in windows.iter().copied() {
                visible = visible_bounds(rect, offset);
                if visible.right < target.left || visible.left > target.right {
                    continue;
                }
                let top_target = if snap_inside {
                    target.top + window_gap
                } else {
                    target.bottom + window_gap
                };
                if let Some(delta) = snap_delta(visible.top, top_target, window_threshold) {
                    translate_rect(&mut rect, 0, delta);
                }
                visible = visible_bounds(rect, offset);
                let bottom_target = if snap_inside {
                    target.bottom - window_gap
                } else {
                    target.top - window_gap
                };
                if let Some(delta) = snap_delta(visible.bottom, bottom_target, window_threshold) {
                    translate_rect(&mut rect, 0, delta);
                }
            }
        }
        rect
    }

    fn known_rustsnap_snap(hwnd: isize, rect: Rect) -> bool {
        let entry = SMART_RESTORE
            .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
            .lock()
            .ok()
            .and_then(|map| map.get(&hwnd).copied())
            .map(|(_, snapped)| snapped);
        let Some(snapped) = entry else {
            return false;
        };
        let Some(current_outer) = window_rect(hwnd) else {
            return false;
        };
        let current_visible = visible_frame_rect(hwnd).unwrap_or(current_outer);
        let offset = Rect {
            left: current_visible.left - current_outer.left,
            top: current_visible.top - current_outer.top,
            right: current_visible.right - current_outer.right,
            bottom: current_visible.bottom - current_outer.bottom,
        };
        // SMART_RESTORE stores outer rectangles. Compare the stored snapped
        // target in DWM-visible coordinates with the visible snapshot.
        rect_near(rect, visible_bounds(snapped, offset), 3)
    }

    fn smart_split_x(
        moving: isize,
        windows: &[(isize, Rect)],
        monitor: Rect,
        top: i32,
        bottom: i32,
        target_left: bool,
        smarter: bool,
    ) -> Option<i32> {
        let range = (monitor.right - monitor.left) / 5;
        windows
            .iter()
            .filter(|(hwnd, rect)| {
                if *hwnd == moving
                    || rect.bottom.min(bottom) - rect.top.max(top) < (bottom - top) / 3
                {
                    return false;
                }
                let edge = if target_left {
                    (rect.right - monitor.right).abs() <= 12
                } else {
                    (rect.left - monitor.left).abs() <= 12
                };
                let inside = if target_left {
                    rect.left > monitor.left + range && rect.left < monitor.right - range
                } else {
                    rect.right > monitor.left + range && rect.right < monitor.right - range
                };
                edge && inside && (smarter || known_rustsnap_snap(*hwnd, *rect))
            })
            .map(|(_, rect)| if target_left { rect.left } else { rect.right })
            .min_by_key(|split| (*split - (monitor.left + monitor.right) / 2).abs())
    }

    fn smart_split_y(
        moving: isize,
        windows: &[(isize, Rect)],
        monitor: Rect,
        left: i32,
        right: i32,
        target_top: bool,
        smarter: bool,
    ) -> Option<i32> {
        let range = (monitor.bottom - monitor.top) / 5;
        windows
            .iter()
            .filter(|(hwnd, rect)| {
                if *hwnd == moving
                    || rect.right.min(right) - rect.left.max(left) < (right - left) / 3
                {
                    return false;
                }
                let edge = if target_top {
                    (rect.bottom - monitor.bottom).abs() <= 12
                } else {
                    (rect.top - monitor.top).abs() <= 12
                };
                let inside = if target_top {
                    rect.top > monitor.top + range && rect.top < monitor.bottom - range
                } else {
                    rect.bottom > monitor.top + range && rect.bottom < monitor.bottom - range
                };
                edge && inside && (smarter || known_rustsnap_snap(*hwnd, *rect))
            })
            .map(|(_, rect)| if target_top { rect.top } else { rect.bottom })
            .min_by_key(|split| (*split - (monitor.top + monitor.bottom) / 2).abs())
    }

    fn zone_rect(point: Point) -> Option<Rect> {
        let info = monitor_info(point)?;
        let r = info.work;
        let monitor_id = String::from_utf16_lossy(&info.device)
            .trim_end_matches('\0')
            .to_owned();
        let overrides = ZONE_LAYOUT_OVERRIDES
            .get_or_init(|| RwLock::new(Vec::new()))
            .read()
            .ok()?;
        let override_profile = overrides.iter().find(|p| p.monitor_id == monitor_id);
        let layouts = ZONE_LAYOUTS
            .get_or_init(|| RwLock::new(Vec::new()))
            .read()
            .ok()?;
        let default_layout;
        let profile = if let Some(profile) =
            override_profile.or_else(|| layouts.iter().find(|p| p.monitor_id == monitor_id))
        {
            profile
        } else {
            default_layout = ZoneMonitorLayout::default_for(monitor_id);
            &default_layout
        };
        let columns = profile.columns.clamp(1, 3) as usize;
        let rows = profile.rows.clamp(1, 3) as usize;
        let mut xs = vec![r.left];
        if columns > 1 {
            xs.push(r.left + (r.right - r.left) * profile.split_x[0] as i32 / 100);
        }
        if columns > 2 {
            xs.push(r.left + (r.right - r.left) * profile.split_x[1] as i32 / 100);
        }
        xs.push(r.right);
        let mut ys = vec![r.top];
        if rows > 1 {
            ys.push(r.top + (r.bottom - r.top) * profile.split_y[0] as i32 / 100);
        }
        if rows > 2 {
            ys.push(r.top + (r.bottom - r.top) * profile.split_y[1] as i32 / 100);
        }
        ys.push(r.bottom);
        let x = point.x.clamp(r.left, r.right - 1);
        let y = point.y.clamp(r.top, r.bottom - 1);
        let column = xs
            .windows(2)
            .position(|pair| x < pair[1])
            .unwrap_or(columns - 1);
        let row = ys
            .windows(2)
            .position(|pair| y < pair[1])
            .unwrap_or(rows - 1);
        let gap = ZONE_GAP.load(Ordering::Relaxed) as i32;
        Some(Rect {
            left: xs[column] + if column == 0 { 0 } else { gap / 2 },
            top: ys[row] + if row == 0 { 0 } else { gap / 2 },
            right: xs[column + 1] - if column + 1 == columns { 0 } else { gap / 2 },
            bottom: ys[row + 1] - if row + 1 == rows { 0 } else { gap / 2 },
        })
    }

    fn resize_smart_aero_neighbors(old: Rect, new: Rect, windows: &[(isize, Rect)]) {
        for (other, visible_rect) in windows.iter().copied() {
            if other == 0 || is_own_process(other) {
                continue;
            }
            let policy = window_policy(other);
            if !policy.allow_resize || !policy.allow_snap {
                continue;
            }
            let mut outer_rect = Rect::default();
            if unsafe { GetWindowRect(other, &mut outer_rect) } == 0 {
                continue;
            }
            // DWM borders are measured against the neighbor's *current* outer
            // rectangle. Using the gesture-start snapshot here made the offset
            // wrong after the first tick and moved the neighbor cumulatively
            // away from its intended boundary.
            let current_visible = visible_frame_rect(other).unwrap_or(outer_rect);
            let offset = Rect {
                left: current_visible.left - outer_rect.left,
                top: current_visible.top - outer_rect.top,
                right: current_visible.right - outer_rect.right,
                bottom: current_visible.bottom - outer_rect.bottom,
            };
            let rect = visible_rect;
            let overlap_y =
                rect.bottom.min(old.bottom).min(new.bottom) - rect.top.max(old.top).max(new.top);
            let overlap_x =
                rect.right.min(old.right).min(new.right) - rect.left.max(old.left).max(new.left);
            let mut adjusted = None;
            if overlap_y > 20 && (rect.right - old.left).abs() <= 4 && new.left != old.left {
                adjusted = Some(Rect {
                    right: new.left,
                    ..rect
                });
            } else if overlap_y > 20 && (rect.left - old.right).abs() <= 4 && new.right != old.right
            {
                adjusted = Some(Rect {
                    left: new.right,
                    ..rect
                });
            } else if overlap_x > 20 && (rect.bottom - old.top).abs() <= 4 && new.top != old.top {
                adjusted = Some(Rect {
                    bottom: new.top,
                    ..rect
                });
            } else if overlap_x > 20
                && (rect.top - old.bottom).abs() <= 4
                && new.bottom != old.bottom
            {
                adjusted = Some(Rect {
                    top: new.bottom,
                    ..rect
                });
            }
            if let Some(next) = adjusted {
                if next.right - next.left >= 80 && next.bottom - next.top >= 60 {
                    let outer = Rect {
                        left: next.left - offset.left,
                        top: next.top - offset.top,
                        right: next.right - offset.right,
                        bottom: next.bottom - offset.bottom,
                    };
                    set_window_rect(other, outer, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        }
    }

    #[cfg(test)]
    mod v160_geometry_tests {
        use super::*;

        fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
            Rect {
                left,
                top,
                right,
                bottom,
            }
        }

        #[test]
        fn side_snap_translates_and_extend_snap_stretches() {
            let area = r(0, 0, 1000, 800);
            let window = r(100, 120, 500, 420); // 400x300, closest side = top
            assert_eq!(snap_side_rect(window, area, 0, false), r(0, 120, 400, 420));
            assert_eq!(snap_side_rect(window, area, 0, true), r(0, 120, 500, 420));
            assert_eq!(
                snap_side_rect(window, area, 1, false),
                r(600, 120, 1000, 420)
            );
            assert_eq!(
                snap_side_rect(window, area, 1, true),
                r(100, 120, 1000, 420)
            );
            assert_eq!(snap_side_rect(window, area, 2, false), r(100, 0, 500, 300));
            assert_eq!(snap_side_rect(window, area, 2, true), r(100, 0, 500, 420));
            assert_eq!(
                snap_side_rect(window, area, 3, false),
                r(100, 500, 500, 800)
            );
            assert_eq!(snap_side_rect(window, area, 3, true), r(100, 120, 500, 800));
        }

        #[test]
        fn clamp_ordered_never_panics_for_inverted_bounds() {
            assert_eq!(clamp_ordered(50, 0, 100), 50);
            assert_eq!(clamp_ordered(200, 0, 100), 100);
            assert_eq!(clamp_ordered(50, 100, 20), 20);
            assert_eq!(clamp_ordered(0, 100, 20), 20);
        }
    }

    fn mdi_target(hwnd: isize) -> isize {
        if hwnd == 0 {
            return 0;
        }
        let mut current = hwnd;
        let mut candidate = hwnd;
        for _ in 0..16 {
            if current == 0 {
                break;
            }
            let mut name = [0u16; 64];
            let count = unsafe { GetClassNameW(current, name.as_mut_ptr(), name.len() as i32) };
            if count > 0 && String::from_utf16_lossy(&name[..count as usize]) == "MDIClient" {
                return candidate;
            }
            candidate = current;
            current = unsafe { GetParent(current) };
        }
        unsafe { GetAncestor(hwnd, GA_ROOT) }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::TrayEvent;
    use std::sync::mpsc::{self, Receiver};
    pub fn start() {}
    pub fn monitors() -> Vec<super::MonitorDescriptor> {
        Vec::new()
    }
    pub fn set_enabled(_: bool) {}
    pub fn set_autofocus(_: bool) {}
    pub fn set_activation_keys(_: [bool; 8], _: bool) {}
    pub fn set_keyboard_options(_: super::KeyboardRuntimeOptions) {}
    pub fn begin_hotkey_capture() {}
    pub fn cancel_hotkey_capture() {}
    pub fn take_hotkey_capture() -> Option<(u16, u8)> {
        None
    }
    pub fn set_mouse_options(_: super::MouseRuntimeOptions) {}
    pub fn set_window_rules(_: ListMode, _: &[WindowRule]) {}
    pub fn begin_window_pick() {}
    pub fn cancel_window_pick() {}
    pub fn take_picked_window() -> Option<isize> {
        None
    }
    pub fn window_picker_active() -> bool {
        false
    }
    pub fn reset_zone_layout_overrides() {}
    pub fn set_tray_visible(_: bool) {}
    pub fn set_tray_enabled(_: bool) {}
    pub fn tray_double_click_delay() -> std::time::Duration {
        std::time::Duration::from_millis(500)
    }
    pub fn set_general_options(_: super::GeneralOptions) {}
    pub fn restart_hooks() {}
    pub fn topmost_window_count() -> usize {
        0
    }
    pub fn is_elevated() -> bool {
        false
    }
    pub fn start_tray(_: bool, _: bool) -> Receiver<TrayEvent> {
        mpsc::channel().1
    }
    pub fn configure_autostart(_: bool, _: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn restart_elevated() -> Result<(), String> {
        Err("Повышение прав доступно только в Windows".into())
    }
    pub fn status() -> String {
        "ГЛОБАЛЬНЫЙ ХУК: ДОСТУПЕН ТОЛЬКО В WINDOWS".into()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TrayEvent {
    LeftClick,
    DoubleClick,
    ContextMenu { x: i32, y: i32, work_area: [i32; 4] },
}

#[cfg(target_os = "windows")]
mod win_features {
    use super::TrayEvent;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegSetValueExW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW, ShellExecuteW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW,
        IDI_APPLICATION, LoadIconW, PostMessageW, RegisterClassW, TranslateMessage, WM_APP,
        WM_CLOSE, WM_DESTROY, WNDCLASSW, WS_POPUP,
    };

    const TRAY_CALLBACK: u32 = WM_APP + 1;
    const TRAY_SET_VISIBLE: u32 = WM_APP + 2;
    const TRAY_SET_ENABLED: u32 = WM_APP + 3;
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    static TRAY_EVENTS: OnceLock<Sender<TrayEvent>> = OnceLock::new();
    static TRAY_HOST: AtomicIsize = AtomicIsize::new(0);
    static TRAY_ICON_VISIBLE: AtomicBool = AtomicBool::new(false);
    static TRAY_ENABLED: AtomicBool = AtomicBool::new(true);

    pub fn set_tray_visible(visible: bool) {
        let host = TRAY_HOST.load(Ordering::Relaxed) as HWND;
        if !host.is_null() {
            unsafe {
                PostMessageW(host, TRAY_SET_VISIBLE, usize::from(visible), 0);
            }
        }
    }

    pub fn set_tray_enabled(enabled: bool) {
        TRAY_ENABLED.store(enabled, Ordering::Relaxed);
        let host = TRAY_HOST.load(Ordering::Relaxed) as HWND;
        if !host.is_null() {
            unsafe {
                PostMessageW(host, TRAY_SET_ENABLED, usize::from(enabled), 0);
            }
        }
    }

    pub fn tray_double_click_delay() -> std::time::Duration {
        std::time::Duration::from_millis(unsafe { GetDoubleClickTime() }.max(1) as u64)
    }

    pub fn start_tray(initial_visible: bool, initial_enabled: bool) -> Receiver<TrayEvent> {
        let (sender, receiver) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        TRAY_ENABLED.store(initial_enabled, Ordering::Relaxed);
        let _ = TRAY_EVENTS.set(sender);
        let _ = std::thread::Builder::new()
            .name("rustsnap-tray".into())
            .spawn(move || tray_thread(initial_visible, ready_tx));
        let _ = ready_rx.recv_timeout(std::time::Duration::from_secs(2));
        receiver
    }

    pub fn configure_autostart(enabled: bool, elevated: bool) -> Result<(), String> {
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        let subkey: Vec<u16> = RUN_KEY.encode_utf16().chain(Some(0)).collect();
        let name: Vec<u16> = "RUSTSNAP".encode_utf16().chain(Some(0)).collect();
        let mut key: HKEY = null_mut();
        let result = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                null(),
                &mut key,
                null_mut(),
            )
        };
        if result != 0 {
            return Err(format!(
                "Не удалось открыть ключ автозапуска Windows ({result})"
            ));
        }
        let result = if enabled {
            let args = if elevated {
                " --elevated-startup --autostart"
            } else {
                " --autostart"
            };
            let value: Vec<u16> = format!("\"{}\"{}", path.display(), args)
                .encode_utf16()
                .chain(Some(0))
                .collect();
            unsafe {
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            }
        } else {
            unsafe { RegDeleteValueW(key, name.as_ptr()) }
        };
        unsafe {
            RegCloseKey(key);
        }
        if result != 0 && (enabled || result != 2) {
            return Err(format!("Не удалось обновить автозапуск Windows ({result})"));
        }
        Ok(())
    }

    pub fn restart_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let verb: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut args = String::from("--elevated-child");
        if std::env::args().any(|arg| arg == "--autostart") {
            args.push_str(" --autostart");
        }
        let args: Vec<u16> = args.encode_utf16().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                args.as_ptr(),
                null(),
                1,
            )
        };
        if result as isize <= 32 {
            return Err(format!(
                "Windows не запустила приложение с повышенными правами (код {})",
                result as isize
            ));
        }
        std::process::exit(0)
    }

    fn tray_thread(initial_visible: bool, ready: mpsc::SyncSender<()>) {
        let class: Vec<u16> = "RUSTSNAP_TRAY_WINDOW"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let title: Vec<u16> = "RUSTSNAP tray host".encode_utf16().chain(Some(0)).collect();
        unsafe {
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_proc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                (-3isize) as HWND,
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                let _ = ready.send(());
                return;
            }
            TRAY_HOST.store(hwnd as isize, Ordering::Relaxed);
            if initial_visible {
                add_icon(hwnd);
                TRAY_ICON_VISIBLE.store(true, Ordering::Relaxed);
            }
            let _ = ready.send(());
            let mut msg = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe fn tray_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW::default();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY_CALLBACK;
        let instance = GetModuleHandleW(null());
        let resource_id = if TRAY_ENABLED.load(Ordering::Relaxed) {
            1
        } else {
            2
        };
        let embedded = LoadIconW(instance, resource_id as *const u16);
        data.hIcon = if embedded.is_null() {
            let active = LoadIconW(instance, 1 as *const u16);
            if active.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                active
            }
        } else {
            embedded
        };
        let tip: Vec<u16> = "Rust Snap".encode_utf16().chain(Some(0)).collect();
        let n = tip.len().min(data.szTip.len());
        data.szTip[..n].copy_from_slice(&tip[..n]);
        data
    }

    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe fn add_icon(hwnd: HWND) {
        let data = tray_icon_data(hwnd);
        Shell_NotifyIconW(NIM_ADD, &data);
    }

    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe fn update_icon(hwnd: HWND) {
        if !TRAY_ICON_VISIBLE.load(Ordering::Relaxed) {
            return;
        }
        let data = tray_icon_data(hwnd);
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }

    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe fn delete_icon(hwnd: HWND) {
        let mut data = NOTIFYICONDATAW::default();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &data);
    }

    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn tray_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> isize {
        match message {
            TRAY_SET_VISIBLE => {
                let visible = wparam != 0;
                let was_visible = TRAY_ICON_VISIBLE.swap(visible, Ordering::Relaxed);
                if visible && !was_visible {
                    add_icon(hwnd);
                } else if !visible && was_visible {
                    delete_icon(hwnd);
                }
                0
            }
            TRAY_SET_ENABLED => {
                TRAY_ENABLED.store(wparam != 0, Ordering::Relaxed);
                update_icon(hwnd);
                0
            }
            TRAY_CALLBACK => {
                let event = lparam as u32 & 0xffff;
                if let Some(tx) = TRAY_EVENTS.get() {
                    match event {
                        0x0202 => {
                            let _ = tx.send(TrayEvent::LeftClick);
                        }
                        0x0203 => {
                            let _ = tx.send(TrayEvent::DoubleClick);
                        }
                        0x0205 => {
                            let mut point = POINT::default();
                            GetCursorPos(&mut point);
                            let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
                            let mut info = MONITORINFO {
                                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                                ..Default::default()
                            };
                            let work_area =
                                if !monitor.is_null() && GetMonitorInfoW(monitor, &mut info) != 0 {
                                    [
                                        info.rcWork.left,
                                        info.rcWork.top,
                                        info.rcWork.right,
                                        info.rcWork.bottom,
                                    ]
                                } else {
                                    [0, 0, 1920, 1080]
                                };
                            let _ = tx.send(TrayEvent::ContextMenu {
                                x: point.x,
                                y: point.y,
                                work_area,
                            });
                        }
                        _ => {}
                    }
                }
                0
            }
            WM_CLOSE => {
                delete_icon(hwnd);
                TRAY_HOST.store(0, Ordering::Relaxed);
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

pub use imp::{
    begin_hotkey_capture, begin_window_pick, cancel_hotkey_capture, is_elevated, monitors,
    reset_zone_layout_overrides, restart_hooks, set_activation_keys, set_autofocus, set_enabled,
    set_general_options, set_keyboard_options, set_mouse_options, set_window_rules, start, status,
    take_hotkey_capture, take_picked_window, topmost_window_count, window_picker_active,
};
#[cfg(not(target_os = "windows"))]
pub use imp::{
    configure_autostart, restart_elevated, set_tray_enabled, set_tray_visible, start_tray,
    tray_double_click_delay,
};
#[cfg(target_os = "windows")]
pub use win_features::{
    configure_autostart, restart_elevated, set_tray_enabled, set_tray_visible, start_tray,
    tray_double_click_delay,
};
