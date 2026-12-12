use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub label: String,
    #[serde(default)]
    pub icon: String,
    pub target: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub workdir: String,
    #[serde(default)]
    pub run_as_admin: bool,
}

impl Entry {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            label: String::new(),
            icon: "play".into(),
            target: String::new(),
            args: String::new(),
            workdir: String::new(),
            run_as_admin: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Preset {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub render: Option<String>,
    #[serde(default)]
    pub render_name: String,
    #[serde(default)]
    pub capture: Option<String>,
    #[serde(default)]
    pub capture_name: String,
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub presets: Vec<Preset>,
    #[serde(default = "yes")]
    pub only_in_game: bool,
    #[serde(default)]
    pub hidden_capture: Vec<String>,
    #[serde(default)]
    pub hidden_render: Vec<String>,
}

fn one() -> u32 {
    1
}

fn yes() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
            presets: Vec::new(),
            only_in_game: true,
            hidden_capture: Vec::new(),
            hidden_render: Vec::new(),
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("ovl").join("config.json")
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let temp = path.with_extension("json.tmp");
        if std::fs::write(&temp, text).is_ok() {
            let _ = std::fs::rename(&temp, &path);
        }
    }

    pub fn next_id(&self) -> u64 {
        self.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn pick_file() -> Option<String> {
    use windows::core::{w, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let mut buffer = [0u16; 1024];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrFilter: w!("모든 파일\0*.*\0"),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..end]))
}

pub fn pick_icon() -> Option<String> {
    use windows::core::{w, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let mut buffer = [0u16; 1024];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrFilter: w!(
            "아이콘 (*.ico;*.exe;*.png;*.bmp)\0*.ico;*.exe;*.png;*.bmp\0모든 파일\0*.*\0"
        ),
        lpstrTitle: w!("아이콘 선택"),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..end]))
}

/// 아이콘 소스(.ico 파일, exe/dll의 내장 아이콘, 이미지)를 RGBA 픽셀로 읽는다.
pub fn icon_rgba(path: &str, size: u32) -> Option<(Vec<u8>, u32, u32)> {
    use windows::core::{HSTRING, Interface};
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
    };

    let side = size.clamp(16, 256);
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let owned = hr.is_ok();
        let result = (|| -> Option<(Vec<u8>, u32, u32)> {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
            let bitmap = factory
                .GetImage(
                    SIZE {
                        cx: side as i32,
                        cy: side as i32,
                    },
                    SIIGBF_BIGGERSIZEOK,
                )
                .ok()?;

            let mut info = BITMAP::default();
            let copied = GetObjectW(
                HGDIOBJ(bitmap.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut info as *mut _ as *mut _),
            );
            if copied == 0 {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                return None;
            }

            let width = info.bmWidth.max(1) as u32;
            let height = info.bmHeight.max(1) as u32;
            let mut header = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut buffer = vec![0u8; (width * height * 4) as usize];
            let dc = GetDC(None);
            let lines = GetDIBits(
                dc,
                bitmap,
                0,
                height,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut header,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            if lines == 0 {
                return None;
            }

            let mut opaque = true;
            for pixel in buffer.chunks_exact_mut(4) {
                let (b, g, r, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
                pixel[0] = r;
                pixel[1] = g;
                pixel[2] = b;
                if a != 0 {
                    opaque = false;
                }
            }
            if opaque {
                for pixel in buffer.chunks_exact_mut(4) {
                    pixel[3] = 255;
                }
            }
            Some((buffer, width, height))
        })();
        if owned {
            CoUninitialize();
        }
        result
    }
}

pub fn launch(entry: &Entry) -> Result<(), String> {
    if entry.target.trim().is_empty() {
        return Err("대상이 비어 있습니다".into());
    }

    let target = wide(&entry.target);
    let args = wide(&entry.args);
    let workdir = wide(&entry.workdir);

    let verb = if entry.run_as_admin {
        windows::core::w!("runas")
    } else {
        PCWSTR::null()
    };
    let params = if entry.args.trim().is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(args.as_ptr())
    };
    let directory = if entry.workdir.trim().is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(workdir.as_ptr())
    };

    unsafe {
        let result = ShellExecuteW(
            None,
            verb,
            PCWSTR(target.as_ptr()),
            params,
            directory,
            SW_SHOWNORMAL,
        );
        if result.0 as isize <= 32 {
            Err(format!("실행 실패 (코드 {})", result.0 as isize))
        } else {
            Ok(())
        }
    }
}

pub fn icon_source(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if trimmed.len() < 4 || !(trimmed.contains('\\') || trimmed.contains('/')) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    const EXTS: [&str; 4] = [".ico", ".exe", ".dll", ".png"];
    if EXTS.iter().any(|ext| lower.ends_with(ext)) {
        Some(trimmed)
    } else {
        None
    }
}