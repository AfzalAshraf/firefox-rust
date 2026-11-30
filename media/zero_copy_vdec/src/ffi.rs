/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::ffi::c_void;
use std::ptr;
use std::sync::Arc;

use crate::bitstream::BitstreamError;
use crate::pool::SlotLease;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RustVdecCodec {
    Vp9 = 0,
    Av1 = 1,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RustVdecColorDepth {
    Bit8 = 0,
    Bit10 = 1,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RustVdecStatus {
    Ok = 0,
    NeedMoreData = 1,
    Unsupported = 2,
    InvalidData = 3,
    DecodeError = 4,
    ResourceExhausted = 5,
}

#[repr(C)]
pub struct RustVdecConfig {
    pub codec: RustVdecCodec,
    pub width: u32,
    pub height: u32,
    pub color_depth: RustVdecColorDepth,
    pub pool_size: u32,
    pub drm_fd: i32,
    pub d3d11_device: *mut c_void,
    pub extra_data: *const u8,
    pub extra_data_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RustVdecDmaBufObject {
    pub fd: i32,
    pub size: u32,
    pub modifier: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RustVdecDmaBufLayer {
    pub drm_format: u32,
    pub num_planes: u32,
    pub object_index: [u32; 4],
    pub offset: [u32; 4],
    pub pitch: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RustVdecDmaBufDesc {
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub num_objects: u32,
    pub objects: [RustVdecDmaBufObject; 4],
    pub num_layers: u32,
    pub layers: [RustVdecDmaBufLayer; 4],
}

#[repr(C)]
pub struct RustVdecFrame {
    pub lease: *mut RustVdecFrameLease,
    pub timestamp_us: i64,
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub display_width: u32,
    pub display_height: u32,
    pub color_depth: RustVdecColorDepth,
    pub color_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub full_range: bool,
    pub is_d3d11: bool,
    pub d3d11_texture: *mut c_void,
    pub d3d11_array_index: u32,
    pub d3d11_shared_handle: *mut c_void,
    pub d3d11_same_device: bool,
    pub dmabuf: RustVdecDmaBufDesc,
}

impl Default for RustVdecFrame {
    fn default() -> Self {
        Self {
            lease: ptr::null_mut(),
            timestamp_us: 0,
            duration_us: 0,
            width: 0,
            height: 0,
            display_width: 0,
            display_height: 0,
            color_depth: RustVdecColorDepth::Bit8,
            color_primaries: 2,
            transfer_characteristics: 2,
            matrix_coefficients: 2,
            full_range: false,
            is_d3d11: false,
            d3d11_texture: ptr::null_mut(),
            d3d11_array_index: 0,
            d3d11_shared_handle: ptr::null_mut(),
            d3d11_same_device: false,
            dmabuf: RustVdecDmaBufDesc::default(),
        }
    }
}

#[allow(dead_code)]
enum BackendKeepalive {
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    Vaapi {
        shared: Arc<crate::linux_vaapi::VaapiShared>,
        slot_index: usize,
    },
    #[cfg(target_os = "windows")]
    D3d11 {
        shared: Arc<crate::windows_d3d11::D3d11Shared>,
    },
    #[cfg(not(any(
        target_os = "windows",
        all(unix, not(target_os = "macos"), not(target_os = "android"))
    )))]
    Empty,
}

#[allow(dead_code)]
struct FrameLeaseInner {
    lease: Arc<SlotLease>,
    keepalive: BackendKeepalive,
}

pub struct RustVdecFrameLease {
    inner: Arc<FrameLeaseInner>,
}

enum SessionBackend {
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    Vaapi(crate::linux_vaapi::VaapiDecoder),
    #[cfg(target_os = "windows")]
    D3d11(crate::windows_d3d11::D3d11Decoder),
    #[cfg(not(any(
        target_os = "windows",
        all(unix, not(target_os = "macos"), not(target_os = "android"))
    )))]
    Unsupported,
}

pub struct RustVdecSession {
    backend: SessionBackend,
}

#[no_mangle]
pub extern "C" fn rust_vdec_is_enabled() -> bool {
    static_prefs::pref!("media.rust-zero-copy-vdec.enabled")
}

#[no_mangle]
pub extern "C" fn rust_vdec_probe_support_for_size(
    codec: RustVdecCodec,
    color_depth: RustVdecColorDepth,
    width: u32,
    height: u32,
    drm_fd: i32,
    d3d11_device: *mut c_void,
) -> bool {
    if !static_prefs::pref!("media.rust-zero-copy-vdec.enabled") {
        return false;
    }
    if (width == 0) != (height == 0) || width > 16384 || height > 16384 {
        return false;
    }
    let bit_depth = match color_depth {
        RustVdecColorDepth::Bit8 => 8u8,
        RustVdecColorDepth::Bit10 => 10u8,
    };
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    {
        let _ = d3d11_device;
        let c = match codec {
            RustVdecCodec::Vp9 => crate::linux_vaapi::Codec::Vp9,
            RustVdecCodec::Av1 => crate::linux_vaapi::Codec::Av1,
        };
        return crate::linux_vaapi::probe_support_for_size(c, bit_depth, width, height, drm_fd);
    }
    #[cfg(target_os = "windows")]
    {
        let _ = drm_fd;
        let c = match codec {
            RustVdecCodec::Vp9 => crate::windows_d3d11::Codec::Vp9,
            RustVdecCodec::Av1 => crate::windows_d3d11::Codec::Av1,
        };
        return crate::windows_d3d11::probe_support_for_size(
            c,
            bit_depth,
            width,
            height,
            d3d11_device,
        );
    }
    #[cfg(not(any(
        target_os = "windows",
        all(unix, not(target_os = "macos"), not(target_os = "android"))
    )))]
    {
        let _ = (codec, bit_depth, width, height, drm_fd, d3d11_device);
        false
    }
}

#[no_mangle]
pub extern "C" fn rust_vdec_probe_support(
    codec: RustVdecCodec,
    color_depth: RustVdecColorDepth,
    drm_fd: i32,
    d3d11_device: *mut c_void,
) -> bool {
    rust_vdec_probe_support_for_size(codec, color_depth, 0, 0, drm_fd, d3d11_device)
}

/// # Safety
/// `config` must be non-null; if `config.extra_data_len > 0`, `config.extra_data` must point
/// to `config.extra_data_len` valid bytes.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_session_create(
    config: *const RustVdecConfig,
    out_session: *mut *mut RustVdecSession,
) -> RustVdecStatus {
    if config.is_null() || out_session.is_null() {
        return RustVdecStatus::InvalidData;
    }
    unsafe { *out_session = ptr::null_mut() };

    if !static_prefs::pref!("media.rust-zero-copy-vdec.enabled") {
        return RustVdecStatus::Unsupported;
    }

    let cfg = unsafe { &*config };
    let extradata: &[u8] = if !cfg.extra_data.is_null() && cfg.extra_data_len > 0 {
        unsafe { std::slice::from_raw_parts(cfg.extra_data, cfg.extra_data_len) }
    } else {
        &[]
    };
    let bit_depth = match cfg.color_depth {
        RustVdecColorDepth::Bit8 => 8u8,
        RustVdecColorDepth::Bit10 => 10u8,
    };
    let pool_size = cfg.pool_size as usize;

    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    {
        let codec = match cfg.codec {
            RustVdecCodec::Vp9 => crate::linux_vaapi::Codec::Vp9,
            RustVdecCodec::Av1 => crate::linux_vaapi::Codec::Av1,
        };
        match crate::linux_vaapi::VaapiDecoder::new(
            codec,
            cfg.width,
            cfg.height,
            bit_depth,
            pool_size,
            cfg.drm_fd,
            extradata,
        ) {
            Ok(dec) => {
                let session = Box::new(RustVdecSession {
                    backend: SessionBackend::Vaapi(dec),
                });
                unsafe { *out_session = Box::into_raw(session) };
                return RustVdecStatus::Ok;
            }
            Err(crate::linux_vaapi::VaapiError::UnsupportedProfile)
            | Err(crate::linux_vaapi::VaapiError::LibraryUnavailable(_))
            | Err(crate::linux_vaapi::VaapiError::SymbolMissing(_))
            | Err(crate::linux_vaapi::VaapiError::DeviceOpenFailed) => {
                return RustVdecStatus::Unsupported;
            }
            Err(crate::linux_vaapi::VaapiError::InvalidDimensions) => {
                return RustVdecStatus::InvalidData;
            }
            Err(crate::linux_vaapi::VaapiError::PoolTimeout) => {
                return RustVdecStatus::ResourceExhausted;
            }
            Err(err) => {
                log::warn!("rust_vdec VA-API create failed: {:?}", err);
                return RustVdecStatus::DecodeError;
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let codec = match cfg.codec {
            RustVdecCodec::Vp9 => crate::windows_d3d11::Codec::Vp9,
            RustVdecCodec::Av1 => crate::windows_d3d11::Codec::Av1,
        };
        match crate::windows_d3d11::D3d11Decoder::new(
            codec,
            cfg.width,
            cfg.height,
            bit_depth,
            pool_size,
            cfg.d3d11_device,
            extradata,
        ) {
            Ok(dec) => {
                let session = Box::new(RustVdecSession {
                    backend: SessionBackend::D3d11(dec),
                });
                unsafe { *out_session = Box::into_raw(session) };
                return RustVdecStatus::Ok;
            }
            Err(crate::windows_d3d11::D3d11Error::UnsupportedProfile)
            | Err(crate::windows_d3d11::D3d11Error::DeviceInitFailed(_)) => {
                return RustVdecStatus::Unsupported;
            }
            Err(crate::windows_d3d11::D3d11Error::InvalidDimensions) => {
                return RustVdecStatus::InvalidData;
            }
            Err(crate::windows_d3d11::D3d11Error::PoolTimeout) => {
                return RustVdecStatus::ResourceExhausted;
            }
            Err(err) => {
                log::warn!("rust_vdec D3D11 create failed: {:?}", err);
                return RustVdecStatus::DecodeError;
            }
        }
    }

    #[cfg(not(any(
        target_os = "windows",
        all(unix, not(target_os = "macos"), not(target_os = "android"))
    )))]
    {
        let _ = (bit_depth, pool_size, extradata);
        RustVdecStatus::Unsupported
    }
}

/// # Safety
/// `session` must be null or a pointer previously created by `rust_vdec_session_create`.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_session_destroy(session: *mut RustVdecSession) {
    if !session.is_null() {
        unsafe { drop(Box::from_raw(session)) };
    }
}

/// # Safety
/// `session` must be a valid pointer to `RustVdecSession`.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_session_reset(session: *mut RustVdecSession) -> RustVdecStatus {
    if session.is_null() {
        return RustVdecStatus::InvalidData;
    }
    let s = unsafe { &mut *session };
    match &mut s.backend {
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        SessionBackend::Vaapi(dec) => dec.reset(),
        #[cfg(target_os = "windows")]
        SessionBackend::D3d11(dec) => dec.reset(),
        #[cfg(not(any(
            target_os = "windows",
            all(unix, not(target_os = "macos"), not(target_os = "android"))
        )))]
        SessionBackend::Unsupported => return RustVdecStatus::Unsupported,
    }
    RustVdecStatus::Ok
}

/// # Safety
/// `session` must be valid, `data` must point to `data_len` bytes when `data_len > 0`, and
/// `callback` must be a valid function pointer.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_session_decode(
    session: *mut RustVdecSession,
    data: *const u8,
    data_len: usize,
    timestamp_us: i64,
    duration_us: i64,
    callback: Option<unsafe extern "C" fn(ctx: *mut c_void, frame: *const RustVdecFrame)>,
    callback_ctx: *mut c_void,
) -> RustVdecStatus {
    if session.is_null() || callback.is_none() || (data_len > 0 && data.is_null()) {
        return RustVdecStatus::InvalidData;
    }
    let cb = callback.unwrap();
    let packet = if data_len > 0 {
        unsafe { std::slice::from_raw_parts(data, data_len) }
    } else {
        &[]
    };
    let s = unsafe { &mut *session };

    match &mut s.backend {
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        SessionBackend::Vaapi(dec) => match dec.decode_packet(packet, timestamp_us, duration_us) {
            Ok(frames) => {
                if frames.is_empty() {
                    return RustVdecStatus::NeedMoreData;
                }
                for mut out in frames {
                    let Some(desc) = out.take_dmabuf() else {
                        continue;
                    };
                    let lease_box = Box::new(RustVdecFrameLease {
                        inner: Arc::new(FrameLeaseInner {
                            lease: Arc::clone(&out.lease),
                            keepalive: BackendKeepalive::Vaapi {
                                shared: Arc::clone(&out.shared),
                                slot_index: out.slot_index,
                            },
                        }),
                    });
                    let mut dmabuf = RustVdecDmaBufDesc {
                        fourcc: desc.fourcc,
                        width: desc.width,
                        height: desc.height,
                        num_objects: desc.num_objects,
                        objects: [RustVdecDmaBufObject::default(); 4],
                        num_layers: desc.num_layers,
                        layers: [RustVdecDmaBufLayer::default(); 4],
                    };
                    for i in 0..4 {
                        dmabuf.objects[i] = RustVdecDmaBufObject {
                            fd: desc.objects[i].fd,
                            size: desc.objects[i].size,
                            modifier: desc.objects[i].drm_format_modifier,
                        };
                        dmabuf.layers[i] = RustVdecDmaBufLayer {
                            drm_format: desc.layers[i].drm_format,
                            num_planes: desc.layers[i].num_planes,
                            object_index: desc.layers[i].object_index,
                            offset: desc.layers[i].offset,
                            pitch: desc.layers[i].pitch,
                        };
                    }
                    let ffi_frame = RustVdecFrame {
                        lease: Box::into_raw(lease_box),
                        timestamp_us: out.timestamp_us,
                        duration_us: out.duration_us,
                        width: out.width,
                        height: out.height,
                        display_width: out.display_width,
                        display_height: out.display_height,
                        color_depth: if out.bit_depth == 10 {
                            RustVdecColorDepth::Bit10
                        } else {
                            RustVdecColorDepth::Bit8
                        },
                        color_primaries: out.color_primaries,
                        transfer_characteristics: out.transfer_characteristics,
                        matrix_coefficients: out.matrix_coefficients,
                        full_range: out.full_range,
                        is_d3d11: false,
                        d3d11_texture: ptr::null_mut(),
                        d3d11_array_index: 0,
                        d3d11_shared_handle: ptr::null_mut(),
                        d3d11_same_device: false,
                        dmabuf,
                    };
                    unsafe { cb(callback_ctx, &ffi_frame) };
                    // Callback must clone `ffi_frame.lease` if keeping ownership; drop original handle.
                    unsafe { rust_vdec_frame_release(ffi_frame.lease) };
                }
                RustVdecStatus::Ok
            }
            Err(crate::linux_vaapi::VaapiError::Bitstream(BitstreamError::UnexpectedEof))
            | Err(crate::linux_vaapi::VaapiError::Bitstream(BitstreamError::InvalidSyntax(_)))
            | Err(crate::linux_vaapi::VaapiError::Bitstream(BitstreamError::MissingReference(_))) => {
                RustVdecStatus::InvalidData
            }
            Err(crate::linux_vaapi::VaapiError::Bitstream(
                BitstreamError::UnsupportedFeature(_),
            ))
            | Err(crate::linux_vaapi::VaapiError::UnsupportedProfile) => {
                RustVdecStatus::Unsupported
            }
            Err(crate::linux_vaapi::VaapiError::PoolTimeout) => RustVdecStatus::ResourceExhausted,
            Err(err) => {
                log::warn!("rust_vdec VA-API decode failed: {:?}", err);
                RustVdecStatus::DecodeError
            }
        },
        #[cfg(target_os = "windows")]
        SessionBackend::D3d11(dec) => match dec.decode_packet(packet, timestamp_us, duration_us) {
            Ok(frames) => {
                if frames.is_empty() {
                    return RustVdecStatus::NeedMoreData;
                }
                for mut out in frames {
                    let lease_box = Box::new(RustVdecFrameLease {
                        inner: Arc::new(FrameLeaseInner {
                            lease: Arc::clone(&out.lease),
                            keepalive: BackendKeepalive::D3d11 {
                                shared: Arc::clone(&out.shared),
                            },
                        }),
                    });
                    let shared_handle = out.take_shared_handle();
                    let ffi_frame = RustVdecFrame {
                        lease: Box::into_raw(lease_box),
                        timestamp_us: out.timestamp_us,
                        duration_us: out.duration_us,
                        width: out.width,
                        height: out.height,
                        display_width: out.display_width,
                        display_height: out.display_height,
                        color_depth: if out.bit_depth == 10 {
                            RustVdecColorDepth::Bit10
                        } else {
                            RustVdecColorDepth::Bit8
                        },
                        color_primaries: out.color_primaries,
                        transfer_characteristics: out.transfer_characteristics,
                        matrix_coefficients: out.matrix_coefficients,
                        full_range: out.full_range,
                        is_d3d11: true,
                        d3d11_texture: out.texture_raw,
                        d3d11_array_index: out.array_index,
                        d3d11_shared_handle: shared_handle,
                        d3d11_same_device: out.same_device,
                        dmabuf: RustVdecDmaBufDesc::default(),
                    };
                    unsafe { cb(callback_ctx, &ffi_frame) };
                    unsafe { rust_vdec_frame_release(ffi_frame.lease) };
                }
                RustVdecStatus::Ok
            }
            Err(crate::windows_d3d11::D3d11Error::Bitstream(BitstreamError::UnexpectedEof))
            | Err(crate::windows_d3d11::D3d11Error::Bitstream(BitstreamError::InvalidSyntax(_)))
            | Err(crate::windows_d3d11::D3d11Error::Bitstream(
                BitstreamError::MissingReference(_),
            )) => RustVdecStatus::InvalidData,
            Err(crate::windows_d3d11::D3d11Error::Bitstream(
                BitstreamError::UnsupportedFeature(_),
            ))
            | Err(crate::windows_d3d11::D3d11Error::UnsupportedProfile) => {
                RustVdecStatus::Unsupported
            }
            Err(crate::windows_d3d11::D3d11Error::PoolTimeout) => {
                RustVdecStatus::ResourceExhausted
            }
            Err(err) => {
                log::warn!("rust_vdec D3D11 decode failed: {:?}", err);
                RustVdecStatus::DecodeError
            }
        },
        #[cfg(not(any(
            target_os = "windows",
            all(unix, not(target_os = "macos"), not(target_os = "android"))
        )))]
        SessionBackend::Unsupported => {
            let _ = (cb, callback_ctx, packet, timestamp_us, duration_us);
            RustVdecStatus::Unsupported
        }
    }
}

/// # Safety
/// `lease` must be null or a valid handle returned by `rust_vdec_frame_clone` or passed in
/// `RustVdecFrame::lease`.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_frame_clone(
    lease: *const RustVdecFrameLease,
) -> *mut RustVdecFrameLease {
    if lease.is_null() {
        return ptr::null_mut();
    }
    let inner = unsafe { Arc::clone(&(*lease).inner) };
    Box::into_raw(Box::new(RustVdecFrameLease { inner }))
}

/// # Safety
/// `lease` must be null or a valid pointer previously obtained via `rust_vdec_frame_clone` or
/// `RustVdecFrame::lease`.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_frame_release(lease: *mut RustVdecFrameLease) {
    if !lease.is_null() {
        unsafe { drop(Box::from_raw(lease)) };
    }
}

/// # Safety
/// `lease` must be a valid `RustVdecFrameLease*`, and `refcount_fd` must be a valid OS fd (`>= 0`)
/// representing the DMABuf surface global refcount eventfd.
#[no_mangle]
pub unsafe extern "C" fn rust_vdec_attach_dmabuf_refcount(
    lease: *const RustVdecFrameLease,
    refcount_fd: i32,
) {
    if lease.is_null() || refcount_fd < 0 {
        return;
    }
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    {
        let inner = unsafe { &(*lease).inner };
        if let BackendKeepalive::Vaapi {
            ref shared,
            slot_index,
        } = inner.keepalive
        {
            crate::linux_vaapi::attach_slot_refcount_fd(shared, slot_index, refcount_fd);
        }
    }
    #[cfg(not(all(unix, not(target_os = "macos"), not(target_os = "android"))))]
    {
        let _ = (lease, refcount_fd);
    }
}
