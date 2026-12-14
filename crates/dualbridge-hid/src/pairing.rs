//! Pairing Bluetooth controllers from the app, without going through the
//! system's Bluetooth settings.
//!
//! On Windows this uses the classic Bluetooth API: an inquiry finds the
//! controllers in pairing mode, pairing answers the system's confirmation
//! request itself (so Windows shows no window of its own), then turns on the
//! controller's HID service, which installs its driver. "Forgetting" a
//! controller removes the pairing, the usual fix for a controller that no
//! longer reconnects. Other platforms are not supported yet.

use dualbridge_core::Model;
use serde::Serialize;

/// A Bluetooth device that looks like a game controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BtDevice {
    /// 12 uppercase hex digits, most significant first.
    pub address: String,
    pub name: String,
    /// Guessed from the name; `None` for other controllers.
    pub model: Option<Model>,
    /// Already paired with this computer.
    pub paired: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "code", rename_all = "snake_case")]
pub enum PairError {
    #[error("pairing controllers from the app is only supported on Windows")]
    Unsupported,
    #[error("no Bluetooth radio found")]
    NoRadio,
    #[error("the address is not a Bluetooth address")]
    BadAddress,
    #[error("this controller is not paired")]
    NotFound,
    #[error("the controller did not accept the pairing (is it still in pairing mode?)")]
    Cancelled,
    #[error("Windows error {0}")]
    Failed(u32),
}

/// Inquiry length when looking for controllers, in units of 1.28 s.
pub const SCAN_UNITS: u8 = 5;

/// The model a controller's Bluetooth name announces.
pub fn model_from_name(name: &str) -> Option<Model> {
    let n = name.to_ascii_lowercase();
    if n.contains("dualsense edge") {
        Some(Model::DualSenseEdge)
    } else if n.contains("dualsense") {
        Some(Model::DualSense)
    } else if n.contains("pro controller") {
        Some(Model::SwitchPro)
    } else if n == "wireless controller" {
        // The DualShock 4's Bluetooth name.
        Some(Model::DualShock4)
    } else {
        None
    }
}

/// Whether a Bluetooth class of device is a gamepad or a joystick (major
/// class "peripheral", minor bits 2-5 equal to 1 or 2).
pub fn is_gamepad_class(class_of_device: u32) -> bool {
    let major = (class_of_device >> 8) & 0x1F;
    let minor = (class_of_device >> 2) & 0x0F;
    major == 0x05 && (minor == 0x01 || minor == 0x02)
}

/// Devices worth showing: the controllers DualBridge knows, and anything
/// else that says it is a gamepad.
pub fn is_controller(name: &str, class_of_device: u32) -> bool {
    model_from_name(name).is_some() || is_gamepad_class(class_of_device)
}

/// Formats a 48-bit address as 12 uppercase hex digits.
pub fn format_address(addr: u64) -> String {
    format!("{:012X}", addr & 0xFFFF_FFFF_FFFF)
}

/// Parses 12 hex digits (separators allowed) into a 48-bit address.
pub fn parse_address(s: &str) -> Option<u64> {
    crate::bluetooth::parse_address(s)
}

/// Decodes a NUL-terminated UTF-16 name.
pub fn name_from_utf16(raw: &[u16]) -> String {
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..end]).trim().to_string()
}

/// Looks for controllers nearby, for about [`SCAN_UNITS`] × 1.28 s (it
/// blocks meanwhile). Controllers only show up while in pairing mode, or if
/// already paired. Unpaired ones come first.
pub fn scan() -> Result<Vec<BtDevice>, PairError> {
    let mut found = find(true)?;
    found.sort_by_key(|d| d.paired);
    Ok(found)
}

/// The controllers paired with this computer (quick: no inquiry).
pub fn paired() -> Result<Vec<BtDevice>, PairError> {
    Ok(find(false)?.into_iter().filter(|d| d.paired).collect())
}

/// Pairs a controller found by [`scan`] and installs its driver. Blocks for
/// a few seconds.
pub fn pair(address: &str) -> Result<(), PairError> {
    let addr = parse_address(address).ok_or(PairError::BadAddress)?;
    #[cfg(windows)]
    {
        windows_impl::pair(addr)
    }
    #[cfg(not(windows))]
    {
        let _ = addr;
        Err(PairError::Unsupported)
    }
}

/// Removes a controller's pairing.
pub fn forget(address: &str) -> Result<(), PairError> {
    let addr = parse_address(address).ok_or(PairError::BadAddress)?;
    #[cfg(windows)]
    {
        windows_impl::forget(addr)
    }
    #[cfg(not(windows))]
    {
        let _ = addr;
        Err(PairError::Unsupported)
    }
}

fn find(inquiry: bool) -> Result<Vec<BtDevice>, PairError> {
    #[cfg(windows)]
    {
        windows_impl::find(inquiry)
    }
    #[cfg(not(windows))]
    {
        let _ = inquiry;
        Err(PairError::Unsupported)
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{
        format_address, is_controller, model_from_name, name_from_utf16, BtDevice, PairError,
        SCAN_UNITS,
    };
    use windows_sys::core::GUID;
    use windows_sys::Win32::Devices::Bluetooth::{
        BluetoothAuthenticateDeviceEx, BluetoothFindDeviceClose, BluetoothFindFirstDevice,
        BluetoothFindFirstRadio, BluetoothFindNextDevice, BluetoothFindRadioClose,
        BluetoothGetDeviceInfo, BluetoothRegisterForAuthenticationEx, BluetoothRemoveDevice,
        BluetoothSendAuthenticationResponseEx, BluetoothSetServiceState,
        BluetoothUnregisterAuthentication, MITMProtectionNotRequiredBonding, BLUETOOTH_ADDRESS,
        BLUETOOTH_AUTHENTICATE_RESPONSE, BLUETOOTH_AUTHENTICATION_CALLBACK_PARAMS,
        BLUETOOTH_AUTHENTICATION_METHOD_LEGACY, BLUETOOTH_AUTHENTICATION_METHOD_NUMERIC_COMPARISON,
        BLUETOOTH_AUTHENTICATION_METHOD_PASSKEY_NOTIFICATION, BLUETOOTH_DEVICE_INFO,
        BLUETOOTH_DEVICE_SEARCH_PARAMS, BLUETOOTH_FIND_RADIO_PARAMS, BLUETOOTH_SERVICE_ENABLE,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_CANCELLED, ERROR_NOT_FOUND, ERROR_NO_MORE_ITEMS,
        ERROR_SUCCESS, HANDLE, TRUE,
    };

    /// The Bluetooth HID service, {00001124-0000-1000-8000-00805F9B34FB}.
    const HID_SERVICE: GUID = GUID {
        data1: 0x0000_1124,
        data2: 0x0000,
        data3: 0x1000,
        data4: [0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB],
    };
    /// `E_INVALIDARG`: the service is already enabled.
    const ALREADY_ENABLED: u32 = 0x8007_0057;

    fn device_info(addr: u64) -> BLUETOOTH_DEVICE_INFO {
        // SAFETY: a plain C struct; all zeros is a valid value.
        let mut info: BLUETOOTH_DEVICE_INFO = unsafe { std::mem::zeroed() };
        info.dwSize = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
        info.Address = BLUETOOTH_ADDRESS {
            Anonymous: windows_sys::Win32::Devices::Bluetooth::BLUETOOTH_ADDRESS_0 {
                ullLong: addr,
            },
        };
        info
    }

    pub fn find(inquiry: bool) -> Result<Vec<BtDevice>, PairError> {
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: TRUE,
            fReturnRemembered: TRUE,
            fReturnUnknown: if inquiry { TRUE } else { 0 },
            fReturnConnected: TRUE,
            fIssueInquiry: if inquiry { TRUE } else { 0 },
            cTimeoutMultiplier: if inquiry { SCAN_UNITS } else { 0 },
            hRadio: std::ptr::null_mut(),
        };
        let mut info = device_info(0);
        let mut found = Vec::new();
        // SAFETY: the structs are sized and valid for the calls; the search
        // handle is closed.
        unsafe {
            let search = BluetoothFindFirstDevice(&params, &mut info);
            if search.is_null() {
                return match GetLastError() {
                    ERROR_NO_MORE_ITEMS => Ok(found),
                    e if e == windows_sys::Win32::Foundation::ERROR_INVALID_HANDLE => {
                        Err(PairError::NoRadio)
                    }
                    e => Err(PairError::Failed(e)),
                };
            }
            loop {
                let name = name_from_utf16(&info.szName);
                if is_controller(&name, info.ulClassofDevice) {
                    let addr = info.Address.Anonymous.ullLong;
                    found.push(BtDevice {
                        address: format_address(addr),
                        model: model_from_name(&name),
                        name,
                        paired: info.fAuthenticated != 0 || info.fRemembered != 0,
                        connected: info.fConnected != 0,
                    });
                }
                info = device_info(0);
                if BluetoothFindNextDevice(search, &mut info) == 0 {
                    break;
                }
            }
            BluetoothFindDeviceClose(search);
        }
        Ok(found)
    }

    /// Answers the system's authentication request on our own, so no
    /// Windows pairing window shows up: controllers have no screen or
    /// keypad, so it is a plain confirmation (or the classic "0000").
    unsafe extern "system" fn answer(
        _param: *const core::ffi::c_void,
        request: *const BLUETOOTH_AUTHENTICATION_CALLBACK_PARAMS,
    ) -> windows_sys::Win32::Foundation::BOOL {
        // SAFETY: Windows passes a valid request (checked for null); the
        // response is a plain C struct, zeroed then filled for the method
        // asked.
        unsafe {
            let Some(request) = request.as_ref() else {
                return TRUE;
            };
            let mut response: BLUETOOTH_AUTHENTICATE_RESPONSE = std::mem::zeroed();
            response.bthAddressRemote = request.deviceInfo.Address;
            response.authMethod = request.authenticationMethod;
            match request.authenticationMethod {
                BLUETOOTH_AUTHENTICATION_METHOD_LEGACY => {
                    response.Anonymous.pinInfo.pin[..4].copy_from_slice(b"0000");
                    response.Anonymous.pinInfo.pinLength = 4;
                }
                BLUETOOTH_AUTHENTICATION_METHOD_NUMERIC_COMPARISON => {
                    response.Anonymous.numericCompInfo.NumericValue =
                        request.Anonymous.Numeric_Value;
                }
                BLUETOOTH_AUTHENTICATION_METHOD_PASSKEY_NOTIFICATION => {
                    response.Anonymous.passkeyInfo.passkey = request.Anonymous.Passkey;
                }
                // A passkey to type on the device: a controller can't.
                _ => response.negativeResponse = 1,
            }
            BluetoothSendAuthenticationResponseEx(std::ptr::null_mut(), &response);
        }
        TRUE
    }

    /// The first Bluetooth radio, to enable services on.
    fn first_radio() -> Option<HANDLE> {
        let params = BLUETOOTH_FIND_RADIO_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32,
        };
        let mut radio: HANDLE = std::ptr::null_mut();
        // SAFETY: valid pointers; the search handle is closed, the radio
        // handle is returned to the caller, who closes it.
        unsafe {
            let find = BluetoothFindFirstRadio(&params, &mut radio);
            if find.is_null() {
                return None;
            }
            BluetoothFindRadioClose(find);
        }
        Some(radio)
    }

    pub fn pair(addr: u64) -> Result<(), PairError> {
        let radio = first_radio().ok_or(PairError::NoRadio)?;
        let mut info = device_info(addr);
        // SAFETY: `info` and the callback stay valid until the registration
        // is removed below; the radio handle is closed.
        unsafe {
            // Fills in the name and class if Windows knows the device.
            BluetoothGetDeviceInfo(radio, &mut info);
            let mut registration: isize = 0;
            let registered = BluetoothRegisterForAuthenticationEx(
                &info,
                &mut registration,
                Some(answer),
                std::ptr::null(),
            );
            let status = BluetoothAuthenticateDeviceEx(
                std::ptr::null_mut(),
                radio,
                &mut info,
                std::ptr::null(),
                MITMProtectionNotRequiredBonding,
            );
            if registered == ERROR_SUCCESS {
                BluetoothUnregisterAuthentication(registration);
            }
            let status = match status {
                // Already paired: still make sure its driver is there.
                ERROR_SUCCESS | ERROR_NO_MORE_ITEMS => Ok(()),
                ERROR_CANCELLED => Err(PairError::Cancelled),
                e => Err(PairError::Failed(e)),
            };
            let status = status.and_then(|()| {
                match BluetoothSetServiceState(radio, &info, &HID_SERVICE, BLUETOOTH_SERVICE_ENABLE)
                {
                    ERROR_SUCCESS | ALREADY_ENABLED => Ok(()),
                    e => Err(PairError::Failed(e)),
                }
            });
            CloseHandle(radio);
            status
        }
    }

    pub fn forget(addr: u64) -> Result<(), PairError> {
        let address = BLUETOOTH_ADDRESS {
            Anonymous: windows_sys::Win32::Devices::Bluetooth::BLUETOOTH_ADDRESS_0 {
                ullLong: addr,
            },
        };
        // SAFETY: `address` is valid for the call.
        match unsafe { BluetoothRemoveDevice(&address) } {
            ERROR_SUCCESS => Ok(()),
            ERROR_NOT_FOUND => Err(PairError::NotFound),
            e => Err(PairError::Failed(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_from_names() {
        assert_eq!(
            model_from_name("Wireless Controller"),
            Some(Model::DualShock4)
        );
        assert_eq!(
            model_from_name("DualSense Wireless Controller"),
            Some(Model::DualSense)
        );
        assert_eq!(
            model_from_name("DualSense Edge Wireless Controller"),
            Some(Model::DualSenseEdge)
        );
        assert_eq!(model_from_name("Pro Controller"), Some(Model::SwitchPro));
        assert_eq!(model_from_name("Xbox Wireless Controller"), None);
        assert_eq!(model_from_name("JBL Flip 5"), None);
    }

    #[test]
    fn gamepads_by_class() {
        // DualShock 4 and DualSense: peripheral, gamepad.
        assert!(is_gamepad_class(0x002508));
        // Joystick.
        assert!(is_gamepad_class(0x002504));
        // Headphones (audio), keyboard (peripheral, keyboard).
        assert!(!is_gamepad_class(0x240404));
        assert!(!is_gamepad_class(0x002540));
        assert!(is_controller("Xbox Wireless Controller", 0x002508));
        assert!(is_controller("Pro Controller", 0));
        assert!(!is_controller("JBL Flip 5", 0x240414));
    }

    #[test]
    fn addresses_and_names() {
        assert_eq!(format_address(0xA4AE_1234_5678), "A4AE12345678");
        assert_eq!(format_address(0x12), "000000000012");
        assert_eq!(parse_address("A4AE12345678"), Some(0xA4AE_1234_5678));
        let mut raw = [0u16; 16];
        for (i, c) in "Pro Controller".encode_utf16().enumerate() {
            raw[i] = c;
        }
        assert_eq!(name_from_utf16(&raw), "Pro Controller");
        assert_eq!(name_from_utf16(&[]), "");
    }

    #[cfg(not(windows))]
    #[test]
    fn other_platforms_say_so() {
        assert_eq!(scan(), Err(PairError::Unsupported));
        assert_eq!(paired(), Err(PairError::Unsupported));
        assert_eq!(pair("A4AE12345678"), Err(PairError::Unsupported));
        assert_eq!(pair("nope"), Err(PairError::BadAddress));
        assert_eq!(forget("A4AE12345678"), Err(PairError::Unsupported));
    }
}
