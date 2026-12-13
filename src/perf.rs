use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy)]
pub struct Memory {
    pub used_gb: f32,
    pub total_gb: f32,
    pub percent: f32,
}

pub fn memory() -> Option<Memory> {
    unsafe {
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut status).is_err() {
            return None;
        }
        let gb = 1024.0 * 1024.0 * 1024.0;
        let total = status.ullTotalPhys as f64 / gb;
        let available = status.ullAvailPhys as f64 / gb;
        Some(Memory {
            used_gb: (total - available) as f32,
            total_gb: total as f32,
            percent: status.dwMemoryLoad as f32,
        })
    }
}

pub fn memory_percent() -> Option<f32> {
    memory().map(|m| m.percent)
}

fn ticks(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

/// Kernel time already includes idle time, so busy = kernel + user.
fn read_times() -> Option<(u64, u64)> {
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()?;
        Some((ticks(&idle), ticks(&kernel) + ticks(&user)))
    }
}

pub struct CpuSampler {
    idle: u64,
    total: u64,
}

impl CpuSampler {
    pub fn new() -> Self {
        let mut sampler = Self { idle: 0, total: 0 };
        if let Some((idle, total)) = read_times() {
            sampler.idle = idle;
            sampler.total = total;
        }
        sampler
    }

    pub fn percent(&mut self) -> f32 {
        let Some((idle, total)) = read_times() else {
            return 0.0;
        };
        let idle_delta = idle.saturating_sub(self.idle);
        let total_delta = total.saturating_sub(self.total);
        self.idle = idle;
        self.total = total;
        if total_delta == 0 {
            return 0.0;
        }
        let busy = total_delta.saturating_sub(idle_delta.min(total_delta));
        (busy as f32 / total_delta as f32) * 100.0
    }
}

/// Sums the 3D engine utilisation of every process via PDH's `GPU Engine` counters.
pub struct GpuSampler {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    valid: bool,
}

impl GpuSampler {
    pub fn new() -> Self {
        unsafe {
            let mut query = PDH_HQUERY::default();
            let mut counter = PDH_HCOUNTER::default();
            let mut valid = PdhOpenQueryW(None, 0, &mut query) == 0;
            if valid {
                valid = PdhAddEnglishCounterW(
                    query,
                    w!("\\GPU Engine(*)\\Utilization Percentage"),
                    0,
                    &mut counter,
                ) == 0;
            }
            if valid {
                let _ = PdhCollectQueryData(query);
            } else {
                let _ = PdhCloseQuery(query);
            }
            Self {
                query,
                counter,
                valid,
            }
        }
    }

    pub fn percent(&mut self) -> Option<f32> {
        if !self.valid {
            return None;
        }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut size = 0u32;
            let mut count = 0u32;
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut size,
                &mut count,
                None,
            );
            if status != PDH_MORE_DATA || size == 0 || count == 0 {
                return None;
            }

            let mut buffer = vec![0u8; size as usize];
            let items = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut size,
                &mut count,
                Some(items),
            ) != 0
            {
                return None;
            }

            let slice = std::slice::from_raw_parts(items, count as usize);
            let mut sum = 0.0f32;
            for item in slice {
                let name = item.szName.to_string().unwrap_or_default();
                if name.contains("engtype_3D") && item.FmtValue.CStatus == 0 {
                    sum += item.FmtValue.Anonymous.doubleValue as f32;
                }
            }
            Some(sum.min(100.0))
        }
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        if self.valid {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub fps: f32,
    pub frame_ms: f32,
}

/// Reads frame stats out of RTSS' shared memory. Needs RTSS running; never injected by us.
pub struct Rtss {
    map: Option<(HANDLE, MEMORY_MAPPED_VIEW_ADDRESS)>,
    last_try: Option<Instant>,
}

const RTSS_SIGNATURE: u32 = 0x5353_5452; // "RTSS"

unsafe fn read_u32(base: *const u8, offset: usize) -> u32 {
    std::ptr::read_unaligned(base.add(offset) as *const u32)
}

impl Rtss {
    pub fn new() -> Self {
        Self {
            map: None,
            last_try: None,
        }
    }

    fn ensure(&mut self) {
        if self.map.is_some() {
            return;
        }
        if let Some(last) = self.last_try {
            if last.elapsed() < Duration::from_secs(5) {
                return;
            }
        }
        self.last_try = Some(Instant::now());
        unsafe {
            let Ok(handle) = OpenFileMappingW(FILE_MAP_READ.0, false, w!("RTSSSharedMemoryV2"))
            else {
                return;
            };
            match MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0) {
                view if !view.Value.is_null() => self.map = Some((handle, view)),
                _ => {
                    let _ = CloseHandle(handle);
                }
            }
        }
    }

    pub fn sample(&mut self, pid: u32) -> Option<Frame> {
        self.ensure();
        let (_, view) = self.map.as_ref()?;
        unsafe {
            let base = view.Value as *const u8;
            if read_u32(base, 0) != RTSS_SIGNATURE {
                self.map = None;
                return None;
            }

            let entry_size = read_u32(base, 8) as usize;
            let array_offset = read_u32(base, 12) as usize;
            let array_size = read_u32(base, 16);
            // App entries: pid, name[260], flags, time0, time1, frames, frame time.
            if entry_size < 284 || array_size == 0 || array_size > 4096 {
                return None;
            }

            let mut best: Option<(u32, f32, f32, bool)> = None;
            for index in 0..array_size as usize {
                let entry = base.add(array_offset + index * entry_size);
                let entry_pid = read_u32(entry, 0);
                let time0 = read_u32(entry, 268);
                let time1 = read_u32(entry, 272);
                let frames = read_u32(entry, 276);
                let frame_time = read_u32(entry, 280);
                if frames == 0 || time1 <= time0 {
                    continue;
                }

                let fps = frames as f32 * 1000.0 / (time1 - time0) as f32;
                let frame_ms = if frame_time > 0 {
                    frame_time as f32 / 1000.0
                } else {
                    (time1 - time0) as f32 / frames as f32
                };
                let is_target = entry_pid == pid;

                let replace = match best {
                    None => true,
                    Some((_, _, _, true)) => false,
                    Some(_) => is_target,
                };
                if replace {
                    best = Some((frames, fps, frame_ms, is_target));
                }
                if is_target {
                    break;
                }
            }

            best.map(|(_, fps, frame_ms, _)| Frame { fps, frame_ms })
        }
    }
}

impl Drop for Rtss {
    fn drop(&mut self) {
        if let Some((handle, view)) = self.map.take() {
            unsafe {
                let _ = UnmapViewOfFile(view);
                let _ = CloseHandle(handle);
            }
        }
    }
}
