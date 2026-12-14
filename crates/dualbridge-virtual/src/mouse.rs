//! The system mouse on Windows, through `SendInput`.
//!
//! Relative movement goes through the user's pointer settings (speed and
//! "Enhance pointer precision"), like a real mouse. Windows drops input
//! aimed at windows running with more privileges than DualBridge (an
//! administrator window, the UAC prompt).

use dualbridge_core::touchpad::{MouseReport, LEFT, RIGHT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    MOUSE_EVENT_FLAGS,
};

use crate::{VirtualError, VirtualMouse};

#[derive(Debug, Default)]
pub struct SendInputMouse;

fn event(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                // The wheel delta is signed; the field holds its bits.
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

impl VirtualMouse for SendInputMouse {
    fn send(&mut self, r: &MouseReport) -> Result<(), VirtualError> {
        // Movement first, so a click lands where the pointer ends up. At
        // most 6 events: on the stack, no allocation.
        let mut events = [event(0, 0, 0, 0); 6];
        let mut n = 0;
        let mut push = |e: INPUT| {
            events[n] = e;
            n += 1;
        };
        if r.dx != 0 || r.dy != 0 {
            push(event(MOUSEEVENTF_MOVE, r.dx, r.dy, 0));
        }
        if r.wheel != 0 {
            push(event(MOUSEEVENTF_WHEEL, 0, 0, r.wheel));
        }
        for (bit, down, up) in [
            (LEFT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            (RIGHT, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        ] {
            if r.pressed & bit != 0 {
                push(event(down, 0, 0, 0));
            }
            if r.released & bit != 0 {
                push(event(up, 0, 0, 0));
            }
        }
        if n == 0 {
            return Ok(());
        }
        // SAFETY: `events` holds `n` initialized INPUT structures, and the
        // size passed is the size of one of them, as SendInput expects.
        let sent = unsafe {
            SendInput(
                n as u32,
                events.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize == n {
            Ok(())
        } else {
            Err(VirtualError::Rejected)
        }
    }
}
