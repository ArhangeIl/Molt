//! Custom flat vector icons (folders and drives) painted in Molt's palette via GDI+.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
use windows_sys::Win32::UI::Shell::{SIID_DRIVECD, SIID_DRIVENET, SIID_DRIVEREMOVE};

fn argb(c: u32, alpha: u8) -> u32 {
    ((alpha as u32) << 24) | ((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF)
}

unsafe fn round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
    let mut path: *mut GpPath = ptr::null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    let d = (r * 2.0).min(w).min(h);
    if d <= 0.5 {
        GdipAddPathRectangle(path, x, y, w, h);
    } else {
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
    }
    path
}

unsafe fn fill_rr(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32, alpha: u8) {
    if w <= 0.0 || h <= 0.0 { return; }
    let path = round_path(x, y, w, h, r);
    let mut br: *mut GpSolidFill = ptr::null_mut();
    if !path.is_null() && GdipCreateSolidFill(argb(c, alpha), &mut br) == 0 && !br.is_null() {
        GdipFillPath(g, br as *mut GpBrush, path);
        GdipDeleteBrush(br as *mut GpBrush);
    }
    if !path.is_null() { GdipDeletePath(path); }
}

unsafe fn stroke_rr(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: u32, alpha: u8) {
    if w <= 0.0 || h <= 0.0 { return; }
    let path = round_path(x, y, w, h, r);
    let mut pen: *mut GpPen = ptr::null_mut();
    if !path.is_null() && GdipCreatePen1(argb(c, alpha), width, UnitPixel, &mut pen) == 0 && !pen.is_null() {
        GdipDrawPath(g, pen, path);
        GdipDeletePen(pen);
    }
    if !path.is_null() { GdipDeletePath(path); }
}

/// Draws a flat layered folder icon inside `(x, y, px, px)` using Molt's accent (or folder label colour).
pub(crate) unsafe fn draw_flat_folder(dc: HDC, x: i32, y: i32, px: i32, color_override: Option<u32>, cut: bool) {
    if px <= 0 { return; }
    let mut g: *mut GpGraphics = ptr::null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() { return; }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);

    let s = px as f32;
    let base = color_override.unwrap_or_else(|| pal().accent);
    let alpha = if cut { 135u8 } else { 255u8 };
    let back = mix(base, 0, 0.30);
    let front = if cut { mix(base, listbg(), 0.35) } else { base };

    let pad_x = (s * 0.06).max(1.0);
    let fw = s - pad_x * 2.0;
    let fx = x as f32 + pad_x;
    let r = (s * 0.11).clamp(1.5, 8.0);

    // Top folder tab + back body
    let tab_y = y as f32 + s * 0.14;
    let tab_w = fw * 0.44;
    let tab_h = (s * 0.16).max(3.0);
    fill_rr(g, fx, tab_y, tab_w, tab_h + r, (r * 0.7).max(1.5), back, alpha);
    let body_y = y as f32 + s * 0.22;
    let body_h = s * 0.64;
    fill_rr(g, fx, body_y, fw, body_h, r, back, alpha);

    // Front folder flap
    let flap_y = y as f32 + s * 0.29;
    let flap_h = s * 0.57;
    fill_rr(g, fx, flap_y, fw, flap_h, r, front, alpha);

    // Subtle top highlight strip along the flap edge
    let hi_h = (s * 0.06).clamp(1.0, 2.5);
    fill_rr(g, fx + r * 0.45, flap_y + 0.5, (fw - r * 0.9).max(1.0), hi_h, hi_h * 0.5, 0x00FF_FFFF, if cut { 24 } else { 52 });

    GdipDeleteGraphics(g);
}

/// Draws a sleek flat drive icon inside `(x, y, px, px)` in Molt's dark-slate + accent palette.
pub(crate) unsafe fn draw_flat_drive(dc: HDC, x: i32, y: i32, px: i32, kind: SHSTOCKICONID, cap: Option<(u64, u64)>) {
    if px <= 0 { return; }
    let mut g: *mut GpGraphics = ptr::null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() { return; }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);

    let s = px as f32;
    let pad = (s * 0.07).max(1.0);
    let w = s - pad * 2.0;
    let h = (s * 0.54).max(8.0);
    let cx = x as f32 + pad;
    let cy = y as f32 + (s - h) * 0.5 - if kind == SIID_DRIVENET { s * 0.05 } else { 0.0 };
    let r = (s * 0.11).clamp(2.0, 8.0);
    let light = winrust_common::style::style().light();

    let chassis = if light { mix(pal().bg, pal().text, 0.08) } else { mix(pal().bg, pal().text, 0.14) };
    let border = mix(pal().line, pal().accent, 0.45);
    fill_rr(g, cx, cy, w, h, r, chassis, 255);
    stroke_rr(g, cx, cy, w, h, r, (s * 0.035).clamp(1.0, 1.8), border, 230);

    // Top accent strip or removable left connector cap
    if kind == SIID_DRIVEREMOVE {
        let cap_w = (w * 0.18).max(3.0);
        fill_rr(g, cx + (s * 0.06).max(1.0), cy + h * 0.22, cap_w, h * 0.56, (r * 0.4).max(1.0), pal().accent, 230);
    } else {
        let strip_h = (h * 0.15).clamp(1.5, 4.0);
        fill_rr(g, cx + r * 0.5, cy + (s * 0.06).max(1.0), (w - r).max(2.0), strip_h, strip_h * 0.5, pal().accent, 210);
    }

    // Usage bar inside the drive chassis + LED indicator
    let bar_x = cx + (w * if kind == SIID_DRIVEREMOVE { 0.30 } else { 0.13 });
    let bar_w = (w * if kind == SIID_DRIVEREMOVE { 0.44 } else { 0.56 }).max(4.0);
    let bar_h = (h * 0.17).clamp(2.0, 5.0);
    let bar_y = cy + h * 0.62;
    let track = mix(chassis, pal().text, 0.18);
    fill_rr(g, bar_x, bar_y, bar_w, bar_h, bar_h * 0.5, track, 255);

    let used = cap.map_or(0.35, |(free, total)| (1.0 - free as f32 / total.max(1) as f32).clamp(0.08, 1.0));
    let bar_col = if used > 0.9 { winrust_common::style::BAD } else { pal().accent };
    fill_rr(g, bar_x, bar_y, (bar_w * used).max(bar_h), bar_h, bar_h * 0.5, bar_col, 255);

    // Status LED dot on the right
    let led_d = (h * 0.20).clamp(2.5, 6.0);
    let led_x = cx + w - (w * 0.12) - led_d;
    let led_y = cy + h * 0.62 + (bar_h - led_d) * 0.5;
    fill_rr(g, led_x, led_y, led_d, led_d, led_d * 0.5, bar_col, 255);

    // Optical ring accent or Network stem
    if kind == SIID_DRIVECD {
        let ring = (h * 0.34).max(4.0);
        stroke_rr(g, cx + w * 0.5 - ring * 0.5, cy + h * 0.45 - ring * 0.5, ring, ring, ring * 0.5, 1.5, pal().text, 160);
    } else if kind == SIID_DRIVENET {
        let stem_y = cy + h + (s * 0.04).max(1.0);
        let line_h = (s * 0.05).clamp(1.2, 2.2);
        let mid_x = cx + w * 0.5;
        fill_rr(g, mid_x - line_h * 0.5, cy + h, line_h, (s * 0.12).max(2.0), 0.0, pal().accent, 220);
        fill_rr(g, cx + w * 0.2, stem_y + (s * 0.08).max(2.0), w * 0.6, line_h, line_h * 0.5, pal().accent, 220);
        let node = (line_h * 2.2).max(3.0);
        fill_rr(g, mid_x - node * 0.5, stem_y + (s * 0.08).max(2.0) - node * 0.3, node, node, node * 0.5, pal().accent, 255);
    }

    GdipDeleteGraphics(g);
}
