use crate::model::TrayVisualState;

pub const ICON_SIZE: u32 = 32;

/// Generates a crisp 32x32 RGBA8 icon for the given visual state.
/// Works identically across Linux (converted to ARGB32 for SNI), macOS, and Windows.
pub fn render_rgba(state: TrayVisualState) -> Vec<u8> {
    let size = ICON_SIZE as usize;
    let mut buf = vec![0u8; size * size * 4];

    let (r, g, b, fill_center) = match state {
        TrayVisualState::Idle => (210u8, 220u8, 232u8, false),
        TrayVisualState::Active => (56u8, 189u8, 248u8, true),
        TrayVisualState::Overdue => (245u8, 158u8, 11u8, true),
        TrayVisualState::Ringing => (239u8, 68u8, 68u8, true),
        TrayVisualState::Offline => (120u8, 126u8, 138u8, false),
    };

    let cx = (size as f32 - 1.0) / 2.0;
    let cy = (size as f32 - 1.0) / 2.0;
    let outer_r = 13.0_f32;
    let inner_r = 9.2_f32;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            // Smooth anti-aliased ring or filled circle
            let mut alpha = 0.0_f32;
            let mut pr = r;
            let mut pg = g;
            let mut pb = b;

            if state == TrayVisualState::Ringing {
                // Solid alert disc with crisp white exclamation mark
                if dist <= outer_r + 0.5 {
                    alpha = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
                }
                let in_stem = dx.abs() <= 1.7 && (-6.0..=1.5).contains(&dy);
                let in_dot = (dx * dx + (dy - 5.2).powi(2)).sqrt() <= 1.9;
                if in_stem || in_dot {
                    pr = 255;
                    pg = 255;
                    pb = 255;
                    alpha = 1.0;
                }
            } else {
                // Outer ring
                let outer_cov = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
                let inner_cov = (dist - (inner_r - 0.5)).clamp(0.0, 1.0);
                let ring_alpha = outer_cov.min(inner_cov);

                if state == TrayVisualState::Offline {
                    // Subtle gap at top-right to signal disconnected state
                    if !(dx > 1.5 && dy < -1.5) {
                        alpha = ring_alpha;
                    }
                } else {
                    alpha = ring_alpha;
                }

                // Inner center dot for active / overdue states
                if fill_center {
                    let dot_r = 4.6_f32;
                    let dot_cov = (dot_r + 0.5 - dist).clamp(0.0, 1.0);
                    alpha = alpha.max(dot_cov);
                } else if state == TrayVisualState::Idle {
                    // Clean minimal checkmark inside the idle ring
                    let seg1 = dist_to_segment(dx, dy, -4.5, 0.2, -1.2, 3.6);
                    let seg2 = dist_to_segment(dx, dy, -1.2, 3.6, 5.0, -3.4);
                    let check_d = seg1.min(seg2);
                    let check_cov = (1.5 - check_d).clamp(0.0, 1.0);
                    alpha = alpha.max(check_cov);
                }
            }

            let idx = (y * size + x) * 4;
            buf[idx] = pr;
            buf[idx + 1] = pg;
            buf[idx + 2] = pb;
            buf[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }

    buf
}

/// Converts RGBA8 pixels to network-byte-order ARGB32 required by Freedesktop StatusNotifierItem.
#[cfg(target_os = "linux")]
pub fn render_argb32(state: TrayVisualState) -> Vec<u8> {
    let rgba = render_rgba(state);
    let mut argb = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        argb.push(px[3]); // A
        argb.push(px[0]); // R
        argb.push(px[1]); // G
        argb.push(px[2]); // B
    }
    argb
}

fn dist_to_segment(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let vx = x2 - x1;
    let vy = y2 - y1;
    let len_sq = vx * vx + vy * vy;
    if len_sq == 0.0 {
        return ((px - x1).powi(2) + (py - y1).powi(2)).sqrt();
    }
    let t = (((px - x1) * vx + (py - y1) * vy) / len_sq).clamp(0.0, 1.0);
    let proj_x = x1 + t * vx;
    let proj_y = y1 + t * vy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}
