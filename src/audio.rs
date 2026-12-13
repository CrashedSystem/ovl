use std::sync::Once;

use windows::core::{Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eMultimedia, eRender, EDataFlow, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

/// Undocumented, but stable since Vista: the shell's default-endpoint setter.
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// Index of `IPolicyConfig::SetDefaultEndpoint` in its vtable.
const SET_DEFAULT_ENDPOINT_SLOT: usize = 13;

type SetDefaultEndpoint =
    unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> windows::core::HRESULT;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Render,
    Capture,
}

impl Flow {
    fn raw(self) -> EDataFlow {
        match self {
            Flow::Render => eRender,
            Flow::Capture => eCapture,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

fn ensure_com() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        // RPC_E_CHANGED_MODE means another thread already initialised COM.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    });
}

unsafe fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
    s
}

unsafe fn enumerator() -> Option<IMMDeviceEnumerator> {
    ensure_com();
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
}

unsafe fn device_name(device: &IMMDevice) -> String {
    let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
        return String::new();
    };
    let Ok(mut value) = store.GetValue(&PKEY_Device_FriendlyName) else {
        return String::new();
    };
    let name = match PropVariantToStringAlloc(&value) {
        Ok(p) => take_pwstr(p),
        Err(_) => String::new(),
    };
    let _ = PropVariantClear(&mut value);
    name
}

pub fn list_devices(flow: Flow) -> Vec<Device> {
    unsafe {
        let Some(enumerator) = enumerator() else {
            return Vec::new();
        };

        let default_id = match enumerator.GetDefaultAudioEndpoint(flow.raw(), eConsole) {
            Ok(device) => match device.GetId() {
                Ok(p) => take_pwstr(p),
                Err(_) => String::new(),
            },
            Err(_) => String::new(),
        };

        let Ok(collection) = enumerator.EnumAudioEndpoints(flow.raw(), DEVICE_STATE_ACTIVE) else {
            return Vec::new();
        };
        let count = collection.GetCount().unwrap_or(0);

        let mut devices = Vec::with_capacity(count as usize);
        for index in 0..count {
            let Ok(device) = collection.Item(index) else {
                continue;
            };
            let Ok(id) = device.GetId() else {
                continue;
            };
            let id = take_pwstr(id);
            let name = device_name(&device);
            devices.push(Device {
                is_default: id == default_id,
                name: if name.is_empty() {
                    "이름 없음".into()
                } else {
                    name
                },
                id,
            });
        }
        devices
    }
}

/// Switches the system default endpoint for console, multimedia and communications roles.
pub fn set_default_device(id: &str) -> Result<(), String> {
    unsafe {
        ensure_com();
        let object: windows::core::IUnknown =
            CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
                .map_err(|e| format!("정책 개체 생성 실패: {e}"))?;
        let raw = object.as_raw();
        let vtable = *(raw as *const *const usize);

        // IUnknown is not necessarily the vtable we want, so query the real interface first.
        type QueryInterface = unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *const GUID,
            *mut *mut core::ffi::c_void,
        ) -> windows::core::HRESULT;
        let query: QueryInterface = std::mem::transmute(*vtable);
        let mut policy: *mut core::ffi::c_void = std::ptr::null_mut();
        let hr = query(raw, &IID_IPOLICY_CONFIG, &mut policy);
        if hr.0 != 0 || policy.is_null() {
            return Err(format!("IPolicyConfig 조회 실패: {hr:?}"));
        }

        let policy_vtable = *(policy as *const *const usize);
        let set_default: SetDefaultEndpoint =
            std::mem::transmute(*policy_vtable.add(SET_DEFAULT_ENDPOINT_SLOT));

        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        let mut result = Ok(());
        for role in [0, 1, 2] {
            let hr = set_default(policy, PCWSTR(wide.as_ptr()), role);
            crate::log_line(&format!("set_default role={role} hr={hr:?}"));
            if hr.0 != 0 {
                result = Err(format!("전환 실패 (role {role}): {hr:?}"));
                break;
            }
        }

        // Release the queried interface.
        type Release = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;
        let release: Release = std::mem::transmute(*policy_vtable.add(2));
        release(policy);

        result
    }
}

unsafe fn endpoint_volume(flow: Flow) -> Option<IAudioEndpointVolume> {
    let enumerator = enumerator()?;
    let device = enumerator
        .GetDefaultAudioEndpoint(flow.raw(), eMultimedia)
        .ok()?;
    device.Activate(CLSCTX_ALL, None).ok()
}

pub fn volume(flow: Flow) -> Option<(f32, bool)> {
    unsafe {
        let volume = endpoint_volume(flow)?;
        let level = volume.GetMasterVolumeLevelScalar().ok()?;
        let muted = volume.GetMute().ok()?.as_bool();
        Some((level, muted))
    }
}

pub fn set_volume(flow: Flow, level: f32) {
    unsafe {
        if let Some(volume) = endpoint_volume(flow) {
            let _ = volume.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null());
        }
    }
}

pub fn set_mute(flow: Flow, muted: bool) {
    unsafe {
        if let Some(volume) = endpoint_volume(flow) {
            let _ = volume.SetMute(muted, std::ptr::null());
        }
    }
}

pub fn master_volume() -> Option<(f32, bool)> {
    volume(Flow::Render)
}

pub fn set_master_volume(level: f32) {
    set_volume(Flow::Render, level);
}
