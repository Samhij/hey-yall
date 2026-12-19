//! Large portrait of Miss Minutes.
//!
//! The proportions follow the TVA cartoon: a thick orange case, an ivory dial,
//! twelve ticks, black hands on a center pin, and a 1950s face — wide eyes
//! with lids and outer lashes, thin brows, and a small smile. Terminal cells
//! are about twice as tall as they are wide, so the circle is stretched on X.

use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};

/// Columns per row-unit. Matches a typical monospace cell.
const ASPECT: f32 = 2.05;

const INK: Color = Color::Rgb(42, 24, 16);
const CASE: Color = Color::Rgb(240, 132, 16);
const CASE_HI: Color = Color::Rgb(255, 198, 96);
const CASE_LO: Color = Color::Rgb(176, 72, 8);
const DIAL: Color = Color::Rgb(255, 236, 198);
const DIAL_SHADE: Color = Color::Rgb(236, 204, 146);
const LINE: Color = Color::Rgb(32, 16, 10);
const EYE: Color = Color::Rgb(255, 250, 242);
const LID: Color = Color::Rgb(92, 42, 18);
const SECOND: Color = Color::Rgb(168, 52, 28);
const MOUTH_IN: Color = Color::Rgb(120, 48, 42);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pose {
    Idle,
    Thinking,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Pix {
    ch: char,
    fg: Color,
    bg: Color,
}

impl Pix {
    fn solid(color: Color) -> Self {
        Self {
            ch: ' ',
            fg: color,
            bg: color,
        }
    }
}

/// Outer width of the portrait column, including its border. Zero hides it.
pub(crate) fn panel_width(body_width: u16, body_height: u16) -> u16 {
    let inner_h = body_height.saturating_sub(2);
    if inner_h < 22 || body_width < 108 {
        return 0;
    }
    let radius = inner_h as f32 / 2.0 - 1.0;
    if radius < 10.0 {
        return 0;
    }
    let ideal = (radius * ASPECT * 2.0).ceil() as u16 + 4;
    let max = body_width * 46 / 100;
    let room = body_width.saturating_sub(40);
    let width = ideal.min(max).min(room);
    if width < 40 {
        0
    } else {
        width
    }
}

pub(crate) fn render(pose: Pose, millis: i64, width: u16, height: u16) -> Vec<Line<'static>> {
    let width = width as usize;
    let height = height as usize;
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let grid = paint(pose, millis, width, height);
    grid.into_iter().map(line_from_row).collect()
}

fn line_from_row(row: Vec<Pix>) -> Line<'static> {
    let mut spans = Vec::new();
    let mut iter = row.into_iter();
    let Some(mut current) = iter.next() else {
        return Line::default();
    };
    let mut run = String::from(current.ch);
    for pix in iter {
        if pix.fg == current.fg && pix.bg == current.bg {
            run.push(pix.ch);
            continue;
        }
        spans.push(span(current, run));
        current = pix;
        run = String::from(current.ch);
    }
    spans.push(span(current, run));
    Line::from(spans)
}

fn span(pix: Pix, text: String) -> Span<'static> {
    Span::styled(text, Style::default().fg(pix.fg).bg(pix.bg))
}

fn paint(pose: Pose, millis: i64, width: usize, height: usize) -> Vec<Vec<Pix>> {
    let radius = circle_radius(width, height);
    let origin_x = (width as f32 - 1.0) / 2.0;
    let origin_y = (height as f32 - 1.0) / 2.0;
    let scene = Scene {
        pose,
        millis,
        radius,
    };
    (0..height)
        .map(|row| {
            (0..width)
                .map(|col| cell(col, row, origin_x, origin_y, &scene))
                .collect()
        })
        .collect()
}

fn circle_radius(width: usize, height: usize) -> f32 {
    let from_h = height as f32 / 2.0 - 0.6;
    let from_w = width as f32 / (2.0 * ASPECT) - 0.6;
    from_h.min(from_w).max(0.0)
}

struct Scene {
    pose: Pose,
    millis: i64,
    radius: f32,
}

fn cell(col: usize, row: usize, origin_x: f32, origin_y: f32, scene: &Scene) -> Pix {
    let samples = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    let colors = samples.map(|(sx, sy)| {
        let x = (col as f32 + sx - origin_x) / ASPECT;
        let y = row as f32 + sy - origin_y;
        disk_color(x, y, scene.radius)
    });
    let mut pix = mix(colors);

    let x = (col as f32 + 0.5 - origin_x) / ASPECT;
    let y = row as f32 + 0.5 - origin_y;
    if let Some(detail) = detail(x, y, scene) {
        pix = detail;
    }
    pix
}

fn disk_color(x: f32, y: f32, radius: f32) -> Color {
    let dist = (x * x + y * y).sqrt();
    let case_r = radius;
    let dial_r = radius * 0.80;
    if dist > case_r {
        return INK;
    }
    if dist > dial_r {
        let along = (dist - dial_r) / (case_r - dial_r).max(0.001);
        if along > 0.42 && x < -0.15 * radius && y < -0.12 * radius {
            CASE_HI
        } else if along > 0.38 && x > 0.2 * radius && y > 0.16 * radius {
            CASE_LO
        } else {
            CASE
        }
    } else if (dial_r - dist) < radius * 0.028 {
        CASE_LO
    } else if dist > dial_r * 0.86 && x > dial_r * 0.15 && y > dial_r * 0.15 {
        DIAL_SHADE
    } else {
        DIAL
    }
}

/// Foreground is the block glyph's ink. Background shows through the empty part.
fn mix(samples: [Color; 4]) -> Pix {
    let [tl, tr, bl, br] = samples;
    if tl == tr && tr == bl && bl == br {
        return Pix::solid(tl);
    }
    if tl == tr && bl == br && tl != bl {
        return Pix {
            ch: '▀',
            fg: tl,
            bg: bl,
        };
    }
    if tl == bl && tr == br && tl != tr {
        return Pix {
            ch: '▌',
            fg: tl,
            bg: tr,
        };
    }
    let majority = majority(samples);
    let singles = [(tl, '▘'), (tr, '▝'), (bl, '▖'), (br, '▗')];
    for (color, ch) in singles {
        if color != majority && samples.iter().filter(|sample| **sample == color).count() == 1 {
            return Pix {
                ch,
                fg: color,
                bg: majority,
            };
        }
    }
    Pix::solid(majority)
}

fn majority(samples: [Color; 4]) -> Color {
    let mut best = samples[0];
    let mut best_n = 0;
    for color in samples {
        let n = samples.iter().filter(|sample| **sample == color).count();
        if n > best_n {
            best = color;
            best_n = n;
        }
    }
    best
}

fn detail(x: f32, y: f32, scene: &Scene) -> Option<Pix> {
    let r = scene.radius * 0.80;
    if r < 4.0 {
        return None;
    }
    if let Some(pix) = eye(x, y, scene, r) {
        return Some(pix);
    }
    if let Some(pix) = brow(x, y, scene, r) {
        return Some(pix);
    }
    if let Some(pix) = hands(x, y, scene, r) {
        return Some(pix);
    }
    if let Some(pix) = mouth(x, y, scene, r) {
        return Some(pix);
    }
    if on_tick(x, y, r) {
        return Some(Pix::solid(LINE));
    }
    None
}

fn eye(x: f32, y: f32, scene: &Scene, r: f32) -> Option<Pix> {
    for side in [-1.0_f32, 1.0] {
        if let Some(pix) = one_eye(x, y, scene, r, side) {
            return Some(pix);
        }
    }
    None
}

fn one_eye(x: f32, y: f32, scene: &Scene, r: f32, side: f32) -> Option<Pix> {
    let cx = side * 0.30 * r;
    let cy = -0.34 * r;
    let rx = 0.20 * r;
    let ry = 0.155 * r;
    let ex = (x - cx) / rx;
    let ey = (y - cy) / ry;
    let blink = blink_amount(scene);

    if blink > 0.9 {
        let curve = cy + ry * 0.15 * ex * ex;
        if ex.abs() <= 1.05 && (y - curve).abs() <= 0.34 {
            return Some(Pix::solid(LID));
        }
        return lash(x, y, cx, cy, rx, ry, side);
    }

    let lid_line = -0.28 + blink * 0.95 + 0.18 * ex * ex;
    if ex * ex + ey * ey <= 1.0 {
        if ey < lid_line || ey > 0.86 {
            return Some(Pix::solid(LID));
        }
        let (gx, gy) = gaze(scene, r, side);
        let px = cx + gx;
        let py = cy + gy;
        let pr = 0.085 * r;
        let dx = x - px;
        let dy = y - py;
        if dx * dx + dy * dy <= pr * pr {
            let catch_x = px - pr * 0.38;
            let catch_y = py - pr * 0.42;
            if (x - catch_x).abs() < 0.42 && (y - catch_y).abs() < 0.42 && dx < 0.0 && dy < 0.0 {
                return Some(Pix::solid(EYE));
            }
            return Some(Pix::solid(LINE));
        }
        return Some(Pix::solid(EYE));
    }

    lash(x, y, cx, cy, rx, ry, side)
}

fn lash(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, side: f32) -> Option<Pix> {
    let origin_x = cx + side * rx * 0.82;
    let origin_y = cy - ry * 0.45;
    let lashes = [
        (side * 1.05, -0.85),
        (side * 1.35, -0.28),
        (side * 0.42, -1.25),
    ];
    let len = rx * 0.85;
    for (dx, dy) in lashes {
        let tip_x = origin_x + dx * len;
        let tip_y = origin_y + dy * len * 0.55;
        if near_segment(x, y, origin_x, origin_y, tip_x, tip_y, 0.34) {
            return Some(Pix::solid(LINE));
        }
    }
    None
}

fn brow(x: f32, y: f32, scene: &Scene, r: f32) -> Option<Pix> {
    for side in [-1.0_f32, 1.0] {
        let cx = side * 0.30 * r;
        let cy = -0.34 * r;
        let rx = 0.20 * r;
        let ry = 0.155 * r;
        let ex = (x - cx) / rx;
        if ex.abs() > 1.05 {
            continue;
        }
        let thinking = scene.pose == Pose::Thinking;
        let lift = if thinking { 0.12 * r } else { 0.0 };
        let tilt = if thinking { side * 0.06 * r } else { 0.0 };
        let arch = 0.055 * r * (1.0 - ex * ex);
        let by = cy - ry * 2.25 - arch - lift + tilt * ex;
        if (y - by).abs() < 0.30 && ex.abs() < 0.92 {
            return Some(Pix::solid(LINE));
        }
    }
    None
}

fn mouth(x: f32, y: f32, scene: &Scene, r: f32) -> Option<Pix> {
    if scene.pose == Pose::Thinking {
        let my = 0.34 * r;
        let d = (x * x + (y - my) * (y - my)).sqrt();
        let outer = 0.12 * r;
        let inner = 0.055 * r;
        if d <= outer && d >= inner {
            return Some(Pix::solid(LINE));
        }
        if d < inner {
            return Some(Pix::solid(MOUTH_IN));
        }
        return None;
    }

    let half = 0.28 * r;
    if x.abs() > half {
        return None;
    }
    let t = 1.0 - (x / half).powi(2);
    let curve = 0.26 * r + 0.16 * r * t;
    if (y - curve).abs() < (0.04 * r).max(0.34) {
        return Some(Pix::solid(LINE));
    }
    None
}

fn on_tick(x: f32, y: f32, dial_r: f32) -> bool {
    let dist = (x * x + y * y).sqrt();
    if dist < dial_r * 0.72 {
        return false;
    }
    for i in 0..12 {
        let deg = (i * 30) as f32;
        let inner = if i % 3 == 0 {
            dial_r * 0.78
        } else {
            dial_r * 0.88
        };
        let thick = if i % 3 == 0 {
            0.055 * dial_r
        } else {
            0.035 * dial_r
        };
        if on_ray(x, y, deg, inner, dial_r * 0.97, thick.max(0.32)) {
            return true;
        }
    }
    false
}

fn hands(x: f32, y: f32, scene: &Scene, dial_r: f32) -> Option<Pix> {
    let (hour, minute, second) = hand_angles(scene);
    let hour_hit = on_hand(x, y, hour, dial_r * 0.50, (dial_r * 0.07).max(0.5));
    let minute_hit = on_hand(x, y, minute, dial_r * 0.68, (dial_r * 0.05).max(0.4));
    let second_hit = on_hand(x, y, second, dial_r * 0.82, (dial_r * 0.026).max(0.28));
    let dist = (x * x + y * y).sqrt();
    let hub = (dial_r * 0.07).max(0.55);
    if dist <= hub * 0.38 {
        return Some(Pix::solid(CASE_HI));
    }
    if dist <= hub || hour_hit || minute_hit {
        return Some(Pix::solid(LINE));
    }
    if second_hit {
        return Some(Pix::solid(SECOND));
    }
    None
}

fn hand_angles(scene: &Scene) -> (f32, f32, f32) {
    let frame = (scene.millis.max(0) as u64) / 200;
    if scene.pose == Pose::Thinking {
        let minute = (frame * 42) as f32 % 360.0;
        let hour = (frame * 13) as f32 % 360.0;
        let second = (frame * 78) as f32 % 360.0;
        return (hour, minute, second);
    }
    let millis = scene.millis.max(0) as f32;
    let seconds = (millis / 1000.0) % 60.0;
    let second = seconds * 6.0;
    // About 8:20. The hands rest in the lower dial, clear of her eyes,
    // the way a counter clock is posed so the face stays readable.
    (250.0, 120.0, second)
}

fn blink_amount(scene: &Scene) -> f32 {
    if scene.pose == Pose::Thinking {
        return 0.0;
    }
    let cycle = scene.millis.max(0) % 3600;
    if (3000..3300).contains(&cycle) {
        1.0
    } else if (2800..3000).contains(&cycle) || (3300..3450).contains(&cycle) {
        0.62
    } else {
        0.0
    }
}

fn gaze(scene: &Scene, r: f32, side: f32) -> (f32, f32) {
    let millis = scene.millis.max(0) as f32;
    if scene.pose == Pose::Thinking {
        let drift = (millis / 280.0).sin() * 0.03 * r;
        return (drift - side * 0.012 * r, -0.065 * r);
    }
    let look = (millis / 900.0).sin();
    let x = look * 0.045 * r - side * 0.012 * r;
    let y = (millis / 1400.0).sin() * 0.015 * r;
    (x, y)
}

fn on_hand(x: f32, y: f32, deg: f32, len: f32, thick: f32) -> bool {
    let (dx, dy) = direction(deg);
    let proj = x * dx + y * dy;
    if !(0.0..=len).contains(&proj) {
        return false;
    }
    let d = ((x - dx * proj).powi(2) + (y - dy * proj).powi(2)).sqrt();
    let taper = thick * (1.0 - 0.72 * (proj / len));
    d <= taper.max(0.22)
}

fn on_ray(x: f32, y: f32, deg: f32, inner: f32, outer: f32, thick: f32) -> bool {
    let (dx, dy) = direction(deg);
    let proj = x * dx + y * dy;
    if proj < inner || proj > outer {
        return false;
    }
    let d = ((x - dx * proj).powi(2) + (y - dy * proj).powi(2)).sqrt();
    d <= thick
}

fn near_segment(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, thick: f32) -> bool {
    let abx = bx - ax;
    let aby = by - ay;
    let len2 = abx * abx + aby * aby;
    if len2 <= f32::EPSILON {
        return (x - ax).powi(2) + (y - ay).powi(2) <= thick * thick;
    }
    let t = ((x - ax) * abx + (y - ay) * aby) / len2;
    let t = t.clamp(0.0, 1.0);
    let px = ax + abx * t;
    let py = ay + aby * t;
    (x - px).powi(2) + (y - py).powi(2) <= thick * thick
}

fn direction(deg: f32) -> (f32, f32) {
    let rad = deg.to_radians();
    (rad.sin(), -rad.cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(pose: Pose, millis: i64) -> Vec<Vec<Pix>> {
        paint(pose, millis, 78, 36)
    }

    fn count(grid: &[Vec<Pix>], color: Color) -> usize {
        grid.iter()
            .flatten()
            .filter(|pix| pix.bg == color || (pix.ch != ' ' && pix.fg == color))
            .count()
    }

    #[test]
    fn circle_is_round_and_the_corners_stay_empty() {
        let grid = grid(Pose::Idle, 1_000);
        assert_eq!(grid.len(), 36);
        assert!(grid[0][0].bg == INK && grid[0][77].bg == INK);
        assert!(grid[35][0].bg == INK && grid[35][77].bg == INK);
        let face = count(&grid, DIAL) + count(&grid, DIAL_SHADE);
        let case = count(&grid, CASE) + count(&grid, CASE_HI) + count(&grid, CASE_LO);
        assert!(face > 200, "dial cells {face}");
        assert!(case > 150, "case cells {case}");
        assert!(count(&grid, EYE) > 20, "eyes should read at this size");
        assert!(count(&grid, LINE) > 15, "pupils, smile, and hands");
    }

    #[test]
    fn blink_closes_the_eyes() {
        let open = count(&grid(Pose::Idle, 1_000), EYE);
        let shut = count(&grid(Pose::Idle, 3_100), EYE);
        assert!(open > shut + 10, "open {open} shut {shut}");
        assert_eq!(count(&grid(Pose::Idle, 3_100), LINE).min(1), 1);
    }

    #[test]
    fn thinking_opens_her_mouth() {
        assert_eq!(count(&grid(Pose::Idle, 1_000), MOUTH_IN), 0);
        assert!(count(&grid(Pose::Thinking, 1_000), MOUTH_IN) > 0);
    }

    #[test]
    fn thinking_hands_move() {
        let a = grid(Pose::Thinking, 0);
        let b = grid(Pose::Thinking, 1_000);
        let hands = |grid: &[Vec<Pix>]| -> Vec<(usize, usize)> {
            grid.iter()
                .enumerate()
                .flat_map(|(y, row)| {
                    row.iter()
                        .enumerate()
                        .filter_map(move |(x, pix)| (pix.bg == SECOND).then_some((x, y)))
                })
                .collect()
        };
        assert_ne!(hands(&a), hands(&b));
    }

    #[test]
    fn rendered_lines_match_the_panel_width() {
        let lines = render(Pose::Idle, 0, 40, 18);
        assert_eq!(lines.len(), 18);
        for line in lines {
            let width: usize = line
                .spans
                .iter()
                .map(|span| {
                    span.content
                        .chars()
                        .map(|ch| unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0))
                        .sum::<usize>()
                })
                .sum();
            assert_eq!(width, 40);
        }
    }

    #[test]
    fn panel_hides_when_the_desk_is_too_narrow() {
        assert_eq!(panel_width(80, 40), 0);
        assert!(panel_width(160, 40) >= 40);
    }
}
