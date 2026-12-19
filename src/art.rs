//! Portrait of Miss Minutes from the Loki cartoon.
//!
//! A solid orange clock with a black rim, four hour marks, tall eyes, a dot
//! nose, and a small toothy smile. One gloved finger points up, the other
//! hand sits on her hip, and orange shoes finish the legs. Terminal cells
//! are about twice as tall as they are wide, so rounds are stretched on X.

use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};

/// Columns per row-unit. Matches a typical monospace cell.
const ASPECT: f32 = 2.05;

const INK: Color = Color::Rgb(42, 24, 16);
const ORANGE: Color = Color::Rgb(221, 143, 22);
const LINE: Color = Color::Rgb(28, 12, 16);
const EYE: Color = Color::Rgb(245, 242, 232);
const TEETH: Color = Color::Rgb(236, 232, 220);
const GLOVE: Color = Color::Rgb(245, 240, 226);
const SOLE: Color = Color::Rgb(214, 186, 140);
const MOUTH_IN: Color = Color::Rgb(92, 32, 36);

/// Character bounds around the head center, in radii. Y grows downward.
const TOP: f32 = -1.08;
const BOTTOM: f32 = 1.78;
const LEFT: f32 = -1.58;
const RIGHT: f32 = 1.62;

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
    let (origin_x, origin_y, radius) = frame(width, height);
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

fn frame(width: usize, height: usize) -> (f32, f32, f32) {
    let span_y = BOTTOM - TOP;
    let span_x = RIGHT - LEFT;
    let radius = ((height as f32 - 1.0) / span_y)
        .min((width as f32 - 1.0) / (span_x * ASPECT))
        .max(0.0);
    let mid_y = (TOP + BOTTOM) * 0.5;
    let mid_x = (LEFT + RIGHT) * 0.5;
    let origin_x = (width as f32 - 1.0) * 0.5 - mid_x * radius * ASPECT;
    let origin_y = (height as f32 - 1.0) * 0.5 - mid_y * radius;
    (origin_x, origin_y, radius)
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
        sample_color(x, y, scene)
    });
    let mut pix = mix(colors);

    let x = (col as f32 + 0.5 - origin_x) / ASPECT;
    let y = row as f32 + 0.5 - origin_y;
    if let Some(detail) = detail(x, y, scene) {
        pix = detail;
    }
    pix
}

fn sample_color(x: f32, y: f32, scene: &Scene) -> Color {
    disk_color(x, y, scene.radius)
}

fn disk_color(x: f32, y: f32, radius: f32) -> Color {
    let dist = (x * x + y * y).sqrt();
    let rim = (radius * 0.07).max(0.6);
    if dist > radius {
        INK
    } else if dist > radius - rim {
        LINE
    } else {
        ORANGE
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

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
}

struct Arms {
    l_shoulder: Pt,
    l_elbow: Pt,
    l_wrist: Pt,
    l_tip: Pt,
    r_shoulder: Pt,
    r_elbow: Pt,
    r_wrist: Pt,
}

fn arms(scene: &Scene) -> Arms {
    let r = scene.radius;
    let (bx, by) = finger_bob(scene);
    Arms {
        l_shoulder: Pt {
            x: -0.94 * r,
            y: 0.36 * r,
        },
        l_elbow: Pt {
            x: -1.22 * r,
            y: 0.08 * r,
        },
        l_wrist: Pt {
            x: -1.10 * r + bx,
            y: -0.28 * r + by,
        },
        l_tip: Pt {
            x: -1.06 * r + bx,
            y: -0.66 * r + by,
        },
        r_shoulder: Pt {
            x: 0.92 * r,
            y: 0.38 * r,
        },
        r_elbow: Pt {
            x: 1.14 * r,
            y: 0.48 * r,
        },
        r_wrist: Pt {
            x: 1.00 * r,
            y: 0.64 * r,
        },
    }
}

fn finger_bob(scene: &Scene) -> (f32, f32) {
    if scene.pose != Pose::Thinking {
        return (0.0, 0.0);
    }
    let turns = (scene.millis.max(0) as f32) / 400.0;
    let r = scene.radius;
    (turns.cos() * 0.05 * r, turns.sin() * 0.26 * r)
}

fn sleeves(x: f32, y: f32, scene: &Scene) -> Option<Pix> {
    let r = scene.radius;
    if r < 3.5 {
        return None;
    }
    let arm = arms(scene);
    let upper = (0.09 * r).max(0.7);
    let fore = (0.08 * r).max(0.62);
    let edge = (0.03 * r).max(0.26);
    let hip_end = Pt {
        x: arm.r_wrist.x + (arm.r_wrist.x - arm.r_elbow.x) * 0.5,
        y: arm.r_wrist.y + (arm.r_wrist.y - arm.r_elbow.y) * 0.5,
    };
    let parts = [
        (arm.l_shoulder, arm.l_elbow, upper),
        (arm.l_elbow, arm.l_wrist, fore),
        (arm.r_shoulder, arm.r_elbow, upper),
        (arm.r_elbow, hip_end, fore),
    ];
    for (a, b, thick) in parts {
        if near_segment(x, y, a.x, a.y, b.x, b.y, thick) {
            return Some(Pix::solid(ORANGE));
        }
    }
    for (a, b, thick) in parts {
        if near_segment(x, y, a.x, a.y, b.x, b.y, thick + edge) {
            return Some(Pix::solid(LINE));
        }
    }
    None
}

fn detail(x: f32, y: f32, scene: &Scene) -> Option<Pix> {
    let r = scene.radius;
    if r < 3.5 {
        return None;
    }
    if let Some(pix) = gloves(x, y, scene) {
        return Some(pix);
    }
    if let Some(pix) = sleeves(x, y, scene) {
        return Some(pix);
    }
    if let Some(pix) = eye(x, y, scene, r) {
        return Some(pix);
    }
    if let Some(pix) = mouth(x, y, scene, r) {
        return Some(pix);
    }
    if let Some(pix) = nose(x, y, r) {
        return Some(pix);
    }
    if let Some(pix) = hour_marks(x, y, r) {
        return Some(pix);
    }
    if let Some(pix) = shoes(x, y, r) {
        return Some(pix);
    }
    legs(x, y, r)
}

fn gloves(x: f32, y: f32, scene: &Scene) -> Option<Pix> {
    let r = scene.radius;
    let arm = arms(scene);
    let grx = (0.075 * r).max(0.55);
    let gry = (0.065 * r).max(0.48);
    let along = 0.12;
    let pcx = arm.l_wrist.x + (arm.l_tip.x - arm.l_wrist.x) * along;
    let pcy = arm.l_wrist.y + (arm.l_tip.y - arm.l_wrist.y) * along;
    let finger_thick = (0.036 * r).max(0.34);
    let hip_rx = (0.08 * r).max(0.55);
    let hip_ry = (0.055 * r).max(0.4);
    let outline = (0.03 * r).max(0.26);

    if near_segment(x, y, pcx, pcy, arm.l_tip.x, arm.l_tip.y, finger_thick)
        || in_ellipse(x, y, pcx, pcy, grx, gry)
        || in_ellipse(x, y, arm.r_wrist.x, arm.r_wrist.y, hip_rx, hip_ry)
    {
        return Some(Pix::solid(GLOVE));
    }

    let stripe = (0.032 * r).max(0.28);
    let half = (0.09 * r).max(0.55);
    if band(x, y, arm.l_elbow, arm.l_wrist, 0.46, half, stripe)
        || band(x, y, arm.l_elbow, arm.l_wrist, 0.66, half, stripe)
        || band(x, y, arm.r_elbow, arm.r_wrist, 0.5, half, stripe)
        || band(x, y, arm.r_elbow, arm.r_wrist, 0.7, half, stripe)
    {
        return Some(Pix::solid(LINE));
    }

    if near_segment(
        x,
        y,
        pcx,
        pcy,
        arm.l_tip.x,
        arm.l_tip.y,
        finger_thick + outline,
    ) || in_ellipse(x, y, pcx, pcy, grx + outline, gry + outline)
        || in_ellipse(
            x,
            y,
            arm.r_wrist.x,
            arm.r_wrist.y,
            hip_rx + outline,
            hip_ry + outline,
        )
    {
        return Some(Pix::solid(LINE));
    }
    None
}

fn in_ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    if rx <= f32::EPSILON || ry <= f32::EPSILON {
        return false;
    }
    let dx = (x - cx) / rx;
    let dy = (y - cy) / ry;
    dx * dx + dy * dy <= 1.0
}

fn band(x: f32, y: f32, a: Pt, b: Pt, t: f32, half: f32, thick: f32) -> bool {
    let cx = a.x + (b.x - a.x) * t;
    let cy = a.y + (b.y - a.y) * t;
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let px = -dy / len * half;
    let py = dx / len * half;
    near_segment(x, y, cx - px, cy - py, cx + px, cy + py, thick)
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
    let cx = side * 0.32 * r;
    let cy = -0.16 * r;
    let rx = 0.17 * r;
    let ry = 0.30 * r;
    let ex = (x - cx) / rx;
    let ey = (y - cy) / ry;
    let blink = blink_amount(scene);

    if blink > 0.5 {
        if ex.abs() <= 1.08 && (y - cy).abs() <= (0.07 * r).max(0.4) {
            return Some(Pix::solid(LINE));
        }
        return None;
    }

    let shape = ex * ex + ey * ey;
    if shape <= 1.0 {
        if shape >= 0.7 {
            return Some(Pix::solid(LINE));
        }
        let (gx, gy) = gaze(scene, r, side);
        let px = cx + gx;
        let py = cy + ry * 0.06 + gy;
        let prx = rx * 0.58;
        let pry = ry * 0.40;
        let pnx = (x - px) / prx;
        let pny = (y - py) / pry;
        if pnx * pnx + pny * pny <= 1.0 {
            return Some(Pix::solid(LINE));
        }
        return Some(Pix::solid(EYE));
    }

    lashes(x, y, cx, cy, rx, ry, side)
}

fn lashes(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, side: f32) -> Option<Pix> {
    for i in 0..3 {
        let ex = -0.58 + i as f32 * 0.58;
        let bx = cx + ex * rx;
        let by = cy - ry - 0.05;
        let tip_x = bx + side * (i as f32 - 1.0) * rx * 0.18;
        let tip_y = by - (0.42 * ry).max(0.7);
        if near_segment(x, y, bx, by, tip_x, tip_y, 0.28) {
            return Some(Pix::solid(LINE));
        }
    }
    None
}

fn mouth(x: f32, y: f32, scene: &Scene, r: f32) -> Option<Pix> {
    let half = 0.30 * r;
    if x.abs() > half {
        return None;
    }
    let t = 1.0 - (x / half).powi(2);
    let mid = 0.40 * r - 0.10 * r * (1.0 - t);
    let thinking = scene.pose == Pose::Thinking;
    let thick = if thinking {
        (0.13 * r).max(1.15)
    } else {
        (0.055 * r).max(0.85)
    };
    let dy = (y - mid).abs();
    if dy > thick {
        return None;
    }
    if dy > thick - 0.42 || t < 0.12 {
        return Some(Pix::solid(LINE));
    }
    if thinking && dy < thick * 0.42 && t > 0.28 {
        return Some(Pix::solid(MOUTH_IN));
    }
    Some(Pix::solid(TEETH))
}

fn nose(x: f32, y: f32, r: f32) -> Option<Pix> {
    let rx = (0.045 * r).max(0.42);
    let ry = (0.055 * r).max(0.48);
    let nx = x / rx;
    let ny = (y - 0.16 * r) / ry;
    if nx * nx + ny * ny <= 1.0 {
        Some(Pix::solid(LINE))
    } else {
        None
    }
}

fn hour_marks(x: f32, y: f32, r: f32) -> Option<Pix> {
    let marks = [
        (0.0, -0.76, 0.04, 0.10),
        (0.0, 0.76, 0.04, 0.10),
        (-0.76, 0.02, 0.09, 0.04),
        (0.76, 0.02, 0.09, 0.04),
    ];
    for (cx, cy, hx, hy) in marks {
        if (x - cx * r).abs() <= hx * r && (y - cy * r).abs() <= hy * r {
            return Some(Pix::solid(LINE));
        }
    }
    None
}

fn shoes(x: f32, y: f32, r: f32) -> Option<Pix> {
    for side in [-1.0_f32, 1.0] {
        let cx = side * 0.36 * r;
        let cy = 1.58 * r;
        let rx = (0.18 * r).max(1.05);
        let ry = (0.08 * r).max(0.62);
        let nx = (x - cx) / rx;
        let ny = (y - cy) / ry;
        let shape = nx * nx + ny * ny;
        if shape > 1.0 {
            continue;
        }
        if shape > 0.62 {
            if ny > 0.25 {
                return Some(Pix::solid(SOLE));
            }
            return Some(Pix::solid(LINE));
        }
        if ny > 0.15 {
            return Some(Pix::solid(SOLE));
        }
        return Some(Pix::solid(ORANGE));
    }
    None
}

fn legs(x: f32, y: f32, r: f32) -> Option<Pix> {
    let thick = (0.05 * r).max(0.42);
    for side in [-1.0_f32, 1.0] {
        if near_segment(
            x,
            y,
            side * 0.16 * r,
            0.97 * r,
            side * 0.32 * r,
            1.50 * r,
            thick,
        ) {
            return Some(Pix::solid(LINE));
        }
    }
    None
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
        let drift = (millis / 280.0).sin() * 0.012 * r;
        return (drift + side * 0.006 * r, -0.02 * r);
    }
    let look = (millis / 900.0).sin();
    (
        look * 0.016 * r + side * 0.006 * r,
        (millis / 1400.0).sin() * 0.01 * r,
    )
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
        assert!(count(&grid, ORANGE) > 200, "orange body");
        assert!(count(&grid, EYE) > 20, "eyes should read at this size");
        assert!(count(&grid, TEETH) > 4, "toothy smile");
        assert!(count(&grid, GLOVE) > 12, "gloves");
        assert!(count(&grid, SOLE) > 4, "shoe soles");
        assert!(count(&grid, LINE) > 15, "rim, ticks, pupils, legs");
        let raised = grid.iter().take(grid.len() / 2).any(|row| {
            row.iter()
                .take(row.len() / 2)
                .any(|pix| pix.bg == GLOVE || pix.fg == GLOVE)
        });
        assert!(raised, "pointing glove sits up on her right");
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
    fn thinking_finger_taps() {
        let a = grid(Pose::Thinking, 0);
        let b = grid(Pose::Thinking, 1_000);
        let gloves = |grid: &[Vec<Pix>]| -> Vec<(usize, usize)> {
            grid.iter()
                .enumerate()
                .flat_map(|(y, row)| {
                    row.iter().enumerate().filter_map(move |(x, pix)| {
                        (pix.bg == GLOVE || pix.fg == GLOVE).then_some((x, y))
                    })
                })
                .collect()
        };
        let a = gloves(&a);
        let b = gloves(&b);
        assert!(!a.is_empty() && !b.is_empty());
        assert_ne!(a, b);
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
