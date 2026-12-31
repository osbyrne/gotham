//! Raw bindings to the Objective-C macOS host shim (`blood/desktop/mac_host.m`, compiled by
//! `build.rs` into the binary). Every call here must run on the main thread: the tray drives
//! AppKit, and sampling reads NSWorkspace, CoreGraphics, and Accessibility.

#[link(name = "gotham_mac_host")]
unsafe extern "C" {
    fn gotham_mac_tray_init(icon_path: *const u8, icon_path_len: u64) -> u64;
    fn gotham_mac_tray_update(
        status: *const u8,
        status_len: u64,
        capture_on: u64,
        syncing: u64,
    ) -> u64;
    fn gotham_mac_tray_poll() -> u64;
    fn gotham_mac_tray_shutdown();
    fn gotham_mac_login_item(change: i64) -> i64;
    fn gotham_mac_titles_available() -> u64;
    fn gotham_mac_open_accessibility() -> u64;
    fn gotham_mac_observe_activity() -> u64;
    fn gotham_mac_poll_activity_event() -> i64;
    fn gotham_mac_sample_activity(titles: u64, out: *mut u8, out_len: u64) -> u64;
}

/// Tray menu actions the shim queues for the app.
pub const TRAY_NONE: u64 = 0;
pub const TRAY_OPEN: u64 = 1;
pub const TRAY_SYNC: u64 = 2;
pub const TRAY_TOGGLE_CAPTURE: u64 = 3;
pub const TRAY_QUIT: u64 = 4;

/// Installs the menu bar status item once. Returns false when AppKit refused.
pub fn tray_init(icon_path: &std::path::Path) -> bool {
    let lossy = icon_path.to_string_lossy().into_owned();
    let bytes = lossy.as_bytes();
    unsafe { gotham_mac_tray_init(bytes.as_ptr(), bytes.len() as u64) == 1 }
}

/// Updates the tray's status line and capture/sync items.
pub fn tray_update(status: &str, capture_on: bool, syncing: bool) {
    let bytes = status.as_bytes();
    unsafe {
        gotham_mac_tray_update(
            bytes.as_ptr(),
            bytes.len() as u64,
            capture_on as u64,
            syncing as u64,
        );
    }
}

/// Pops one queued tray action.
pub fn tray_poll() -> u64 {
    unsafe { gotham_mac_tray_poll() }
}

pub fn tray_shutdown() {
    unsafe { gotham_mac_tray_shutdown() }
}

/// Registers (1) or unregisters (0) the login item; returns the enabled status, or -1/-2 on refusal.
pub fn login_item(change: i64) -> i64 {
    unsafe { gotham_mac_login_item(change) }
}

/// Whether Accessibility permission lets us read window titles.
pub fn titles_available() -> bool {
    unsafe { gotham_mac_titles_available() == 1 }
}

/// Opens the Accessibility pane of System Settings.
pub fn open_accessibility() -> bool {
    unsafe { gotham_mac_open_accessibility() == 1 }
}

/// Starts observing workspace sleep, wake, and session notifications.
pub fn observe_activity() -> bool {
    unsafe { gotham_mac_observe_activity() == 1 }
}

/// Pops one queued workspace event (1 sleep, 2 wake, 3 screens sleep, 4 screens wake,
/// 5 session resign, 6 session become); -1 when the queue is empty.
pub fn poll_activity_event() -> i64 {
    unsafe { gotham_mac_poll_activity_event() }
}

/// Samples the frontmost application as a JSON payload (kind, app, bundle, title).
pub fn sample_activity(titles: bool, out: &mut [u8]) -> Option<String> {
    let written =
        unsafe { gotham_mac_sample_activity(titles as u64, out.as_mut_ptr(), out.len() as u64) };
    if written == 0 || written as usize > out.len() {
        return None;
    }
    String::from_utf8(out[..written as usize].to_vec()).ok()
}
