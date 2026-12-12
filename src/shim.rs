use std::os::raw::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[repr(C)]
struct RawClip {
    kind: i32,
    text: *mut u8,
    text_len: i32,
    png: *mut u8,
    png_len: i32,
    thumb: *mut u8,
    thumb_len: i32,
    source: [c_char; 256],
}

extern "C" {
    fn cp_change_count() -> i64;
    fn cp_read(out: *mut RawClip);
    fn cp_clip_free(clip: *mut RawClip);
    fn cp_write_text(text: *const u8, len: i32) -> i32;
    fn cp_write_png(png: *const u8, len: i32) -> i32;
    fn cp_write_files(paths: *const u8, len: i32) -> i32;
    fn cp_frontmost_pid() -> i32;
    fn cp_accessibility_trusted(prompt: bool) -> bool;
    fn cp_paste_into(pid: i32);
    fn cp_authenticate(done: extern "C" fn(bool));
    fn cp_keychain_key(out: *mut u8, len: i32) -> i32;
    fn cp_idle_seconds() -> f64;
    fn cp_watch_lock_events(on_lock: extern "C" fn());
    fn cp_register_hotkey(key_code: u32, modifiers: u32, on_press: extern "C" fn()) -> i32;
    fn cp_unregister_hotkey();
    fn cp_record_shortcut();
    fn cp_cancel_recording();
    fn cp_take_recorded(out: *mut RawShortcut) -> i32;
    fn cp_status_item_install(on_click: extern "C" fn());
    fn cp_present_popup(ns_view: *mut c_void, under_status_item: bool);
    fn cp_hide_app();
    fn cp_login_item_status() -> i32;
    fn cp_login_item_set(enabled: bool) -> i32;
    fn cp_login_item_open_settings();
}

#[repr(C)]
struct RawShortcut {
    key_code: u32,
    modifiers: u32,
    label: [c_char; 64],
}

pub enum Recorded {
    Shortcut { key_code: u32, modifiers: u32, label: String },
    Cancelled,
}

pub enum Clip {
    Concealed,
    Text(String),
    Url(String),
    Image { png: Vec<u8>, thumb: Vec<u8> },
    Files(Vec<String>),
}

unsafe fn bytes(ptr: *const u8, len: i32) -> Vec<u8> {
    if ptr.is_null() || len <= 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(ptr, len as usize).to_vec()
}

pub fn change_count() -> i64 {
    unsafe { cp_change_count() }
}

pub fn read_clipboard() -> Option<(Clip, Option<String>)> {
    let mut raw = RawClip {
        kind: 0,
        text: std::ptr::null_mut(),
        text_len: 0,
        png: std::ptr::null_mut(),
        png_len: 0,
        thumb: std::ptr::null_mut(),
        thumb_len: 0,
        source: [0; 256],
    };
    unsafe { cp_read(&mut raw) };
    let text = || String::from_utf8_lossy(&unsafe { bytes(raw.text, raw.text_len) }).into_owned();
    let clip = match raw.kind {
        1 => Some(Clip::Text(text())),
        2 => Some(Clip::Url(text())),
        3 => Some(Clip::Image {
            png: unsafe { bytes(raw.png, raw.png_len) },
            thumb: unsafe { bytes(raw.thumb, raw.thumb_len) },
        }),
        4 => Some(Clip::Files(text().lines().map(str::to_string).collect())),
        5 => Some(Clip::Concealed),
        _ => None,
    };
    let source = unsafe { std::ffi::CStr::from_ptr(raw.source.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    unsafe { cp_clip_free(&mut raw) };
    clip.map(|c| (c, (!source.is_empty()).then_some(source)))
}

pub fn write_text(text: &str) -> bool {
    unsafe { cp_write_text(text.as_ptr(), text.len() as i32) == 0 }
}

pub fn write_png(png: &[u8]) -> bool {
    unsafe { cp_write_png(png.as_ptr(), png.len() as i32) == 0 }
}

pub fn write_files(paths: &[String]) -> bool {
    let joined = paths.join("\n");
    unsafe { cp_write_files(joined.as_ptr(), joined.len() as i32) == 0 }
}

pub fn frontmost_pid() -> i32 {
    unsafe { cp_frontmost_pid() }
}

pub fn accessibility_trusted(prompt: bool) -> bool {
    unsafe { cp_accessibility_trusted(prompt) }
}

pub fn paste_into(pid: i32) {
    unsafe { cp_paste_into(pid) }
}

const AUTH_IDLE: u8 = 0;
const AUTH_OK: u8 = 1;
const AUTH_FAILED: u8 = 2;
static AUTH: AtomicU8 = AtomicU8::new(AUTH_IDLE);

extern "C" fn on_auth(ok: bool) {
    AUTH.store(if ok { AUTH_OK } else { AUTH_FAILED }, Ordering::SeqCst);
}

pub fn authenticate() {
    AUTH.store(AUTH_IDLE, Ordering::SeqCst);
    unsafe { cp_authenticate(on_auth) }
}

pub fn take_auth_result() -> Option<bool> {
    match AUTH.swap(AUTH_IDLE, Ordering::SeqCst) {
        AUTH_OK => Some(true),
        AUTH_FAILED => Some(false),
        _ => None,
    }
}

pub fn keychain_key() -> Result<[u8; 32], i32> {
    let mut key = [0u8; 32];
    match unsafe { cp_keychain_key(key.as_mut_ptr(), key.len() as i32) } {
        0 => Ok(key),
        code => Err(code),
    }
}

pub fn idle_seconds() -> f64 {
    unsafe { cp_idle_seconds() }
}

static LOCK_EVENT: AtomicBool = AtomicBool::new(false);
static HOTKEY: AtomicBool = AtomicBool::new(false);
static CLICKED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_lock_event() {
    LOCK_EVENT.store(true, Ordering::SeqCst);
}

extern "C" fn on_hotkey() {
    HOTKEY.store(true, Ordering::SeqCst);
}

extern "C" fn on_click() {
    CLICKED.store(true, Ordering::SeqCst);
}

pub fn watch_lock_events() {
    unsafe { cp_watch_lock_events(on_lock_event) }
}

pub fn take_lock_event() -> bool {
    LOCK_EVENT.swap(false, Ordering::SeqCst)
}

pub fn register_hotkey(key_code: u32, modifiers: u32) -> Result<(), i32> {
    match unsafe { cp_register_hotkey(key_code, modifiers, on_hotkey) } {
        0 => Ok(()),
        code => Err(code),
    }
}

pub fn unregister_hotkey() {
    unsafe { cp_unregister_hotkey() }
}

pub fn record_shortcut() {
    unsafe { cp_record_shortcut() }
}

pub fn cancel_recording() {
    unsafe { cp_cancel_recording() }
}

pub fn take_recorded() -> Option<Recorded> {
    let mut raw = RawShortcut { key_code: 0, modifiers: 0, label: [0; 64] };
    match unsafe { cp_take_recorded(&mut raw) } {
        1 => Some(Recorded::Shortcut {
            key_code: raw.key_code,
            modifiers: raw.modifiers,
            label: unsafe { std::ffi::CStr::from_ptr(raw.label.as_ptr()) }
                .to_string_lossy()
                .into_owned(),
        }),
        2 => Some(Recorded::Cancelled),
        _ => None,
    }
}

pub fn take_hotkey() -> bool {
    HOTKEY.swap(false, Ordering::SeqCst)
}

pub fn install_status_item() {
    unsafe { cp_status_item_install(on_click) }
}

pub fn take_click() -> bool {
    CLICKED.swap(false, Ordering::SeqCst)
}

pub fn present_popup(window: &impl HasWindowHandle, under_status_item: bool) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    if let RawWindowHandle::AppKit(h) = handle.as_raw() {
        unsafe { cp_present_popup(h.ns_view.as_ptr(), under_status_item) }
    }
}

pub fn hide_app() {
    unsafe { cp_hide_app() }
}

pub const LOGIN_ENABLED: i32 = 1;
pub const LOGIN_REQUIRES_APPROVAL: i32 = 2;

pub fn login_item_status() -> i32 {
    unsafe { cp_login_item_status() }
}

pub fn set_login_item(enabled: bool) -> Result<(), i32> {
    match unsafe { cp_login_item_set(enabled) } {
        0 => Ok(()),
        code => Err(code),
    }
}

pub fn open_login_settings() {
    unsafe { cp_login_item_open_settings() }
}
