//! Windows 11 Fluent 토큰과 GDI 프리미티브.
//! 값은 96 DPI 기준이며 호출부에서 배율을 곱해 쓴다.

use std::cell::RefCell;

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC,
    DeleteObject, DrawTextW, FillRect, SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA,
    AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DRAW_TEXT_FORMAT,
    DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HBRUSH, HDC, HFONT,
    OUT_DEFAULT_PRECIS, TRANSPARENT,
};

pub type Rgb = (u8, u8, u8);

// 의미 토큰: 색을 직접 쓰지 않고 여기만 바꾼다. 값은 Windows 11 라이트 테마 기준.
pub const SURFACE: Rgb = (0xF3, 0xF3, 0xF3);
pub const CARD: Rgb = (0xFF, 0xFF, 0xFF);
pub const CARD_HOVER: Rgb = (0xFA, 0xFA, 0xFA);
pub const SUBTLE: Rgb = (0xEC, 0xEC, 0xEC);
pub const SUBTLE_STRONG: Rgb = (0xDD, 0xDD, 0xDD);
pub const CONTROL: Rgb = (0xFD, 0xFD, 0xFD);
pub const CONTROL_HOVER: Rgb = (0xF6, 0xF6, 0xF6);
pub const CONTROL_PRESSED: Rgb = (0xF0, 0xF0, 0xF0);
pub const BORDER: Rgb = (0xE5, 0xE5, 0xE5);
pub const BORDER_STRONG: Rgb = (0xD6, 0xD6, 0xD6);
pub const TEXT: Rgb = (0x1A, 0x1A, 0x1A);
pub const TEXT_SECONDARY: Rgb = (0x5E, 0x5E, 0x5E);
pub const TEXT_DISABLED: Rgb = (0x9A, 0x9A, 0x9A);
pub const ACCENT: Rgb = (0x00, 0x5F, 0xB8);
pub const ACCENT_SOFT: Rgb = (0xE8, 0xF1, 0xFB);
pub const ACCENT_TEXT: Rgb = (0xFF, 0xFF, 0xFF);
pub const ERROR: Rgb = (0xC4, 0x2B, 0x1C);

pub fn cref(c: Rgb) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

pub fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

pub fn inset(r: RECT, d: i32) -> RECT {
    rect(r.left + d, r.top + d, r.right - d, r.bottom - d)
}

pub fn width(r: RECT) -> i32 {
    (r.right - r.left).max(0)
}

pub fn height(r: RECT) -> i32 {
    (r.bottom - r.top).max(0)
}

pub fn fill(hdc: HDC, r: RECT, color: Rgb) {
    if width(r) <= 0 || height(r) <= 0 {
        return;
    }
    let Some(brush) = brush(color) else {
        return;
    };
    unsafe {
        FillRect(hdc, &r, brush);
    }
}

/// 색별 브러시 캐시. 프레임마다 CreateSolidBrush/DeleteObject를 반복하지 않는다.
fn brush(color: Rgb) -> Option<HBRUSH> {
    let key = color_key(color);
    BRUSHES.with(|slot| {
        let mut cache = slot.borrow_mut();
        if let Some((_, found)) = cache.iter().find(|(k, _)| *k == key) {
            return Some(*found);
        }
        let created = unsafe { CreateSolidBrush(cref(color)) };
        if created.is_invalid() {
            return None;
        }
        cache.push((key, created));
        Some(created)
    })
}

fn color_key(color: Rgb) -> u32 {
    ((color.0 as u32) << 16) | ((color.1 as u32) << 8) | color.2 as u32
}

/// 모서리를 부드럽게 깎은 채움. 안쪽은 직사각형으로, 네 모서리만 알파 마스크로 덮는다.
pub fn round_fill(hdc: HDC, r: RECT, radius: i32, color: Rgb) {
    let w = width(r);
    let h = height(r);
    if w <= 0 || h <= 0 {
        return;
    }
    let radius = radius.min(w / 2).min(h / 2);
    if radius <= 0 {
        fill(hdc, r, color);
        return;
    }

    fill(
        hdc,
        rect(r.left + radius, r.top, r.right - radius, r.bottom),
        color,
    );
    fill(
        hdc,
        rect(r.left, r.top + radius, r.left + radius, r.bottom - radius),
        color,
    );
    fill(
        hdc,
        rect(r.right - radius, r.top + radius, r.right, r.bottom - radius),
        color,
    );

    for (mirror_x, mirror_y) in [(false, false), (true, false), (false, true), (true, true)] {
        corner(hdc, r, radius, color, None, mirror_x, mirror_y);
    }
}

/// 1px 테두리와 채움. 모서리는 테두리·본문 두 색을 담은 마스크 하나로 한 번에 칠한다.
pub fn round_frame(hdc: HDC, r: RECT, radius: i32, border: Rgb, body: Rgb) {
    let w = width(r);
    let h = height(r);
    if w < 3 || h < 3 {
        fill(hdc, r, border);
        return;
    }
    let radius = radius.min(w / 2).min(h / 2);
    if radius <= 0 {
        fill(hdc, r, border);
        fill(hdc, inset(r, 1), body);
        return;
    }

    let t = 1;
    fill(
        hdc,
        rect(r.left + radius, r.top, r.right - radius, r.bottom),
        body,
    );
    fill(
        hdc,
        rect(r.left, r.top + radius, r.left + radius, r.bottom - radius),
        body,
    );
    fill(
        hdc,
        rect(r.right - radius, r.top + radius, r.right, r.bottom - radius),
        body,
    );

    fill(
        hdc,
        rect(r.left + radius, r.top, r.right - radius, r.top + t),
        border,
    );
    fill(
        hdc,
        rect(r.left + radius, r.bottom - t, r.right - radius, r.bottom),
        border,
    );
    fill(
        hdc,
        rect(r.left, r.top + radius, r.left + t, r.bottom - radius),
        border,
    );
    fill(
        hdc,
        rect(r.right - t, r.top + radius, r.right, r.bottom - radius),
        border,
    );

    for (mirror_x, mirror_y) in [(false, false), (true, false), (false, true), (true, true)] {
        corner(hdc, r, radius, border, Some(body), mirror_x, mirror_y);
    }
}

/// 높이의 절반을 반지름으로 쓰는 알약 모양.
pub fn pill(hdc: HDC, r: RECT, color: Rgb) {
    round_fill(hdc, r, height(r) / 2, color);
}

/// 모서리 하나를 4×4 슈퍼샘플 알파 마스크로 덮는다.
/// inner가 있으면 테두리(outer)와 본문(inner)을 한 마스크로 같이 칠한다.
/// 마스크는 (반지름, 색 두 개, 방향)으로 재사용한다.
fn corner(
    hdc: HDC,
    r: RECT,
    radius: i32,
    outer: Rgb,
    inner: Option<Rgb>,
    mirror_x: bool,
    mirror_y: bool,
) {
    let size = radius;
    let key = (
        size,
        color_key(outer),
        inner.map(color_key).unwrap_or(u32::MAX),
        (mirror_x as u8) | ((mirror_y as u8) << 1),
    );

    CACHE.with(|slot| {
        let mut cache = slot.borrow_mut();
        if !cache.iter().any(|(k, _)| *k == key) {
            match build_mask(size, outer, inner, mirror_x, mirror_y) {
                Some(mask) => cache.push((key, mask)),
                None => return,
            }
        }
        let Some((_, mask)) = cache.iter().find(|(k, _)| *k == key) else {
            return;
        };

        let left = if mirror_x { r.right - size } else { r.left };
        let top = if mirror_y { r.bottom - size } else { r.top };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let _ = AlphaBlend(hdc, left, top, size, size, mask.dc, 0, 0, size, size, blend);
        }
    });
}

struct Mask {
    dc: HDC,
    bitmap: HBITMAP,
}

thread_local! {
    /// (반지름, 색, 방향)별 모서리 마스크. 그리기 스레드에서만 쓴다.
    static CACHE: RefCell<Vec<((i32, u32, u32, u8), Mask)>> = const { RefCell::new(Vec::new()) };
    /// 색별 단색 브러시.
    static BRUSHES: RefCell<Vec<(u32, HBRUSH)>> = const { RefCell::new(Vec::new()) };
}

fn build_mask(
    size: i32,
    outer: Rgb,
    inner: Option<Rgb>,
    mirror_x: bool,
    mirror_y: bool,
) -> Option<Mask> {
    let mut bits = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let cx = if mirror_x { size - 1 - x } else { x };
            let cy = if mirror_y { size - 1 - y } else { y };
            let (coverage, body) = corner_coverage(cx, cy, size);
            if coverage <= 0.0 {
                continue;
            }
            let (r0, g0, b0) = match inner {
                Some(body_color) => (
                    outer.0 as f32 * (1.0 - body) + body_color.0 as f32 * body,
                    outer.1 as f32 * (1.0 - body) + body_color.1 as f32 * body,
                    outer.2 as f32 * (1.0 - body) + body_color.2 as f32 * body,
                ),
                None => (outer.0 as f32, outer.1 as f32, outer.2 as f32),
            };
            let i = ((y * size + x) * 4) as usize;
            bits[i] = (b0 * coverage) as u8;
            bits[i + 1] = (g0 * coverage) as u8;
            bits[i + 2] = (r0 * coverage) as u8;
            bits[i + 3] = (255.0 * coverage) as u8;
        }
    }

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut raw: *mut core::ffi::c_void = std::ptr::null_mut();
    unsafe {
        let Ok(bitmap) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut raw, None, 0) else {
            return None;
        };
        if raw.is_null() {
            let _ = DeleteObject(bitmap.into());
            return None;
        }
        std::ptr::copy_nonoverlapping(bits.as_ptr(), raw as *mut u8, bits.len());

        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            let _ = DeleteObject(bitmap.into());
            return None;
        }
        SelectObject(dc, bitmap.into());
        Some(Mask { dc, bitmap })
    }
}

/// 모서리에서 (0,0)이 바깥 꼭짓점, 원의 중심은 (size, size).
/// 반환값은 (도형 안 비율, 테두리를 뺀 본문 비율).
fn corner_coverage(x: i32, y: i32, size: i32) -> (f32, f32) {
    const STEPS: i32 = 4;
    let radius = size as f32;
    let inner = (radius - 1.0).max(0.0);
    let mut hits = 0;
    let mut body = 0;
    for sy in 0..STEPS {
        for sx in 0..STEPS {
            let px = x as f32 + (sx as f32 + 0.5) / STEPS as f32;
            let py = y as f32 + (sy as f32 + 0.5) / STEPS as f32;
            let dx = radius - px;
            let dy = radius - py;
            let d2 = dx * dx + dy * dy;
            if d2 <= radius * radius {
                hits += 1;
            }
            if d2 <= inner * inner {
                body += 1;
            }
        }
    }
    let total = (STEPS * STEPS) as f32;
    (hits as f32 / total, body as f32 / total)
}

pub struct Fonts {
    pub body: HFONT,
    pub bold: HFONT,
}

impl Fonts {
    /// px는 96 DPI 기준 픽셀 높이. Segoe UI는 클리어타입으로 그린다.
    pub fn new(px: i32) -> Self {
        Self {
            body: make_font(px, FW_NORMAL.0 as i32),
            bold: make_font(px, FW_SEMIBOLD.0 as i32),
        }
    }
}

fn make_font(px: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("Segoe UI"),
        )
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.body.into());
            let _ = DeleteObject(self.bold.into());
        }
    }
}

pub const TEXT_LEFT: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(DT_LEFT.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_NOPREFIX.0);
pub const TEXT_ELLIPSIS: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(TEXT_LEFT.0 | DT_END_ELLIPSIS.0);
pub const TEXT_RIGHT: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(TEXT_LEFT.0 | DT_RIGHT.0 | DT_SINGLELINE.0 | DT_VCENTER.0);
pub const TEXT_CENTER: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(TEXT_LEFT.0 | DT_CENTER.0 | DT_SINGLELINE.0 | DT_VCENTER.0);

pub const TEXT_CENTER_ELLIPSIS: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(TEXT_CENTER.0 | DT_END_ELLIPSIS.0);

pub fn text(hdc: HDC, r: RECT, s: &str, font: HFONT, color: Rgb, flags: DRAW_TEXT_FORMAT) {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    let mut rc = r;
    unsafe {
        let old = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, cref(color));
        DrawTextW(hdc, &mut wide, &mut rc, flags);
        SelectObject(hdc, old);
    }
}

/// 텍스트 폭 측정(DT_CALCRECT) — 배치 계산용.
pub fn measure(hdc: HDC, s: &str, font: HFONT) -> i32 {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    let mut rc = rect(0, 0, 0, 0);
    unsafe {
        let old = SelectObject(hdc, font.into());
        DrawTextW(hdc, &mut wide, &mut rc, DT_CALCRECT);
        SelectObject(hdc, old);
    }
    rc.right
}

/// 창 모서리를 Windows 11 기본 라운드로 깎고 테두리 강조선을 없앤다.
/// Windows 10 이하에서는 호출이 실패하므로 그대로 둔다.
pub fn round_window(hwnd: HWND) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE,
    };

    unsafe {
        let preference: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let border: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

/// Fluent 아이콘 폰트를 프로세스 전용으로 등록한다. 파일은 실행 시 임시 위치에 푼다.
pub fn install_icon_font() {
    use windows::core::HSTRING;
    use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FR_PRIVATE};

    const BYTES: &[u8] = include_bytes!("../../assets/FluentSystemIcons-Regular.ttf");
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = std::path::PathBuf::from(base).join("ovl");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("fluent-icons.ttf");
    if std::fs::metadata(&path)
        .map(|meta| meta.len() != BYTES.len() as u64)
        .unwrap_or(true)
    {
        let _ = std::fs::write(&path, BYTES);
    }
    let wide = HSTRING::from(path.to_string_lossy().as_ref());
    unsafe {
        AddFontResourceExW(&wide, FR_PRIVATE, None);
    }
}

pub fn icon_font(px: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("FluentSystemIcons-Regular"),
        )
    }
}

/// 파일 아이콘(ico/exe/png)을 알파 블렌딩으로 그린다.
pub fn draw_icon_image(hdc: HDC, dest: RECT, path: &str) -> bool {
    let side = width(dest).max(16) as u32;
    let Some((rgba, w, h)) = crate::launcher::icon_rgba(path, side) else {
        return false;
    };
    if w == 0 || h == 0 {
        return false;
    }

    let mut bits = vec![0u8; (w * h * 4) as usize];
    for i in (0..rgba.len()).step_by(4) {
        let alpha = rgba[i + 3] as u32;
        bits[i] = ((rgba[i + 2] as u32 * alpha) / 255) as u8;
        bits[i + 1] = ((rgba[i + 1] as u32 * alpha) / 255) as u8;
        bits[i + 2] = ((rgba[i] as u32 * alpha) / 255) as u8;
        bits[i + 3] = alpha as u8;
    }

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut raw: *mut core::ffi::c_void = std::ptr::null_mut();
    unsafe {
        let Ok(bitmap) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut raw, None, 0) else {
            return false;
        };
        if raw.is_null() {
            let _ = DeleteObject(bitmap.into());
            return false;
        }
        std::ptr::copy_nonoverlapping(bits.as_ptr(), raw as *mut u8, bits.len());

        let mem = CreateCompatibleDC(Some(hdc));
        let old = SelectObject(mem, bitmap.into());
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = AlphaBlend(
            hdc, dest.left, dest.top, w as i32, h as i32, mem, 0, 0, w as i32, h as i32, blend,
        );
        SelectObject(mem, old);
        let _ = DeleteDC(mem);
        let _ = DeleteObject(bitmap.into());
    }
    true
}
