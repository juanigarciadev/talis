//! Talis: a window that is already open comes to the front only with the permission of whoever asked for it. That
//! permission (an `xdg-activation` token) arrives from outside, and GPUI has no way to take it.

use std::sync::Mutex;

static NEXT: Mutex<Option<String>> = Mutex::new(None);

/// The next `activate_window` uses this token, on Wayland.
pub fn activate_next_with(token: String) {
    if let Ok(mut next) = NEXT.lock() {
        *next = Some(token);
    }
}

#[cfg_attr(not(feature = "wayland"), allow(dead_code))]
pub(crate) fn take_activation_token() -> Option<String> {
    NEXT.lock().ok().and_then(|mut next| next.take())
}
