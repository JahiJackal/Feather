//! Pure-Rust SVG `<path>` `d`-attribute tokenizer and curve flattener.

/// Parse an SVG path `d` attribute supporting `M/m`, `L/l`, `H/h`, `V/v`, `C/c`, `S/s`, `Q/q`, `T/t`, `A/a`, `Z/z`
/// into flattened closed polygon contours (in SVG viewBox coordinates).
pub fn parse_svg_path(d: &str) -> Vec<Vec<[f32; 2]>> {
    let tokens = tokenize_svg_path(d);
    let mut contours: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur_contour: Vec<[f32; 2]> = Vec::new();
    let mut cur = [0.0_f32, 0.0_f32];
    let mut start = [0.0_f32, 0.0_f32];
    let mut last_cubic_ctrl: Option<[f32; 2]> = None;
    let mut last_quad_ctrl: Option<[f32; 2]> = None;
    let mut i = 0usize;
    let mut cmd = b'M';

    let next_f32 = |idx: &mut usize| -> Option<f32> {
        let v = tokens.get(*idx)?.parse::<f32>().ok()?;
        *idx += 1;
        Some(v)
    };

    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.len() == 1 && tok.as_bytes()[0].is_ascii_alphabetic() {
            cmd = tok.as_bytes()[0];
            i += 1;
            if cmd == b'Z' || cmd == b'z' {
                if cur_contour.len() >= 3 {
                    contours.push(std::mem::take(&mut cur_contour));
                } else {
                    cur_contour.clear();
                }
                cur = start;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                continue;
            }
        }

        match cmd {
            b'M' | b'm' => {
                let (Some(x), Some(y)) = (next_f32(&mut i), next_f32(&mut i)) else {
                    break;
                };
                if cur_contour.len() >= 3 {
                    contours.push(std::mem::take(&mut cur_contour));
                } else {
                    cur_contour.clear();
                }
                if cmd == b'm' {
                    cur = [cur[0] + x, cur[1] + y];
                } else {
                    cur = [x, y];
                }
                start = cur;
                cur_contour.push(cur);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                // Subsequent coordinate pairs after M/m are implicit L/l
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let (Some(x), Some(y)) = (next_f32(&mut i), next_f32(&mut i)) else {
                    break;
                };
                cur = if cmd == b'l' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                cur_contour.push(cur);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'H' | b'h' => {
                let Some(x) = next_f32(&mut i) else { break };
                cur[0] = if cmd == b'h' { cur[0] + x } else { x };
                cur_contour.push(cur);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'V' | b'v' => {
                let Some(y) = next_f32(&mut i) else { break };
                cur[1] = if cmd == b'v' { cur[1] + y } else { y };
                cur_contour.push(cur);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                ) else {
                    break;
                };
                let (p0, p1, p2, p3) = if cmd == b'c' {
                    (
                        cur,
                        [cur[0] + x1, cur[1] + y1],
                        [cur[0] + x2, cur[1] + y2],
                        [cur[0] + x, cur[1] + y],
                    )
                } else {
                    (cur, [x1, y1], [x2, y2], [x, y])
                };
                flatten_cubic(&mut cur_contour, p0, p1, p2, p3);
                cur = p3;
                last_cubic_ctrl = Some(p2);
                last_quad_ctrl = None;
            }
            b'S' | b's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                ) else {
                    break;
                };
                let p1 = match last_cubic_ctrl {
                    Some(prev) => [2.0 * cur[0] - prev[0], 2.0 * cur[1] - prev[1]],
                    None => cur,
                };
                let (p2, p3) = if cmd == b's' {
                    ([cur[0] + x2, cur[1] + y2], [cur[0] + x, cur[1] + y])
                } else {
                    ([x2, y2], [x, y])
                };
                flatten_cubic(&mut cur_contour, cur, p1, p2, p3);
                cur = p3;
                last_cubic_ctrl = Some(p2);
                last_quad_ctrl = None;
            }
            b'Q' | b'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                ) else {
                    break;
                };
                let (p0, p1, p2) = if cmd == b'q' {
                    (cur, [cur[0] + x1, cur[1] + y1], [cur[0] + x, cur[1] + y])
                } else {
                    (cur, [x1, y1], [x, y])
                };
                flatten_quad(&mut cur_contour, p0, p1, p2);
                cur = p2;
                last_quad_ctrl = Some(p1);
                last_cubic_ctrl = None;
            }
            b'T' | b't' => {
                let (Some(x), Some(y)) = (next_f32(&mut i), next_f32(&mut i)) else {
                    break;
                };
                let p1 = match last_quad_ctrl {
                    Some(prev) => [2.0 * cur[0] - prev[0], 2.0 * cur[1] - prev[1]],
                    None => cur,
                };
                let p2 = if cmd == b't' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                flatten_quad(&mut cur_contour, cur, p1, p2);
                cur = p2;
                last_quad_ctrl = Some(p1);
                last_cubic_ctrl = None;
            }
            b'A' | b'a' => {
                let (
                    Some(rx),
                    Some(ry),
                    Some(x_rot),
                    Some(large_arc),
                    Some(sweep),
                    Some(x),
                    Some(y),
                ) = (
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                    next_f32(&mut i),
                )
                else {
                    break;
                };
                let end = if cmd == b'a' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                flatten_arc(
                    &mut cur_contour,
                    cur,
                    end,
                    rx,
                    ry,
                    x_rot,
                    large_arc != 0.0,
                    sweep != 0.0,
                );
                cur = end;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            _ => {
                i += 1;
            }
        }
    }

    if cur_contour.len() >= 3 {
        contours.push(cur_contour);
    }
    contours
}

fn flatten_cubic(out: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2]) {
    const STEPS: usize = 96;
    for s in 1..=STEPS {
        let t = s as f32 / STEPS as f32;
        let mt = 1.0 - t;
        let px = mt * mt * mt * p0[0]
            + 3.0 * mt * mt * t * p1[0]
            + 3.0 * mt * t * t * p2[0]
            + t * t * t * p3[0];
        let py = mt * mt * mt * p0[1]
            + 3.0 * mt * mt * t * p1[1]
            + 3.0 * mt * t * t * p2[1]
            + t * t * t * p3[1];
        out.push([px, py]);
    }
}

fn flatten_quad(out: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2]) {
    const STEPS: usize = 64;
    for s in 1..=STEPS {
        let t = s as f32 / STEPS as f32;
        let mt = 1.0 - t;
        let px = mt * mt * p0[0] + 2.0 * mt * t * p1[0] + t * t * p2[0];
        let py = mt * mt * p0[1] + 2.0 * mt * t * p1[1] + t * t * p2[1];
        out.push([px, py]);
    }
}

#[allow(clippy::too_many_arguments)]
fn flatten_arc(
    out: &mut Vec<[f32; 2]>,
    p0: [f32; 2],
    p1: [f32; 2],
    rx_in: f32,
    ry_in: f32,
    x_rot_deg: f32,
    large_arc: bool,
    sweep: bool,
) {
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-4 || ry < 1e-4 || ((p0[0] - p1[0]).abs() < 1e-5 && (p0[1] - p1[1]).abs() < 1e-5) {
        out.push(p1);
        return;
    }
    let phi = x_rot_deg.to_radians();
    let (sin_p, cos_p) = phi.sin_cos();
    let dx2 = (p0[0] - p1[0]) * 0.5;
    let dy2 = (p0[1] - p1[1]) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let num = (rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p).max(0.0);
    let den = (rx2 * y1p * y1p + ry2 * x1p * x1p).max(1e-9);
    let coef = (num / den).sqrt() * if large_arc == sweep { -1.0 } else { 1.0 };
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_p * cxp - sin_p * cyp + (p0[0] + p1[0]) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (p0[1] + p1[1]) * 0.5;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-9);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            -a
        } else {
            a
        }
    };

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut dtheta = angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }

    let steps = ((dtheta.abs() / (std::f32::consts::PI / 256.0)).ceil() as usize).clamp(4, 512);
    for s in 1..=steps {
        let a = theta1 + dtheta * (s as f32 / steps as f32);
        let (sa, ca) = a.sin_cos();
        let px = cx + cos_p * rx * ca - sin_p * ry * sa;
        let py = cy + sin_p * rx * ca + cos_p * ry * sa;
        out.push([px, py]);
    }
}

pub(super) fn tokenize_svg_path(d: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = d.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
        } else if b.is_ascii_alphabetic() {
            out.push((b as char).to_string());
            i += 1;
        } else if b == b'-' || b == b'+' || b == b'.' || b.is_ascii_digit() {
            let start = i;
            if b == b'-' || b == b'+' {
                i += 1;
            }
            let mut seen_dot = false;
            while i < len {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == b'.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            // Optional scientific notation exponent (e.g. 1.2e-4)
            if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
                let exp_start = i;
                i += 1;
                if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                let digits_start = i;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == digits_start {
                    i = exp_start;
                }
            }
            out.push(d[start..i].to_string());
        } else {
            i += 1;
        }
    }
    out
}
