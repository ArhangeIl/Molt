//! GDI style backdrop painter and Win32 acrylic glass composition helper.
use super::{Style, mix, pal, rgb, style};

/// # Safety
/// `dc` must be a valid device context for the whole call.
pub unsafe fn backdrop(dc: windows_sys::Win32::Graphics::Gdi::HDC, r: windows_sys::Win32::Foundation::RECT, scale: f32) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    if let Some(t) = super::atmos::current() {
        unsafe { super::atmos::fill(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, t.pal.bg) };
        return;
    }
    let s = style();
    let ruby = s == Style::Ruby;
    let glows = s.glows();
    if s != Style::Road && !ruby && glows.is_none() {
        return;
    }
    let mut g: *mut GpGraphics = std::ptr::null_mut();
    if unsafe { GdipCreateFromHDC(dc, &mut g) } != 0 || g.is_null() {
        return;
    }
    // the glows and the lattice reach far past `r`: unclipped, a thin strip cost as much as the whole window
    unsafe { GdipSetClipRectI(g, r.left, r.top, r.right - r.left, r.bottom - r.top, CombineModeIntersect) };
    let argb = |c: u32, a: f32| ((a.clamp(0.0, 1.0) * 255.0) as u32) << 24 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255);
    if let Some(glows) = glows {
        unsafe {
            tinted(g, r, glows, argb);
            GdipDeleteGraphics(g);
        }
        return;
    }
    if ruby {
        // smooth: a vertical ruby gradient (lighter on top, near-black garnet below) and a soft gloss over the upper third
        let (x, y, w, h) = (r.left, r.top, (r.right - r.left).max(1), (r.bottom - r.top).max(1));
        let bg = pal().bg;
        unsafe {
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            let mut br: *mut GpLineGradient = std::ptr::null_mut();
            GdipCreateLineBrushI(&Point { X: x, Y: y }, &Point { X: x, Y: y + h }, argb(mix(bg, rgb(150, 18, 42), 0.62), 1.0), argb(mix(bg, rgb(0, 0, 0), 0.25), 1.0), WrapModeTileFlipXY, &mut br);
            GdipFillRectangleI(g, br as *mut GpBrush, x, y, w, h);
            GdipDeleteBrush(br as *mut GpBrush);
            let gh = (h / 3).max(1);
            GdipCreateLineBrushI(&Point { X: x, Y: y }, &Point { X: x, Y: y + gh }, argb(rgb(255, 255, 255), 0.09), argb(rgb(255, 255, 255), 0.0), WrapModeTileFlipXY, &mut br);
            GdipFillRectangleI(g, br as *mut GpBrush, x, y, w, gh);
            GdipDeleteBrush(br as *mut GpBrush);
            GdipDeleteGraphics(g);
        }
        return;
    }
    let (x0, y0, w, h) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let s = 58.0 * scale.max(0.5);
    let (cols, rows) = ((w / s) as i32 + 2, (h / (s * 0.866)) as i32 + 2);
    // a lattice of equilateral-ish triangles; each vertex nudged by a hash so the facets look cut by hand
    let pt = |i: i32, j: i32| {
        let (hx, hy) = (hash(i, j, 1) - 0.5, hash(i, j, 2) - 0.5);
        let off = if j & 1 == 1 { s * 0.5 } else { 0.0 };
        PointF { X: x0 + i as f32 * s - off + hx * s * 0.34, Y: y0 + j as f32 * s * 0.866 + hy * s * 0.3 - s * 0.4 }
    };
    let p = pal();
    let (bg, gold) = (p.bg, p.accent);
    unsafe {
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        let mut br: *mut GpSolidFill = std::ptr::null_mut();
        GdipCreateSolidFill(0, &mut br);
        let mut pen: *mut GpPen = std::ptr::null_mut();
        GdipCreatePen1(0, 1.0, UnitPixel, &mut pen);
        for j in 0..rows {
            for i in 0..cols {
                let (a, b, c, d) = if j & 1 == 0 { (pt(i, j), pt(i + 1, j), pt(i, j + 1), pt(i + 1, j + 1)) } else { (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i + 2, j + 1)) };
                for (k, tri) in [[a, b, c], [b, d, c]].iter().enumerate() {
                    let v = hash(i, j, 3 + k as u32);
                    // light from the top left: most facets near white, some a touch warmer or greyer
                    let shade = if v < 0.5 { mix(bg, rgb(255, 255, 255), 0.25 + v) } else { mix(bg, rgb(226, 214, 190), (v - 0.5) * 0.45) };
                    GdipSetSolidFillColor(br, argb(shade, 1.0));
                    GdipFillPolygon(g, br as *mut GpBrush, tri.as_ptr(), 3, FillModeAlternate);
                    // facet edges: a hairline of white; one triangle in nine traced in gold
                    let (edge, wd) = if hash(i, j, 7 + k as u32) > 0.84 { (argb(gold, 0.6), 1.0 * scale) } else { (argb(rgb(255, 255, 255), 0.7), 0.6) };
                    GdipSetPenColor(pen, edge);
                    GdipSetPenWidth(pen, wd);
                    GdipDrawPolygon(g, pen, tri.as_ptr(), 3);
                }
            }
        }
        GdipDeletePen(pen);
        GdipDeleteBrush(br as *mut GpBrush);
        GdipDeleteGraphics(g);
    }
}

/// The background of Sakura and Lagoon: the plain colour with three soft glows, top left, right and bottom. The glows
/// are soft enough to be made at an eighth of the size and stretched: at full size a resize repainted for too long.
unsafe fn tinted(g: *mut windows_sys::Win32::Graphics::GdiPlus::GpGraphics, r: windows_sys::Win32::Foundation::RECT, glows: [u32; 3], argb: impl Fn(u32, f32) -> u32) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    const PARGB32: i32 = 0x000E_200B;
    let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
    let (sw, sh) = ((w / 8).max(2), (h / 8).max(2));
    unsafe {
        let mut bmp: *mut GpBitmap = std::ptr::null_mut();
        let mut small: *mut GpGraphics = std::ptr::null_mut();
        if GdipCreateBitmapFromScan0(sw, sh, 0, PARGB32, std::ptr::null(), &mut bmp) != 0 {
            return;
        }
        if GdipGetImageGraphicsContext(bmp as *mut GpImage, &mut small) != 0 {
            GdipDisposeImage(bmp as *mut GpImage);
            return;
        }
        let (x, y) = (0, 0);
        let (full, g, w, h) = (g, small, sw, sh);
        let mut solid: *mut GpSolidFill = std::ptr::null_mut();
        GdipCreateSolidFill(argb(pal().bg, 1.0), &mut solid);
        GdipFillRectangleI(g, solid as *mut GpBrush, x, y, w, h);
        GdipDeleteBrush(solid as *mut GpBrush);
        for (color, (at_x, at_y)) in glows.into_iter().zip([(0.05, 0.0), (1.0, 0.3), (0.35, 1.05)]) {
            let size = w.max(h) as f32 * 1.2;
            let mut path: *mut GpPath = std::ptr::null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathEllipse(path, x as f32 + w as f32 * at_x - size / 2.0, y as f32 + h as f32 * at_y - size / 2.0, size, size);
            let mut br: *mut GpPathGradient = std::ptr::null_mut();
            GdipCreatePathGradientFromPath(path, &mut br);
            if !br.is_null() {
                GdipSetPathGradientCenterColor(br, argb(color, 0.34));
                let (edge, mut n) = (argb(color, 0.0), 1);
                GdipSetPathGradientSurroundColorsWithCount(br, &edge, &mut n);
                GdipFillPath(g, br as *mut GpBrush, path);
                GdipDeleteBrush(br as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
        GdipDeleteGraphics(g);
        let mut wrap: *mut GpImageAttributes = std::ptr::null_mut();
        GdipCreateImageAttributes(&mut wrap);
        GdipSetImageAttributesWrapMode(wrap, WrapModeTileFlipXY, 0, 0); // no fading toward the edges
        GdipSetInterpolationMode(full, InterpolationModeBilinear);
        GdipSetPixelOffsetMode(full, PixelOffsetModeHalf);
        let (dw, dh) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        GdipDrawImageRectRectI(full, bmp as *mut GpImage, r.left, r.top, dw, dh, 0, 0, sw, sh, UnitPixel, wrap, 0, std::ptr::null_mut());
        GdipDisposeImageAttributes(wrap);
        GdipDisposeImage(bmp as *mut GpImage);
    }
}

/// 0..1 from a lattice point (stable between paints).
pub(super) fn hash(i: i32, j: i32, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

///
/// # Safety
/// `hwnd` must be a valid, live window handle for the duration of this call.
pub unsafe fn set_glass(hwnd: windows_sys::Win32::Foundation::HWND, tint: u32, alpha: Option<u8>) {
    // ACCENT_ENABLE_ACRYLICBLURBEHIND (4) takes an ABGR tint; ACCENT_DISABLED (0) takes the glass away
    let (r, g, b) = (tint & 255, (tint >> 8) & 255, (tint >> 16) & 255);
    match alpha {
        Some(al) => unsafe { set_accent(hwnd, 4, 2, (al as u32) << 24 | b << 16 | g << 8 | r) },
        None => unsafe { set_accent(hwnd, 0, 0, 0) },
    }
}

/// A plain blur of what is behind the window, without acrylic's tint: for a window that paints its own translucent
/// body. `false` takes it away.
///
/// # Safety
/// `hwnd` must be a valid, live window handle for the duration of this call.
pub unsafe fn set_blur(hwnd: windows_sys::Win32::Foundation::HWND, on: bool) {
    unsafe { set_accent(hwnd, if on { 3 } else { 0 }, 0, 0) }; // ACCENT_ENABLE_BLURBEHIND (3)
}

const FROST_W: usize = 96;
const FROST_H: usize = 54;

struct FrostCache {
    path: Option<std::path::PathBuf>,
    stamp: Option<std::time::SystemTime>,
    checked_ms: u64,
    epoch: u64,
    pixels: Option<std::sync::Arc<Vec<u32>>>, // FROST_W * FROST_H RGB pixels (0x00RRGGBB)
}

fn desktop_wallpaper_source() -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut kind = 0u32;
    let mut kind_sz = 4u32;
    let key = wide(r"Control Panel\Desktop");
    let solid = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), wide("BackgroundType").as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut kind).cast(), &mut kind_sz) == 0 && kind == 1
    };
    if solid {
        return None;
    }
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    if unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), wide("WallPaper").as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) } == 0 {
        buf.truncate((len as usize / 2).saturating_sub(1));
        let p = std::path::PathBuf::from(String::from_utf16_lossy(&buf).trim());
        if p.is_file() {
            return Some(p);
        }
    }
    let transcoded = std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"));
    transcoded.filter(|p| p.is_file())
}

fn box_blur_rgb(src: &[u32], w: usize, h: usize, radius: usize) -> Vec<u32> {
    let mut tmp = vec![0u32; w * h];
    let mut out = vec![0u32; w * h];
    let r = radius as isize;
    for y in 0..h {
        for x in 0..w {
            let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
            for dx in -r..=r {
                let nx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                let px = src[y * w + nx];
                sr += (px >> 16) & 255;
                sg += (px >> 8) & 255;
                sb += px & 255;
                n += 1;
            }
            tmp[y * w + x] = ((sr / n) << 16) | ((sg / n) << 8) | (sb / n);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
            for dy in -r..=r {
                let ny = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                let px = tmp[ny * w + x];
                sr += (px >> 16) & 255;
                sg += (px >> 8) & 255;
                sb += px & 255;
                n += 1;
            }
            out[y * w + x] = ((sr / n) << 16) | ((sg / n) << 8) | (sb / n);
        }
    }
    out
}

fn load_frosted_wallpaper(path: &std::path::Path) -> Option<Vec<u32>> {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    const PARGB32: i32 = 0x000E_200B;
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    let mut img: *mut GpImage = std::ptr::null_mut();
    if unsafe { GdipLoadImageFromFile(wide.as_ptr(), &mut img) } != 0 || img.is_null() {
        return None;
    }
    let (mut iw, mut ih) = (0u32, 0u32);
    unsafe {
        GdipGetImageWidth(img, &mut iw);
        GdipGetImageHeight(img, &mut ih);
    }
    let mut pixels = vec![0u32; FROST_W * FROST_H];
    let mut small: *mut GpBitmap = std::ptr::null_mut();
    let mut g: *mut GpGraphics = std::ptr::null_mut();
    let ok = unsafe {
        if GdipCreateBitmapFromScan0(FROST_W as i32, FROST_H as i32, (FROST_W * 4) as i32, PARGB32, pixels.as_mut_ptr().cast(), &mut small) == 0 && !small.is_null() {
            if GdipGetImageGraphicsContext(small as *mut GpImage, &mut g) == 0 && !g.is_null() {
                GdipSetInterpolationMode(g, InterpolationModeBilinear);
                GdipDrawImageRectRectI(g, img, 0, 0, FROST_W as i32, FROST_H as i32, 0, 0, iw as i32, ih as i32, UnitPixel, std::ptr::null(), 0, std::ptr::null_mut());
                GdipDeleteGraphics(g);
                true
            } else {
                false
            }
        } else {
            false
        }
    };
    unsafe {
        if !small.is_null() { GdipDisposeImage(small as *mut GpImage); }
        GdipDisposeImage(img);
    }
    if !ok {
        return None;
    }
    let blurred = box_blur_rgb(&pixels, FROST_W, FROST_H, 5);
    Some(box_blur_rgb(&blurred, FROST_W, FROST_H, 4))
}

fn frosted_wallpaper_pixels() -> Option<(u64, std::sync::Arc<Vec<u32>>)> {
    static CACHE: std::sync::Mutex<Option<FrostCache>> = std::sync::Mutex::new(None);
    static NEXT_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let now = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    let mut guard = CACHE.lock().ok()?;
    if let Some(c) = guard.as_ref() && now.saturating_sub(c.checked_ms) < 2000 {
        return c.pixels.as_ref().map(|px| (c.epoch, std::sync::Arc::clone(px)));
    }
    let path = desktop_wallpaper_source();
    let stamp = path.as_deref().and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
    if let Some(c) = guard.as_mut() && c.path == path && c.stamp == stamp {
        c.checked_ms = now;
        return c.pixels.as_ref().map(|px| (c.epoch, std::sync::Arc::clone(px)));
    }
    let pixels = path.as_deref().and_then(load_frosted_wallpaper).map(std::sync::Arc::new);
    let epoch = NEXT_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = pixels.as_ref().map(|px| (epoch, std::sync::Arc::clone(px)));
    *guard = Some(FrostCache { path, stamp, checked_ms: now, epoch, pixels });
    out
}

/// Paints a frosted Mica-style desktop wallpaper tint into `r` over `dc`, sampling from the window's screen
/// coordinates so text and controls stay 100% opaque without underlying windows bleeding sharp text through.
///
/// # Safety
/// `dc` must be a valid device context and `hwnd` a live window (or null).
pub unsafe fn frosted(dc: windows_sys::Win32::Graphics::Gdi::HDC, hwnd: windows_sys::Win32::Foundation::HWND, r: windows_sys::Win32::Foundation::RECT, strength: f32) {
    use std::cell::RefCell;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows_sys::Win32::Graphics::GdiPlus::*;
    const PARGB32: i32 = 0x000E_200B;
    let (dw, dh) = (r.right - r.left, r.bottom - r.top);
    if dw <= 0 || dh <= 0 || strength <= 0.001 {
        return;
    }
    let Some((epoch, base_px)) = frosted_wallpaper_pixels() else { return };
    let mut pt = POINT { x: r.left, y: r.top };
    let (mx, my, mw, mh) = if !hwnd.is_null() {
        unsafe { ClientToScreen(hwnd, &mut pt) };
        let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !mon.is_null() && unsafe { GetMonitorInfoW(mon, &mut mi) } != 0 {
            (mi.rcMonitor.left, mi.rcMonitor.top, (mi.rcMonitor.right - mi.rcMonitor.left).max(1), (mi.rcMonitor.bottom - mi.rcMonitor.top).max(1))
        } else {
            (0, 0, 1920, 1080)
        }
    } else {
        (0, 0, 1920, 1080)
    };
    let u0 = ((pt.x - mx) as f32 / mw as f32).clamp(0.0, 0.98);
    let v0 = ((pt.y - my) as f32 / mh as f32).clamp(0.0, 0.98);
    let u1 = ((pt.x + dw - mx) as f32 / mw as f32).clamp(u0 + 0.02, 1.0);
    let v1 = ((pt.y + dh - my) as f32 / mh as f32).clamp(v0 + 0.02, 1.0);
    let sx = (u0 * FROST_W as f32).floor() as i32;
    let sy = (v0 * FROST_H as f32).floor() as i32;
    let sw = (((u1 - u0) * FROST_W as f32).ceil() as i32).clamp(1, FROST_W as i32 - sx);
    let sh = (((v1 - v0) * FROST_H as f32).ceil() as i32).clamp(1, FROST_H as i32 - sy);

    let alpha = (strength.clamp(0.0, 1.0) * 255.0).round() as u32;
    struct TlsFrost {
        epoch: u64,
        alpha: u32,
        buf: Box<[u32; FROST_W * FROST_H]>,
        bmp: *mut GpBitmap,
        wrap: *mut GpImageAttributes,
    }
    impl Drop for TlsFrost {
        fn drop(&mut self) {
            unsafe {
                if !self.wrap.is_null() { GdipDisposeImageAttributes(self.wrap); }
                if !self.bmp.is_null() { GdipDisposeImage(self.bmp as *mut GpImage); }
            }
        }
    }
    thread_local! {
        static TLS_FROST: RefCell<Vec<TlsFrost>> = const { RefCell::new(Vec::new()) };
    }
    TLS_FROST.with_borrow_mut(|slots| unsafe {
        let mut idx = slots.iter().position(|s| s.alpha == alpha);
        if idx.is_none() {
            let buf = vec![0u32; FROST_W * FROST_H].into_boxed_slice();
            let buf: Box<[u32; FROST_W * FROST_H]> = buf.try_into().ok().expect("fixed frost size");
            let mut bmp: *mut GpBitmap = std::ptr::null_mut();
            let mut wrap: *mut GpImageAttributes = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(FROST_W as i32, FROST_H as i32, (FROST_W * 4) as i32, PARGB32, buf.as_ptr() as *mut u8, &mut bmp) == 0 && !bmp.is_null() {
                GdipCreateImageAttributes(&mut wrap);
                if !wrap.is_null() {
                    GdipSetImageAttributesWrapMode(wrap, WrapModeTileFlipXY, 0, 0);
                }
                if slots.len() >= 6 { slots.remove(0); }
                slots.push(TlsFrost { epoch: 0, alpha, buf, bmp, wrap });
                idx = Some(slots.len() - 1);
            } else {
                if !bmp.is_null() { GdipDisposeImage(bmp as *mut GpImage); }
                return;
            }
        }
        let slot = &mut slots[idx.unwrap()];
        if slot.epoch != epoch {
            for (dst, &px) in slot.buf.iter_mut().zip(base_px.iter()) {
                let cr = (((px >> 16) & 255) * alpha + 127) / 255;
                let cg = (((px >> 8) & 255) * alpha + 127) / 255;
                let cb = ((px & 255) * alpha + 127) / 255;
                *dst = (alpha << 24) | (cr << 16) | (cg << 8) | cb;
            }
            slot.epoch = epoch;
        }
        let mut g: *mut GpGraphics = std::ptr::null_mut();
        if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
            return;
        }
        GdipSetClipRectI(g, r.left, r.top, dw, dh, CombineModeIntersect);
        GdipSetInterpolationMode(g, InterpolationModeBilinear);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        GdipDrawImageRectRectI(g, slot.bmp as *mut GpImage, r.left, r.top, dw, dh, sx, sy, sw, sh, UnitPixel, slot.wrap, 0, std::ptr::null_mut());
        GdipDeleteGraphics(g);
    });
}

unsafe fn set_accent(hwnd: windows_sys::Win32::Foundation::HWND, state: u32, flags: u32, color: u32) {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    #[repr(C)]
    struct Accent { state: u32, flags: u32, color: u32, anim: u32 }
    #[repr(C)]
    struct Data { attr: u32, data: *mut Accent, size: usize }
    type Swca = unsafe extern "system" fn(windows_sys::Win32::Foundation::HWND, *mut Data) -> i32;
    let u: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let Some(f) = (unsafe { GetProcAddress(GetModuleHandleW(u.as_ptr()), c"SetWindowCompositionAttribute".as_ptr() as *const u8) }) else { return };
    let f: Swca = unsafe { std::mem::transmute(f) };
    let mut a = Accent { state, flags, color, anim: 0 };
    let mut d = Data { attr: 19 /* WCA_ACCENT_POLICY */, data: &mut a, size: std::mem::size_of::<Accent>() };
    unsafe { f(hwnd, &mut d) };
}

