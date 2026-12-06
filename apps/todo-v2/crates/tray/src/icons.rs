use crate::model::TrayVisualState;

/// 64×64 HiDPI raster size (crisp across 100%–200% Windows DPI, macOS Retina 2×, and Linux HiDPI).
pub const ICON_SIZE: u32 = 64;

/// Generates a crisp HiDPI RGBA8 colored icon with a subtle dark contrast halo
/// so it remains legible on both light and dark taskbars/panels across Linux, macOS, and Windows.
pub fn render_rgba(state: TrayVisualState) -> Vec<u8> {
    let size = ICON_SIZE as usize;
    let mut buf = vec![0u8; size * size * 4];

    let (r, g, b, fill_center) = match state {
        TrayVisualState::Idle => (210u8, 220u8, 232u8, false),
        TrayVisualState::Active => (56u8, 189u8, 248u8, true),
        TrayVisualState::Overdue => (245u8, 158u8, 11u8, true),
        TrayVisualState::Ringing => (239u8, 68u8, 68u8, true),
        TrayVisualState::Offline => (128u8, 134u8, 146u8, false),
    };

    let scale = ICON_SIZE as f32 / 32.0;
    let cx = (size as f32 - 1.0) / 2.0;
    let cy = (size as f32 - 1.0) / 2.0;
    let outer_r = 12.6_f32 * scale;
    let halo_r = 13.8_f32 * scale;
    let inner_r = 8.8_f32 * scale;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            let mut fg_alpha = 0.0_f32;
            let mut pr = r;
            let mut pg = g;
            let mut pb = b;

            if state == TrayVisualState::Ringing {
                if dist <= outer_r + 0.7 {
                    fg_alpha = (outer_r + 0.7 - dist).clamp(0.0, 1.0);
                }
                let in_stem = dx.abs() <= 1.7 * scale && (-6.0 * scale..=1.5 * scale).contains(&dy);
                let in_dot =
                    (dx * dx + (dy - 5.2 * scale).powi(2)).sqrt() <= 1.9 * scale;
                if in_stem || in_dot {
                    pr = 255;
                    pg = 255;
                    pb = 255;
                    fg_alpha = 1.0;
                }
            } else {
                let outer_cov = (outer_r + 0.7 - dist).clamp(0.0, 1.0);
                let inner_cov = (dist - (inner_r - 0.7)).clamp(0.0, 1.0);
                let ring_alpha = outer_cov.min(inner_cov);

                if state == TrayVisualState::Offline {
                    if !(dx > 1.5 * scale && dy < -1.5 * scale) {
                        fg_alpha = ring_alpha;
                    }
                } else {
                    fg_alpha = ring_alpha;
                }

                if fill_center {
                    let dot_r = 4.6_f32 * scale;
                    let dot_cov = (dot_r + 0.7 - dist).clamp(0.0, 1.0);
                    fg_alpha = fg_alpha.max(dot_cov);
                } else if state == TrayVisualState::Idle {
                    let seg1 = dist_to_segment(
                        dx,
                        dy,
                        -4.5 * scale,
                        0.2 * scale,
                        -1.2 * scale,
                        3.6 * scale,
                    );
                    let seg2 = dist_to_segment(
                        dx,
                        dy,
                        -1.2 * scale,
                        3.6 * scale,
                        5.0 * scale,
                        -3.4 * scale,
                    );
                    let check_d = seg1.min(seg2);
                    let check_cov = (1.55 * scale - check_d).clamp(0.0, 1.0);
                    fg_alpha = fg_alpha.max(check_cov);
                }
            }

            // Subtle dark outer halo for crisp legibility on light taskbars (Windows / GNOME / KDE)
            let halo_outer = (halo_r + 0.7 - dist).clamp(0.0, 1.0);
            let halo_inner = (dist - (outer_r - 0.5)).clamp(0.0, 1.0);
            let mut halo_alpha = halo_outer.min(halo_inner) * 0.42;
            if state == TrayVisualState::Offline && dx > 1.5 * scale && dy < -1.5 * scale {
                halo_alpha = 0.0;
            }

            let out_alpha = fg_alpha + halo_alpha * (1.0 - fg_alpha);
            let (fr, fg_c, fb) = if out_alpha > 0.0 {
                let w = fg_alpha / out_alpha;
                (
                    (pr as f32 * w + 18.0 * (1.0 - w)).round() as u8,
                    (pg as f32 * w + 22.0 * (1.0 - w)).round() as u8,
                    (pb as f32 * w + 30.0 * (1.0 - w)).round() as u8,
                )
            } else {
                (0, 0, 0)
            };

            let idx = (y * size + x) * 4;
            buf[idx] = fr;
            buf[idx + 1] = fg_c;
            buf[idx + 2] = fb;
            buf[idx + 3] = (out_alpha * 255.0).round() as u8;
        }
    }

    buf
}

/// Generates a monochrome black/alpha template silhouette for macOS `NSStatusBar`
/// (`set_icon_templated`), allowing AppKit to tint automatically for light/dark menu bars
/// and wallpaper translucency.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn render_template_rgba(state: TrayVisualState) -> Vec<u8> {
    let size = ICON_SIZE as usize;
    let mut buf = vec![0u8; size * size * 4];
    let scale = ICON_SIZE as f32 / 32.0;
    let cx = (size as f32 - 1.0) / 2.0;
    let cy = (size as f32 - 1.0) / 2.0;
    let outer_r = 12.8_f32 * scale;
    let inner_r = 8.9_f32 * scale;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            let outer_cov = (outer_r + 0.7 - dist).clamp(0.0, 1.0);
            let inner_cov = (dist - (inner_r - 0.7)).clamp(0.0, 1.0);
            let mut alpha = outer_cov.min(inner_cov);

            match state {
                TrayVisualState::Offline => {
                    if dx > 1.5 * scale && dy < -1.5 * scale {
                        alpha = 0.0;
                    } else {
                        alpha *= 0.65;
                    }
                }
                TrayVisualState::Active | TrayVisualState::Overdue | TrayVisualState::Ringing => {
                    let dot_r = 4.8_f32 * scale;
                    let dot_cov = (dot_r + 0.7 - dist).clamp(0.0, 1.0);
                    alpha = alpha.max(dot_cov);
                }
                TrayVisualState::Idle => {
                    let seg1 = dist_to_segment(
                        dx,
                        dy,
                        -4.5 * scale,
                        0.2 * scale,
                        -1.2 * scale,
                        3.6 * scale,
                    );
                    let seg2 = dist_to_segment(
                        dx,
                        dy,
                        -1.2 * scale,
                        3.6 * scale,
                        5.0 * scale,
                        -3.4 * scale,
                    );
                    let check_cov = (1.55 * scale - seg1.min(seg2)).clamp(0.0, 1.0);
                    alpha = alpha.max(check_cov);
                }
            }

            let idx = (y * size + x) * 4;
            // Pure black with alpha channel — standard macOS NSImage template convention.
            buf[idx] = 0;
            buf[idx + 1] = 0;
            buf[idx + 2] = 0;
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
    for px in rgba.as_chunks::<4>().0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_colored_and_macos_template_icons_for_all_states() {
        let expected_len = (ICON_SIZE * ICON_SIZE * 4) as usize;
        for state in [
            TrayVisualState::Offline,
            TrayVisualState::Idle,
            TrayVisualState::Active,
            TrayVisualState::Overdue,
            TrayVisualState::Ringing,
        ] {
            let rgba = render_rgba(state);
            assert_eq!(rgba.len(), expected_len);
            assert!(rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 200));

            let tpl = render_template_rgba(state);
            assert_eq!(tpl.len(), expected_len);
            assert!(tpl.as_chunks::<4>().0.iter().all(|px| px[0] == 0 && px[1] == 0 && px[2] == 0));
            assert!(tpl.as_chunks::<4>().0.iter().any(|px| px[3] > 150));
        }
    }
}
