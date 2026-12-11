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
