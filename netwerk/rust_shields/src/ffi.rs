/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::ffi::CString;
use std::os::raw::c_char;
use std::ptr;

use crate::engine::{global_engine, BlockVerdict, ShieldsEngine};
use crate::parser::ResourceMask;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RustShieldsResourceType {
    Other = 0,
    Script = 1,
    Image = 2,
    Stylesheet = 3,
    XmlHttpRequest = 4,
    Subdocument = 5,
    Document = 6,
    Media = 7,
    Font = 8,
    Ping = 9,
    WebSocket = 10,
}

impl From<RustShieldsResourceType> for ResourceMask {
    fn from(value: RustShieldsResourceType) -> Self {
        match value {
            RustShieldsResourceType::Other => ResourceMask::OTHER,
            RustShieldsResourceType::Script => ResourceMask::SCRIPT,
            RustShieldsResourceType::Image => ResourceMask::IMAGE,
            RustShieldsResourceType::Stylesheet => ResourceMask::STYLESHEET,
            RustShieldsResourceType::XmlHttpRequest => ResourceMask::XHR,
            RustShieldsResourceType::Subdocument => ResourceMask::SUBDOCUMENT,
            RustShieldsResourceType::Document => ResourceMask::DOCUMENT,
            RustShieldsResourceType::Media => ResourceMask::MEDIA,
            RustShieldsResourceType::Font => ResourceMask::FONT,
            RustShieldsResourceType::Ping => ResourceMask::PING,
            RustShieldsResourceType::WebSocket => ResourceMask::WEBSOCKET,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RustShieldsDecision {
    Allow = 0,
    Block = 1,
    BlockYouTubeAd = 2,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RustShieldsStats {
    pub requests_checked: u64,
    pub requests_blocked: u64,
    pub youtube_ads_blocked: u64,
    pub query_params_stripped: u64,
}

unsafe fn slice_to_str<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() || len == 0 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).ok()
}

#[no_mangle]
pub extern "C" fn rust_shields_is_enabled() -> bool {
    static_prefs::pref!("privacy.rust-shields.enabled")
}

/// # Safety
/// `url` and `source_url` (when non-null) must point to `url_len` and `source_url_len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_should_block(
    url: *const u8,
    url_len: usize,
    source_url: *const u8,
    source_url_len: usize,
    is_third_party: bool,
    resource_type: RustShieldsResourceType,
) -> RustShieldsDecision {
    if !static_prefs::pref!("privacy.rust-shields.enabled") {
        return RustShieldsDecision::Allow;
    }
    let Some(url_str) = (unsafe { slice_to_str(url, url_len) }) else {
        return RustShieldsDecision::Allow;
    };
    let source_str = unsafe { slice_to_str(source_url, source_url_len) }.unwrap_or("");
    let block_yt_ads = static_prefs::pref!("privacy.rust-shields.block-youtube-ads");
    let res_mask: ResourceMask = resource_type.into();

    let guard = global_engine().read();
    match guard.evaluate_request(url_str, source_str, is_third_party, res_mask, block_yt_ads) {
        BlockVerdict::Allow => RustShieldsDecision::Allow,
        BlockVerdict::Block {
            is_youtube_ad: true,
        } => RustShieldsDecision::BlockYouTubeAd,
        BlockVerdict::Block {
            is_youtube_ad: false,
        } => RustShieldsDecision::Block,
    }
}

/// # Safety
/// `url` must point to `url_len` valid UTF-8 bytes. Caller must free non-null returned string
/// via `rust_shields_free_string`. `out_stripped_count` may be null.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_strip_query_params(
    url: *const u8,
    url_len: usize,
    out_stripped_count: *mut u32,
) -> *mut c_char {
    if !out_stripped_count.is_null() {
        unsafe { *out_stripped_count = 0 };
    }
    if !static_prefs::pref!("privacy.rust-shields.enabled")
        || !static_prefs::pref!("privacy.rust-shields.strip-query-params")
    {
        return ptr::null_mut();
    }
    let Some(url_str) = (unsafe { slice_to_str(url, url_len) }) else {
        return ptr::null_mut();
    };
    let guard = global_engine().read();
    let (stripped_opt, count) = guard.strip_tracking_params(url_str);
    if !out_stripped_count.is_null() {
        unsafe { *out_stripped_count = count };
    }
    let Some(stripped) = stripped_opt else {
        return ptr::null_mut();
    };
    match CString::new(stripped) {
        Ok(cs) => cs.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

/// # Safety
/// `host` must point to `host_len` valid UTF-8 bytes. Caller must free non-null returned string
/// via `rust_shields_free_string`.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_cosmetic_css(host: *const u8, host_len: usize) -> *mut c_char {
    if !static_prefs::pref!("privacy.rust-shields.enabled") {
        return ptr::null_mut();
    }
    let Some(host_str) = (unsafe { slice_to_str(host, host_len) }) else {
        return ptr::null_mut();
    };
    let guard = global_engine().read();
    let css = guard.cosmetic_css_for_host(host_str);
    if css.is_empty() {
        return ptr::null_mut();
    }
    match CString::new(css) {
        Ok(cs) => cs.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

/// # Safety
/// `ptr` must be null or returned by `rust_shields_strip_query_params` / `rust_shields_cosmetic_css`.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

/// # Safety
/// `host` must point to `host_len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_set_site_disabled(
    host: *const u8,
    host_len: usize,
    disabled: bool,
) {
    if let Some(host_str) = unsafe { slice_to_str(host, host_len) } {
        global_engine().write().set_site_disabled(host_str, disabled);
    }
}

/// # Safety
/// `host` must point to `host_len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_is_site_disabled(host: *const u8, host_len: usize) -> bool {
    let Some(host_str) = (unsafe { slice_to_str(host, host_len) }) else {
        return false;
    };
    global_engine().read().is_site_disabled(host_str)
}

/// # Safety
/// `rules` (when non-null) must point to `rules_len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_load_rules(
    rules: *const u8,
    rules_len: usize,
    include_defaults: bool,
) -> bool {
    let extra = if !rules.is_null() && rules_len > 0 {
        match unsafe { slice_to_str(rules, rules_len) } {
            Some(s) => Some(s),
            None => return false,
        }
    } else {
        None
    };
    let mut new_engine = ShieldsEngine::from_rules(extra, include_defaults);
    let mut guard = global_engine().write();
    std::mem::swap(&mut *guard, &mut new_engine);
    true
}

#[no_mangle]
pub extern "C" fn rust_shields_reset_default_rules() {
    let mut new_engine = ShieldsEngine::from_rules(None, true);
    let mut guard = global_engine().write();
    std::mem::swap(&mut *guard, &mut new_engine);
}

/// # Safety
/// `out_stats` must be null or point to a writable `RustShieldsStats`.
#[no_mangle]
pub unsafe extern "C" fn rust_shields_get_stats(out_stats: *mut RustShieldsStats) {
    if out_stats.is_null() {
        return;
    }
    let (checked, blocked, yt_blocked, stripped) = global_engine().read().stats();
    unsafe {
        *out_stats = RustShieldsStats {
            requests_checked: checked,
            requests_blocked: blocked,
            youtube_ads_blocked: yt_blocked,
            query_params_stripped: stripped,
        };
    }
}
