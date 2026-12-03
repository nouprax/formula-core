//! Strokes turned into outlines, so that a renderer only fills: a straight
//! line of a width, and LaTeX's `\vector`, with the arrowhead pict2e draws
//! in its LaTeX style.
//!
//! Points are in em, with y up, as TeX and LaTeX's picture mode have them;
//! the outlines are in the display list's coordinates, y down.

use crate::font::PathCmd;

/// A point, y up.
pub(crate) type Point = (f32, f32);

fn to_cmd(p: Point) -> (f32, f32) {
    (p.0, -p.1)
}

/// A closed polygon through `points`, counterclockwise (y up) whichever
/// way they run, so that overlapping outlines unite under the nonzero
/// rule.
pub(crate) fn polygon(points: &[Point]) -> Vec<PathCmd> {
    contour(points, true)
}

/// A closed polygon through `points`, counterclockwise (y up) if `ccw`,
/// else clockwise: a hole in a counterclockwise one.
fn contour(points: &[Point], ccw: bool) -> Vec<PathCmd> {
    if points.len() < 3 {
        return Vec::new();
    }
    let area: f32 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(p, q)| p.0 * q.1 - q.0 * p.1)
        .sum();
    let mut points = points.to_vec();
    if (area < 0.0) == ccw {
        points.reverse();
    }
    let mut out = Vec::with_capacity(points.len() + 1);
    for (k, p) in points.into_iter().enumerate() {
        let (x, y) = to_cmd(p);
        out.push(if k == 0 {
            PathCmd::MoveTo(x, y)
        } else {
            PathCmd::LineTo(x, y)
        });
    }
    out.push(PathCmd::Close);
    out
}

/// The outline of a line from `a` to `b`, `width` wide, with butt ends.
pub(crate) fn line(a: Point, b: Point, width: f32) -> Vec<PathCmd> {
    stroke(&[vec![a, b]], width, Join::Miter, false)
}

/// How [`stroke`] joins two pieces at a corner (SVG's stroke-linejoin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Join {
    Round,
    /// Mitered up to SVG's default limit (4 times the half width), else
    /// beveled.
    Miter,
}

/// The outline of a stroke `width` wide along `pieces`: each a smooth
/// polyline (a line, or a flattened curve), each starting where the last
/// ended, joined at those corners by `join`; with round caps if
/// `round_caps`, else butt ones (SVG's stroke-linecap). The outline is
/// one contour per piece, join and cap, all counterclockwise, which the
/// nonzero rule unites.
pub(crate) fn stroke(
    pieces: &[Vec<Point>],
    width: f32,
    join: Join,
    round_caps: bool,
) -> Vec<PathCmd> {
    let half = width / 2.0;
    let mut out = Vec::new();
    if width <= 0.0 {
        return out;
    }
    let unit = |a: Point, b: Point| -> Option<Point> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        (len > 0.0).then(|| (dx / len, dy / len))
    };
    let normal = |d: Point| (-d.1, d.0);
    for piece in pieces {
        let points: Vec<Point> =
            piece
                .iter()
                .copied()
                .fold(Vec::new(), |mut acc: Vec<Point>, p| {
                    if acc.last() != Some(&p) {
                        acc.push(p);
                    }
                    acc
                });
        if points.len() < 2 {
            continue;
        }
        let dirs: Vec<Point> = points.windows(2).filter_map(|w| unit(w[0], w[1])).collect();
        if dirs.len() + 1 != points.len() {
            continue;
        }
        // Each point offset along the normal, mitered between segments.
        let offset: Vec<Point> = (0..points.len())
            .map(
                |i| match (i.checked_sub(1).map(|k| dirs[k]), dirs.get(i).copied()) {
                    (Some(a), Some(b)) => {
                        let (na, nb) = (normal(a), normal(b));
                        let (sx, sy) = (na.0 + nb.0, na.1 + nb.1);
                        let len = sx.hypot(sy);
                        let cos = (sx * na.0 + sy * na.1) / len.max(f32::EPSILON);
                        let k = half / cos.max(0.25) / len.max(f32::EPSILON);
                        (sx * k, sy * k)
                    }
                    (Some(d), None) | (None, Some(d)) => {
                        let n = normal(d);
                        (n.0 * half, n.1 * half)
                    }
                    (None, None) => (0.0, 0.0),
                },
            )
            .collect();
        let mut ring: Vec<Point> = points
            .iter()
            .zip(&offset)
            .map(|(p, n)| (p.0 + n.0, p.1 + n.1))
            .collect();
        ring.extend(
            points
                .iter()
                .zip(&offset)
                .rev()
                .map(|(p, n)| (p.0 - n.0, p.1 - n.1)),
        );
        out.extend(polygon(&ring));
    }
    // The corners between pieces.
    for pair in pieces.windows(2) {
        let (Some(&p), Some(&before)) = (
            pair[0].last(),
            pair[0]
                .iter()
                .rev()
                .find(|q| **q != pair[0][pair[0].len() - 1]),
        ) else {
            continue;
        };
        let Some(&after) = pair[1].iter().find(|q| **q != p) else {
            continue;
        };
        let (Some(a), Some(b)) = (unit(before, p), unit(p, after)) else {
            continue;
        };
        match join {
            Join::Round => out.extend(ellipse((p.0, p.1), half, half, true)),
            Join::Miter => {
                // The outer side is the one the path turns away from.
                let turn = a.0 * b.1 - a.1 * b.0;
                let side = if turn > 0.0 { -1.0 } else { 1.0 };
                let (na, nb) = (normal(a), normal(b));
                let pa = (p.0 + side * na.0 * half, p.1 + side * na.1 * half);
                let pb = (p.0 + side * nb.0 * half, p.1 + side * nb.1 * half);
                let mut wedge = vec![p, pa];
                // The miter's length over the width: 1 / sin(angle / 2).
                let cos_turn = (a.0 * b.0 + a.1 * b.1).clamp(-1.0, 1.0);
                let sin_half = ((1.0 + cos_turn) / 2.0).sqrt();
                if sin_half > 0.25 {
                    let (sx, sy) = (na.0 + nb.0, na.1 + nb.1);
                    let len = sx.hypot(sy);
                    if len > 0.0 {
                        let k = side * half / sin_half / len;
                        wedge.push((p.0 + sx * k, p.1 + sy * k));
                    }
                }
                wedge.push(pb);
                out.extend(polygon(&wedge));
            }
        }
    }
    if round_caps {
        let first = pieces.iter().find_map(|p| p.first());
        let last = pieces.iter().rev().find_map(|p| p.last());
        for p in first.into_iter().chain(last) {
            out.extend(ellipse(*p, half, half, true));
        }
    }
    out
}

/// An ellipse centered on `c` with radii `rx` and `ry`, as four cubic
/// Béziers; counterclockwise (y up) if `ccw`, else a hole.
pub(crate) fn ellipse(c: Point, rx: f32, ry: f32, ccw: bool) -> Vec<PathCmd> {
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    // The control distance of a quarter circle.
    const K: f32 = 0.552_284_8;
    let sign = if ccw { 1.0 } else { -1.0 };
    let at = |x: f32, y: f32| to_cmd((c.0 + x, c.1 + sign * y));
    let mut out = Vec::with_capacity(6);
    let (x, y) = at(rx, 0.0);
    out.push(PathCmd::MoveTo(x, y));
    // Quarter by quarter: from (rx, 0) to (0, ry), (-rx, 0), (0, -ry).
    let quarters = [
        ((rx, K * ry), (K * rx, ry), (0.0, ry)),
        ((-K * rx, ry), (-rx, K * ry), (-rx, 0.0)),
        ((-rx, -K * ry), (-K * rx, -ry), (0.0, -ry)),
        ((K * rx, -ry), (rx, -K * ry), (rx, 0.0)),
    ];
    for (a, b, e) in quarters {
        let (a, b, e) = (at(a.0, a.1), at(b.0, b.1), at(e.0, e.1));
        out.push(PathCmd::CubicTo(a.0, a.1, b.0, b.1, e.0, e.1));
    }
    out.push(PathCmd::Close);
    out
}

/// The stroke `width` wide of an ellipse centered on `c` with radii `rx`
/// and `ry`: the ellipse `width / 2` larger, less the one as much smaller.
pub(crate) fn ellipse_ring(c: Point, rx: f32, ry: f32, width: f32) -> Vec<PathCmd> {
    let half = width / 2.0;
    let mut out = ellipse(c, rx + half, ry + half, true);
    out.extend(ellipse(c, rx - half, ry - half, false));
    out
}

/// A rectangle from `(x0, y0)` to `(x1, y1)` (y up) with corners rounded
/// to radii `rx` and `ry`; counterclockwise if `ccw`.
fn rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, rx: f32, ry: f32, ccw: bool) -> Vec<PathCmd> {
    if x1 <= x0 || y1 <= y0 {
        return Vec::new();
    }
    let (rx, ry) = (
        rx.clamp(0.0, (x1 - x0) / 2.0),
        ry.clamp(0.0, (y1 - y0) / 2.0),
    );
    if rx == 0.0 || ry == 0.0 {
        return contour(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], ccw);
    }
    const K: f32 = 0.552_284_8;
    // Counterclockwise from the bottom edge's right end.
    let mut points: Vec<(Point, Option<(Point, Point)>)> = Vec::new();
    let corners = [
        ((x1, y0), (1.0, -1.0)),
        ((x1, y1), (1.0, 1.0)),
        ((x0, y1), (-1.0, 1.0)),
        ((x0, y0), (-1.0, -1.0)),
    ];
    for (k, ((cx, cy), (sx, sy))) in corners.into_iter().enumerate() {
        // The corner's arc, from the edge before it to the edge after.
        let (start, end) = if k % 2 == 0 {
            ((cx - sx * rx, cy), (cx, cy - sy * ry))
        } else {
            ((cx, cy - sy * ry), (cx - sx * rx, cy))
        };
        let (c1, c2) = if k % 2 == 0 {
            (
                (start.0 + sx * K * rx, start.1),
                (end.0, end.1 + sy * K * ry),
            )
        } else {
            (
                (start.0, start.1 + sy * K * ry),
                (end.0 + sx * K * rx, end.1),
            )
        };
        points.push((start, None));
        points.push((end, Some((c1, c2))));
    }
    if !ccw {
        // The same corners, the other way round.
        let mut reversed: Vec<(Point, Option<(Point, Point)>)> = Vec::new();
        let n = points.len();
        for i in (0..n).rev() {
            let curve = points[(i + 1) % n].1.map(|(c1, c2)| (c2, c1));
            reversed.push((points[i].0, curve));
        }
        points = reversed;
    }
    let mut out = Vec::with_capacity(points.len() + 2);
    for (k, (p, curve)) in points.iter().enumerate() {
        let (x, y) = to_cmd(*p);
        out.push(match curve {
            _ if k == 0 => PathCmd::MoveTo(x, y),
            Some((c1, c2)) => {
                let (a, b) = (to_cmd(*c1), to_cmd(*c2));
                PathCmd::CubicTo(a.0, a.1, b.0, b.1, x, y)
            }
            None => PathCmd::LineTo(x, y),
        });
    }
    // Back to the start, by the first corner's curve if it ends there.
    if let Some((c1, c2)) = points[0].1 {
        let (a, b, e) = (to_cmd(c1), to_cmd(c2), to_cmd(points[0].0));
        out.push(PathCmd::CubicTo(a.0, a.1, b.0, b.1, e.0, e.1));
    }
    out.push(PathCmd::Close);
    out
}

/// The stroke `width` wide of SVG's `<rect>` from `(x0, y0)` to `(x1, y1)`
/// (y up) with radius `r` (`rx`, `ry` clamped to half the width and
/// height, as SVG clamps them).
pub(crate) fn rounded_rect_ring(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: f32,
    width: f32,
) -> Vec<PathCmd> {
    let half = width / 2.0;
    let (rx, ry) = (r.min((x1 - x0) / 2.0), r.min((y1 - y0) / 2.0));
    let mut out = rounded_rect(
        x0 - half,
        y0 - half,
        x1 + half,
        y1 + half,
        rx + half,
        ry + half,
        true,
    );
    out.extend(rounded_rect(
        x0 + half,
        y0 + half,
        x1 - half,
        y1 - half,
        rx - half,
        ry - half,
        false,
    ));
    out
}

/// The outline of LaTeX's `\vector` from `a` to `b`, its line `width`
/// wide, ending in pict2e's LaTeX-style arrowhead (pict2e.dtx,
/// `\pIIe@vector@ltx`, which imitates the arrowheads of LaTeX's line
/// fonts): `3.2 width + 1.5pt` wide and 1.52 times as long, its sides
/// quadratic curves. `pt` is 1pt in em.
pub(crate) fn vector(a: Point, b: Point, width: f32, pt: f32) -> Vec<PathCmd> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len == 0.0 {
        return Vec::new();
    }
    let aw = 3.2 * width + 1.5 * pt;
    let al = 1.52 * aw;
    // Shorter than its head, only the head (pict2e).
    let back = len - al;
    let (w, half) = (width / 2.0, aw / 2.0);
    // Along the vector (u) and across it (v), from `a`.
    let (cos, sin) = (dx / len, dy / len);
    let at = |u: f32, v: f32| to_cmd((a.0 + u * cos - v * sin, a.1 + u * sin + v * cos));
    let tip = at(len, 0.0);
    // A side of the head: a quadratic curve pulled toward the shaft,
    // ending at `end`.
    let curve = |v: f32, end: (f32, f32)| {
        let (cx, cy) = at(len - al / 2.0, v);
        PathCmd::QuadTo(cx, cy, end.0, end.1)
    };
    let to = |u: f32, v: f32| {
        let (x, y) = at(u, v);
        PathCmd::LineTo(x, y)
    };
    let mut out = vec![
        PathCmd::MoveTo(tip.0, tip.1),
        curve(-aw / 8.0, at(back, -half)),
    ];
    if back > 0.0 {
        out.extend([to(back, -w), to(0.0, -w), to(0.0, w), to(back, w)]);
    }
    out.extend([to(back, half), curve(aw / 8.0, tip), PathCmd::Close]);
    out
}

/// Converts `y`-down `f32` [`PathCmd`] contours into `y`-up [`EmUnit`]
/// [`PathStep`](crate::ir::PathStep) contours (`u = em_from_f32(x)`,
/// `v = em_from_f32(-y)`).
#[allow(dead_code)]
pub(crate) fn path_cmds_to_steps(cmds: &[PathCmd]) -> std::sync::Arc<[crate::ir::PathStep]> {
    use crate::ir::{PathStep, PathVerb, em_from_f32};
    let mut steps = Vec::with_capacity(cmds.len());
    for &cmd in cmds {
        let step = match cmd {
            PathCmd::MoveTo(x, y) => PathStep {
                verb: PathVerb::MoveTo,
                reserved: [0; 3],
                u1: 0,
                v1: 0,
                u2: 0,
                v2: 0,
                u: em_from_f32(x),
                v: em_from_f32(-y),
            },
            PathCmd::LineTo(x, y) => PathStep {
                verb: PathVerb::LineTo,
                reserved: [0; 3],
                u1: 0,
                v1: 0,
                u2: 0,
                v2: 0,
                u: em_from_f32(x),
                v: em_from_f32(-y),
            },
            PathCmd::QuadTo(x1, y1, x, y) => PathStep {
                verb: PathVerb::QuadTo,
                reserved: [0; 3],
                u1: em_from_f32(x1),
                v1: em_from_f32(-y1),
                u2: 0,
                v2: 0,
                u: em_from_f32(x),
                v: em_from_f32(-y),
            },
            PathCmd::CubicTo(x1, y1, x2, y2, x, y) => PathStep {
                verb: PathVerb::CubicTo,
                reserved: [0; 3],
                u1: em_from_f32(x1),
                v1: em_from_f32(-y1),
                u2: em_from_f32(x2),
                v2: em_from_f32(-y2),
                u: em_from_f32(x),
                v: em_from_f32(-y),
            },
            PathCmd::Close => PathStep {
                verb: PathVerb::Close,
                reserved: [0; 3],
                u1: 0,
                v1: 0,
                u2: 0,
                v2: 0,
                u: 0,
                v: 0,
            },
        };
        steps.push(step);
    }
    steps.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(commands: &[PathCmd]) -> Option<(f32, f32, f32, f32)> {
        let mut out: Option<(f32, f32, f32, f32)> = None;
        let mut add = |x: f32, y: f32| {
            let b = out.get_or_insert((x, x, y, y));
            b.0 = b.0.min(x);
            b.1 = b.1.max(x);
            b.2 = b.2.min(y);
            b.3 = b.3.max(y);
        };
        for &cmd in commands {
            match cmd {
                PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) => add(x, y),
                PathCmd::QuadTo(x1, y1, x, y) => {
                    add(x1, y1);
                    add(x, y);
                }
                PathCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                    add(x1, y1);
                    add(x2, y2);
                    add(x, y);
                }
                PathCmd::Close => {}
            }
        }
        out
    }

    #[test]
    fn a_line_is_a_rectangle_around_it() {
        let cmds = line((0.0, 0.0), (2.0, 0.0), 0.2);
        assert_eq!(cmds.len(), 5);
        assert_eq!(bounds(&cmds), Some((0.0, 2.0, -0.1, 0.1)));
        // y up in, y down out.
        let up = line((0.0, 0.0), (0.0, 1.0), 0.2);
        assert_eq!(bounds(&up), Some((-0.1, 0.1, -1.0, 0.0)));
        // path_cmds_to_steps flips y-down back to y-up EmUnit.
        let steps = path_cmds_to_steps(&[PathCmd::MoveTo(1.0, -0.5), PathCmd::Close]);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].u, crate::ir::ONE_EM);
        assert_eq!(steps[0].v, crate::ir::HALF_EM);
    }

    #[test]
    fn a_vector_ends_in_its_tip() {
        let pt = 0.1;
        let cmds = vector((0.0, 0.0), (3.0, 0.0), 0.04, pt);
        let (l, r, t, b) = bounds(&cmds).unwrap();
        assert_eq!((l, r), (0.0, 3.0));
        // The head is 3.2 * 0.4pt + 1.5pt wide.
        let aw = 3.2 * 0.04 + 0.15;
        assert!((b - t - aw).abs() < 1e-6);
        assert_eq!(cmds[0], PathCmd::MoveTo(3.0, 0.0));
        // Both sides of the head curve to the tip: the outline is its own
        // mirror image across the vector.
        let n = cmds.len();
        assert_eq!(cmds[n - 1], PathCmd::Close);
        let PathCmd::QuadTo(_, _, x, y) = cmds[n - 2] else {
            panic!("{:?}", cmds[n - 2])
        };
        assert_eq!((x, y), (3.0, 0.0));
        let ends: Vec<(f32, f32)> = cmds
            .iter()
            .filter_map(|c| match *c {
                PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) | PathCmd::QuadTo(_, _, x, y) => {
                    Some((x, y))
                }
                _ => None,
            })
            .collect();
        let mirrored: Vec<(f32, f32)> = ends.iter().rev().map(|&(x, y)| (x, -y)).collect();
        // From the tip round to the tip again: the same points backwards.
        assert_eq!(ends.len(), mirrored.len());
        for (a, b) in ends.iter().zip(&mirrored) {
            assert!(
                (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
                "{ends:?}"
            );
        }
    }

    #[test]
    fn rounded_corners_stay_in_their_corners() {
        // Each corner's curve keeps its control points in the square of
        // its radius, the way SVG's rounded <rect> draws them.
        for ccw in [true, false] {
            let cmds = rounded_rect(0.0, 0.0, 4.0, 2.0, 0.5, 0.5, ccw);
            let mut from = (0.0, 0.0);
            for c in &cmds {
                match *c {
                    PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) => from = (x, y),
                    PathCmd::CubicTo(a, b, c, d, x, y) => {
                        let xs = [from.0, a, c, x];
                        let ys = [from.1, b, d, y];
                        let span = |v: [f32; 4]| {
                            v.iter().copied().fold(f32::MIN, f32::max)
                                - v.iter().copied().fold(f32::MAX, f32::min)
                        };
                        assert!(span(xs) <= 0.5 + 1e-6 && span(ys) <= 0.5 + 1e-6, "{c:?}");
                        from = (x, y);
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn strokes_are_counterclockwise_pieces() {
        // Two pieces, a miter and two round caps: every contour turns the
        // same way, so the nonzero rule unites them.
        let cmds = stroke(
            &[vec![(0.0, 0.0), (1.0, 0.0)], vec![(1.0, 0.0), (1.0, 1.0)]],
            0.1,
            Join::Miter,
            true,
        );
        let mut contours: Vec<Vec<(f32, f32)>> = Vec::new();
        for c in &cmds {
            match *c {
                PathCmd::MoveTo(x, y) => contours.push(vec![(x, y)]),
                PathCmd::LineTo(x, y) | PathCmd::CubicTo(_, _, _, _, x, y) => {
                    contours.last_mut().unwrap().push((x, y))
                }
                _ => {}
            }
        }
        assert_eq!(contours.len(), 5);
        for c in contours {
            let area: f32 = c
                .iter()
                .zip(c.iter().cycle().skip(1))
                .map(|(p, q)| p.0 * q.1 - q.0 * p.1)
                .sum();
            // Counterclockwise y up is clockwise y down.
            assert!(area < 0.0, "{c:?}");
        }
    }
}
