//! Windows 95 Classic 토큰과 GDI 프리미티브.
//! 값은 96 DPI 기준이며 호출부에서 배율을 곱해 쓴다.

use windows::core::w;
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, FillRect,
    SelectObject, SetBkMode, SetTextColor, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, HDC, HFONT, NONANTIALIASED_QUALITY,
    OUT_DEFAULT_PRECIS, TRANSPARENT,
};

pub type Rgb = (u8, u8, u8);

// 의미 토큰: 색을 직접 쓰지 않고 여기만 바꾼다.
pub const FACE: Rgb = (0xC0, 0xC0, 0xC0);
pub const RAISED_LIGHT: Rgb = (0xDF, 0xDF, 0xDF);
pub const HIGHLIGHT: Rgb = (0xFF, 0xFF, 0xFF);
pub const SHADOW: Rgb = (0x80, 0x80, 0x80);
pub const DARK: Rgb = (0x00, 0x00, 0x00);
pub const FIELD: Rgb = (0xFF, 0xFF, 0xFF);
pub const TEXT: Rgb = (0x00, 0x00, 0x00);
pub const DISABLED: Rgb = (0x56, 0x56, 0x56);
pub const CAPTION: Rgb = (0x00, 0x00, 0x80);
pub const CAPTION_TEXT: Rgb = (0xFF, 0xFF, 0xFF);
pub const INACTIVE_CAPTION: Rgb = (0x80, 0x80, 0x80);
pub const SELECTION: Rgb = (0x00, 0x00, 0x80);
pub const SELECTION_TEXT: Rgb = (0xFF, 0xFF, 0xFF);
pub const FOCUS: Rgb = (0x00, 0x00, 0x00);
pub const ERROR: Rgb = (0x80, 0x00, 0x00);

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
    unsafe {
        let brush = CreateSolidBrush(cref(color));
        FillRect(hdc, &r, brush);
        let _ = DeleteObject(brush.into());
    }
}

/// 돌출 비벨: 바깥 하이라이트/검정, 안쪽 밝은 회색/그림자.
pub fn raised(hdc: HDC, r: RECT, t: i32) {
    let inner = inset(r, t);
    fill(hdc, rect(r.left, r.top, r.right, r.top + t), HIGHLIGHT);
    fill(hdc, rect(r.left, r.top, r.left + t, r.bottom), HIGHLIGHT);
    fill(hdc, rect(r.left, r.bottom - t, r.right, r.bottom), DARK);
    fill(hdc, rect(r.right - t, r.top, r.right, r.bottom), DARK);
    fill(
        hdc,
        rect(inner.left, inner.top, inner.right, inner.top + t),
        RAISED_LIGHT,
    );
    fill(
        hdc,
        rect(inner.left, inner.top, inner.left + t, inner.bottom),
        RAISED_LIGHT,
    );
    fill(
        hdc,
        rect(inner.left, inner.bottom - t, inner.right, inner.bottom),
        SHADOW,
    );
    fill(
        hdc,
        rect(inner.right - t, inner.top, inner.right, inner.bottom),
        SHADOW,
    );
}

/// 눌린 비벨: 광원이 뒤집힌다.
pub fn pressed(hdc: HDC, r: RECT, t: i32) {
    fill(hdc, rect(r.left, r.top, r.right, r.top + t), SHADOW);
    fill(hdc, rect(r.left, r.top, r.left + t, r.bottom), SHADOW);
    fill(
        hdc,
        rect(r.left, r.bottom - t, r.right, r.bottom),
        HIGHLIGHT,
    );
    fill(hdc, rect(r.right - t, r.top, r.right, r.bottom), HIGHLIGHT);
}

/// 음각 입력창 테두리.
pub fn sunken(hdc: HDC, r: RECT, t: i32) {
    fill(hdc, rect(r.left, r.top, r.right, r.top + t), SHADOW);
    fill(hdc, rect(r.left, r.top, r.left + t, r.bottom), SHADOW);
    fill(
        hdc,
        rect(r.left, r.bottom - t, r.right, r.bottom),
        HIGHLIGHT,
    );
    fill(hdc, rect(r.right - t, r.top, r.right, r.bottom), HIGHLIGHT);
}

/// 그룹 박스 테두리(음각 1px, 라벨이 윗변을 끊는다).
pub fn etched(hdc: HDC, r: RECT, t: i32) {
    fill(hdc, rect(r.left, r.top, r.right, r.top + t), SHADOW);
    fill(hdc, rect(r.left, r.top, r.left + t, r.bottom), SHADOW);
    fill(
        hdc,
        rect(r.left, r.bottom - t, r.right, r.bottom),
        HIGHLIGHT,
    );
    fill(hdc, rect(r.right - t, r.top, r.right, r.bottom), HIGHLIGHT);
}

pub struct Fonts {
    pub body: HFONT,
    pub bold: HFONT,
}

impl Fonts {
    /// px는 96 DPI 기준 픽셀 높이. Gulim은 9 pt(12 px)에서 비트맵 글리프가 살아난다.
    pub fn new(px: i32) -> Self {
        Self {
            body: make_font(px, FW_NORMAL.0 as i32),
            bold: make_font(px, FW_BOLD.0 as i32),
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
            NONANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("Gulim"),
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

/// 레거시 '음각' 텍스트: 밝은 그림자 뒤에 회색 글자.
pub fn etched_text(hdc: HDC, r: RECT, s: &str, font: HFONT) {
    let shadow = rect(r.left + 1, r.top + 1, r.right + 1, r.bottom + 1);
    text(hdc, shadow, s, font, HIGHLIGHT, TEXT_LEFT);
    text(hdc, r, s, font, DISABLED, TEXT_LEFT);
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
            NONANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("FluentSystemIcons-Regular"),
        )
    }
}

/// 파일 아이콘(ico/exe/png)을 알파 블렌딩으로 그린다.
pub fn draw_icon_image(hdc: HDC, dest: RECT, path: &str) -> bool {
    use windows::Win32::Graphics::Gdi::{
        AlphaBlend, CreateDIBSection, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
        BLENDFUNCTION, DIB_RGB_COLORS,
    };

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
