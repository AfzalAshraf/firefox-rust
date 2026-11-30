/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
mod imp {
    use std::ffi::{c_int, c_uint, c_void, CStr, CString};
    use std::ptr;
    use std::sync::Arc;
    use std::time::Duration;

    use parking_lot::Mutex;

    use crate::bitstream::{
        split_vp9_superframe, Av1FrameAction, Av1FrameHeader, Av1Parser, Av1SequenceHeader,
        Av1TileEntry, BitstreamError, Vp9FrameAction, Vp9FrameHeader, Vp9Parser,
        AV1_FRAME_KEY, AV1_REFS_PER_FRAME, AV1_TOTAL_REFS_PER_FRAME, NUM_REF_FRAMES,
    };
    use crate::pool::{SlotBusyCheck, SlotLease, SurfacePool};

    pub type VaStatus = c_int;
    pub type VaDisplay = *mut c_void;
    pub type VaConfigId = u32;
    pub type VaContextId = u32;
    pub type VaSurfaceId = u32;
    pub type VaBufferId = u32;
    pub type VaProfile = c_int;
    pub type VaEntrypoint = c_int;

    pub const VA_STATUS_SUCCESS: VaStatus = 0;
    pub const VA_INVALID_ID: u32 = 0xffff_ffff;
    pub const VA_INVALID_SURFACE: VaSurfaceId = VA_INVALID_ID;
    pub const VA_ATTRIB_NOT_SUPPORTED: u32 = 0x8000_0000;

    pub const VA_PROFILE_VP9_PROFILE0: VaProfile = 19;
    pub const VA_PROFILE_VP9_PROFILE2: VaProfile = 21;
    pub const VA_PROFILE_AV1_PROFILE0: VaProfile = 32;
    pub const VA_PROFILE_AV1_PROFILE1: VaProfile = 33;

    pub const VA_ENTRYPOINT_VLD: VaEntrypoint = 1;
    pub const VA_CONFIG_ATTRIB_RT_FORMAT: c_int = 0;

    pub const VA_RT_FORMAT_YUV420: u32 = 0x0000_0001;
    pub const VA_RT_FORMAT_YUV420_10: u32 = 0x0000_0100;

    pub const VA_FOURCC_NV12: u32 = 0x3231_564e;
    pub const VA_FOURCC_P010: u32 = 0x3031_3050;

    pub const VA_GENERIC_VALUE_TYPE_INTEGER: c_int = 1;
    pub const VA_SURFACE_ATTRIB_SETTABLE: u32 = 0x0000_0002;
    pub const VA_SURFACE_ATTRIB_PIXEL_FORMAT: c_int = 1;
    pub const VA_SURFACE_ATTRIB_MIN_WIDTH: c_int = 2;
    pub const VA_SURFACE_ATTRIB_MAX_WIDTH: c_int = 3;
    pub const VA_SURFACE_ATTRIB_MIN_HEIGHT: c_int = 4;
    pub const VA_SURFACE_ATTRIB_MAX_HEIGHT: c_int = 5;
    pub const VA_SURFACE_ATTRIB_USAGE_HINT: c_int = 8;
    pub const VA_SURFACE_ATTRIB_USAGE_HINT_DECODER: i32 = 0x0000_0001;
    pub const VA_SURFACE_ATTRIB_USAGE_HINT_EXPORT: i32 = 0x0000_0020;

    pub const VA_PROGRESSIVE: c_int = 0x1;
    pub const VA_SLICE_DATA_FLAG_ALL: u32 = 0x0;

    pub const VA_PICTURE_PARAMETER_BUFFER_TYPE: c_int = 0;
    pub const VA_SLICE_PARAMETER_BUFFER_TYPE: c_int = 4;
    pub const VA_SLICE_DATA_BUFFER_TYPE: c_int = 5;

    pub const VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2: u32 = 0x4000_0000;
    pub const VA_EXPORT_SURFACE_READ_ONLY: u32 = 0x0001;
    pub const VA_EXPORT_SURFACE_SEPARATE_LAYERS: u32 = 0x0004;

    const ACQUIRE_TIMEOUT: Duration = Duration::from_millis(2000);

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct VaConfigAttrib {
        pub typ: c_int,
        pub value: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union VaGenericValueUnion {
        pub i: i32,
        pub f: f32,
        pub p: *mut c_void,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct VaGenericValue {
        pub typ: c_int,
        pub value: VaGenericValueUnion,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct VaSurfaceAttrib {
        pub typ: c_int,
        pub flags: u32,
        pub value: VaGenericValue,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaDrmPrimeObject {
        pub fd: c_int,
        pub size: u32,
        pub drm_format_modifier: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaDrmPrimeLayer {
        pub drm_format: u32,
        pub num_planes: u32,
        pub object_index: [u32; 4],
        pub offset: [u32; 4],
        pub pitch: [u32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaDrmPrimeSurfaceDescriptor {
        pub fourcc: u32,
        pub width: u32,
        pub height: u32,
        pub num_objects: u32,
        pub objects: [VaDrmPrimeObject; 4],
        pub num_layers: u32,
        pub layers: [VaDrmPrimeLayer; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaDecPictureParameterBufferVp9 {
        pub frame_width: u16,
        pub frame_height: u16,
        pub reference_frames: [VaSurfaceId; 8],
        pub pic_fields: u32,
        pub filter_level: u8,
        pub sharpness_level: u8,
        pub log2_tile_rows: u8,
        pub log2_tile_columns: u8,
        pub frame_header_length_in_bytes: u8,
        pub first_partition_size: u16,
        pub mb_segment_tree_probs: [u8; 7],
        pub segment_pred_probs: [u8; 3],
        pub profile: u8,
        pub bit_depth: u8,
        pub va_reserved: [u32; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaSegmentParameterVp9 {
        pub segment_flags: u16,
        pub filter_level: [[u8; 2]; 4],
        pub luma_ac_quant_scale: i16,
        pub luma_dc_quant_scale: i16,
        pub chroma_ac_quant_scale: i16,
        pub chroma_dc_quant_scale: i16,
        pub va_reserved: [u32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaSliceParameterBufferVp9 {
        pub slice_data_size: u32,
        pub slice_data_offset: u32,
        pub slice_data_flag: u32,
        pub seg_param: [VaSegmentParameterVp9; 8],
        pub va_reserved: [u32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaSegmentationStructAv1 {
        pub segment_info_fields: u32,
        pub feature_data: [[i16; 8]; 8],
        pub feature_mask: [u8; 8],
        pub va_reserved: [u32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct VaFilmGrainStructAv1 {
        pub film_grain_info_fields: u32,
        pub grain_seed: u16,
        pub num_y_points: u8,
        pub point_y_value: [u8; 14],
        pub point_y_scaling: [u8; 14],
        pub num_cb_points: u8,
        pub point_cb_value: [u8; 10],
        pub point_cb_scaling: [u8; 10],
        pub num_cr_points: u8,
        pub point_cr_value: [u8; 10],
        pub point_cr_scaling: [u8; 10],
        pub ar_coeffs_y: [i8; 24],
        pub ar_coeffs_cb: [i8; 25],
        pub ar_coeffs_cr: [i8; 25],
        pub cb_mult: u8,
        pub cb_luma_mult: u8,
        pub cb_offset: u16,
        pub cr_mult: u8,
        pub cr_luma_mult: u8,
        pub cr_offset: u16,
        pub va_reserved: [u32; 4],
    }

    impl Default for VaFilmGrainStructAv1 {
        fn default() -> Self {
            // SAFETY: all-zero bit pattern is valid for plain C POD fields.
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaWarpedMotionParamsAv1 {
        pub wmtype: u32,
        pub wmmat: [i32; 8],
        pub invalid: u8,
        pub va_reserved: [u32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct VaDecPictureParameterBufferAv1 {
        pub profile: u8,
        pub order_hint_bits_minus_1: u8,
        pub bit_depth_idx: u8,
        pub matrix_coefficients: u8,
        pub seq_info_fields: u32,
        pub current_frame: VaSurfaceId,
        pub current_display_picture: VaSurfaceId,
        pub anchor_frames_num: u8,
        pub anchor_frames_list: *mut VaSurfaceId,
        pub frame_width_minus1: u16,
        pub frame_height_minus1: u16,
        pub output_frame_width_in_tiles_minus_1: u16,
        pub output_frame_height_in_tiles_minus_1: u16,
        pub ref_frame_map: [VaSurfaceId; 8],
        pub ref_frame_idx: [u8; 7],
        pub primary_ref_frame: u8,
        pub order_hint: u8,
        pub seg_info: VaSegmentationStructAv1,
        pub film_grain_info: VaFilmGrainStructAv1,
        pub tile_cols: u8,
        pub tile_rows: u8,
        pub width_in_sbs_minus_1: [u16; 63],
        pub height_in_sbs_minus_1: [u16; 63],
        pub tile_count_minus_1: u16,
        pub context_update_tile_id: u16,
        pub pic_info_fields: u32,
        pub superres_scale_denominator: u8,
        pub interp_filter: u8,
        pub filter_level: [u8; 2],
        pub filter_level_u: u8,
        pub filter_level_v: u8,
        pub loop_filter_info_fields: u8,
        pub ref_deltas: [i8; 8],
        pub mode_deltas: [i8; 2],
        pub base_qindex: u8,
        pub y_dc_delta_q: i8,
        pub u_dc_delta_q: i8,
        pub u_ac_delta_q: i8,
        pub v_dc_delta_q: i8,
        pub v_ac_delta_q: i8,
        pub qmatrix_fields: u16,
        pub mode_control_fields: u32,
        pub cdef_damping_minus_3: u8,
        pub cdef_bits: u8,
        pub cdef_y_strengths: [u8; 8],
        pub cdef_uv_strengths: [u8; 8],
        pub loop_restoration_fields: u16,
        pub wm: [VaWarpedMotionParamsAv1; 7],
        pub va_reserved: [u32; 8],
    }

    impl Default for VaDecPictureParameterBufferAv1 {
        fn default() -> Self {
            // SAFETY: all-zero bit pattern is valid for plain C POD fields.
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VaSliceParameterBufferAv1 {
        pub slice_data_size: u32,
        pub slice_data_offset: u32,
        pub slice_data_flag: u32,
        pub tile_row: u16,
        pub tile_column: u16,
        pub tg_start: u16,
        pub tg_end: u16,
        pub anchor_frame_idx: u8,
        pub tile_idx_in_tile_list: u16,
        pub va_reserved: [u32; 4],
    }

    type FnVaGetDisplayDrm = unsafe extern "C" fn(fd: c_int) -> VaDisplay;
    type FnVaInitialize =
        unsafe extern "C" fn(dpy: VaDisplay, major: *mut c_int, minor: *mut c_int) -> VaStatus;
    type FnVaTerminate = unsafe extern "C" fn(dpy: VaDisplay) -> VaStatus;
    type FnVaMaxNumEntrypoints = unsafe extern "C" fn(dpy: VaDisplay) -> c_int;
    type FnVaQueryConfigEntrypoints = unsafe extern "C" fn(
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint_list: *mut VaEntrypoint,
        num_entrypoints: *mut c_int,
    ) -> VaStatus;
    type FnVaGetConfigAttributes = unsafe extern "C" fn(
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_list: *mut VaConfigAttrib,
        num_attribs: c_int,
    ) -> VaStatus;
    type FnVaCreateConfig = unsafe extern "C" fn(
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        attrib_list: *mut VaConfigAttrib,
        num_attribs: c_int,
        config_id: *mut VaConfigId,
    ) -> VaStatus;
    type FnVaDestroyConfig =
        unsafe extern "C" fn(dpy: VaDisplay, config_id: VaConfigId) -> VaStatus;
    type FnVaQuerySurfaceAttributes = unsafe extern "C" fn(
        dpy: VaDisplay,
        config: VaConfigId,
        attrib_list: *mut VaSurfaceAttrib,
        num_attribs: *mut c_uint,
    ) -> VaStatus;
    type FnVaCreateSurfaces = unsafe extern "C" fn(
        dpy: VaDisplay,
        format: c_uint,
        width: c_uint,
        height: c_uint,
        surfaces: *mut VaSurfaceId,
        num_surfaces: c_uint,
        attrib_list: *mut VaSurfaceAttrib,
        num_attribs: c_uint,
    ) -> VaStatus;
    type FnVaDestroySurfaces = unsafe extern "C" fn(
        dpy: VaDisplay,
        surfaces: *mut VaSurfaceId,
        num_surfaces: c_int,
    ) -> VaStatus;
    type FnVaCreateContext = unsafe extern "C" fn(
        dpy: VaDisplay,
        config_id: VaConfigId,
        picture_width: c_int,
        picture_height: c_int,
        flag: c_int,
        render_targets: *mut VaSurfaceId,
        num_render_targets: c_int,
        context: *mut VaContextId,
    ) -> VaStatus;
    type FnVaDestroyContext =
        unsafe extern "C" fn(dpy: VaDisplay, context: VaContextId) -> VaStatus;
    type FnVaCreateBuffer = unsafe extern "C" fn(
        dpy: VaDisplay,
        context: VaContextId,
        typ: c_int,
        size: c_uint,
        num_elements: c_uint,
        data: *const c_void,
        buf_id: *mut VaBufferId,
    ) -> VaStatus;
    type FnVaDestroyBuffer = unsafe extern "C" fn(dpy: VaDisplay, buf_id: VaBufferId) -> VaStatus;
    type FnVaBeginPicture = unsafe extern "C" fn(
        dpy: VaDisplay,
        context: VaContextId,
        render_target: VaSurfaceId,
    ) -> VaStatus;
    type FnVaRenderPicture = unsafe extern "C" fn(
        dpy: VaDisplay,
        context: VaContextId,
        buffers: *mut VaBufferId,
        num_buffers: c_int,
    ) -> VaStatus;
    type FnVaEndPicture = unsafe extern "C" fn(dpy: VaDisplay, context: VaContextId) -> VaStatus;
    type FnVaSyncSurface =
        unsafe extern "C" fn(dpy: VaDisplay, render_target: VaSurfaceId) -> VaStatus;
    type FnVaExportSurfaceHandle = unsafe extern "C" fn(
        dpy: VaDisplay,
        surface_id: VaSurfaceId,
        mem_type: u32,
        flags: u32,
        descriptor: *mut c_void,
    ) -> VaStatus;

    struct VaLib {
        _va_handle: *mut c_void,
        _va_drm_handle: *mut c_void,
        va_get_display_drm: FnVaGetDisplayDrm,
        va_initialize: FnVaInitialize,
        va_terminate: FnVaTerminate,
        va_max_num_entrypoints: FnVaMaxNumEntrypoints,
        va_query_config_entrypoints: FnVaQueryConfigEntrypoints,
        va_get_config_attributes: FnVaGetConfigAttributes,
        va_create_config: FnVaCreateConfig,
        va_destroy_config: FnVaDestroyConfig,
        va_query_surface_attributes: Option<FnVaQuerySurfaceAttributes>,
        va_create_surfaces: FnVaCreateSurfaces,
        va_destroy_surfaces: FnVaDestroySurfaces,
        va_create_context: FnVaCreateContext,
        va_destroy_context: FnVaDestroyContext,
        va_create_buffer: FnVaCreateBuffer,
        va_destroy_buffer: FnVaDestroyBuffer,
        va_begin_picture: FnVaBeginPicture,
        va_render_picture: FnVaRenderPicture,
        va_end_picture: FnVaEndPicture,
        va_sync_surface: FnVaSyncSurface,
        va_export_surface_handle: FnVaExportSurfaceHandle,
    }

    // SAFETY: loaded function pointers in libva/libva-drm are process-global symbols.
    unsafe impl Send for VaLib {}
    // SAFETY: loaded function pointers in libva/libva-drm are process-global symbols.
    unsafe impl Sync for VaLib {}

    impl Drop for VaLib {
        fn drop(&mut self) {
            unsafe {
                if !self._va_drm_handle.is_null() {
                    libc::dlclose(self._va_drm_handle);
                }
                if !self._va_handle.is_null() {
                    libc::dlclose(self._va_handle);
                }
            }
        }
    }

    unsafe fn load_sym<T>(handle: *mut c_void, name: &[u8]) -> Option<T> {
        let cname = CStr::from_bytes_with_nul(name).ok()?;
        let ptr = libc::dlsym(handle, cname.as_ptr());
        if ptr.is_null() {
            return None;
        }
        Some(std::mem::transmute_copy(&ptr))
    }

    impl VaLib {
        fn load() -> Result<Arc<Self>, VaapiError> {
            let flags = libc::RTLD_LAZY | libc::RTLD_LOCAL;
            let va_names = [c"libva.so.2", c"libva.so"];
            let va_drm_names = [c"libva-drm.so.2", c"libva-drm.so"];

            let mut va_handle = ptr::null_mut();
            for name in va_names {
                va_handle = unsafe { libc::dlopen(name.as_ptr(), flags) };
                if !va_handle.is_null() {
                    break;
                }
            }
            if va_handle.is_null() {
                return Err(VaapiError::LibraryUnavailable("libva.so.2"));
            }

            let mut va_drm_handle = ptr::null_mut();
            for name in va_drm_names {
                va_drm_handle = unsafe { libc::dlopen(name.as_ptr(), flags) };
                if !va_drm_handle.is_null() {
                    break;
                }
            }
            if va_drm_handle.is_null() {
                unsafe { libc::dlclose(va_handle) };
                return Err(VaapiError::LibraryUnavailable("libva-drm.so.2"));
            }

            let lib = unsafe {
                let Some(va_get_display_drm) = load_sym(va_drm_handle, b"vaGetDisplayDRM\0") else {
                    libc::dlclose(va_drm_handle);
                    libc::dlclose(va_handle);
                    return Err(VaapiError::SymbolMissing("vaGetDisplayDRM"));
                };
                let (
                    Some(va_initialize),
                    Some(va_terminate),
                    Some(va_max_num_entrypoints),
                    Some(va_query_config_entrypoints),
                    Some(va_get_config_attributes),
                    Some(va_create_config),
                    Some(va_destroy_config),
                    Some(va_create_surfaces),
                    Some(va_destroy_surfaces),
                    Some(va_create_context),
                    Some(va_destroy_context),
                    Some(va_create_buffer),
                    Some(va_destroy_buffer),
                    Some(va_begin_picture),
                    Some(va_render_picture),
                    Some(va_end_picture),
                    Some(va_sync_surface),
                    Some(va_export_surface_handle),
                ) = (
                    load_sym(va_handle, b"vaInitialize\0"),
                    load_sym(va_handle, b"vaTerminate\0"),
                    load_sym(va_handle, b"vaMaxNumEntrypoints\0"),
                    load_sym(va_handle, b"vaQueryConfigEntrypoints\0"),
                    load_sym(va_handle, b"vaGetConfigAttributes\0"),
                    load_sym(va_handle, b"vaCreateConfig\0"),
                    load_sym(va_handle, b"vaDestroyConfig\0"),
                    load_sym(va_handle, b"vaCreateSurfaces\0"),
                    load_sym(va_handle, b"vaDestroySurfaces\0"),
                    load_sym(va_handle, b"vaCreateContext\0"),
                    load_sym(va_handle, b"vaDestroyContext\0"),
                    load_sym(va_handle, b"vaCreateBuffer\0"),
                    load_sym(va_handle, b"vaDestroyBuffer\0"),
                    load_sym(va_handle, b"vaBeginPicture\0"),
                    load_sym(va_handle, b"vaRenderPicture\0"),
                    load_sym(va_handle, b"vaEndPicture\0"),
                    load_sym(va_handle, b"vaSyncSurface\0"),
                    load_sym(va_handle, b"vaExportSurfaceHandle\0"),
                ) else {
                    libc::dlclose(va_drm_handle);
                    libc::dlclose(va_handle);
                    return Err(VaapiError::SymbolMissing("libva core symbols"));
                };
                let va_query_surface_attributes =
                    load_sym(va_handle, b"vaQuerySurfaceAttributes\0");

                Self {
                    _va_handle: va_handle,
                    _va_drm_handle: va_drm_handle,
                    va_get_display_drm,
                    va_initialize,
                    va_terminate,
                    va_max_num_entrypoints,
                    va_query_config_entrypoints,
                    va_get_config_attributes,
                    va_create_config,
                    va_destroy_config,
                    va_query_surface_attributes,
                    va_create_surfaces,
                    va_destroy_surfaces,
                    va_create_context,
                    va_destroy_context,
                    va_create_buffer,
                    va_destroy_buffer,
                    va_begin_picture,
                    va_render_picture,
                    va_end_picture,
                    va_sync_surface,
                    va_export_surface_handle,
                }
            };

            Ok(Arc::new(lib))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Codec {
        Vp9,
        Av1,
    }

    #[derive(Debug)]
    pub enum VaapiError {
        LibraryUnavailable(&'static str),
        SymbolMissing(&'static str),
        DeviceOpenFailed,
        UnsupportedProfile,
        VaError(&'static str, VaStatus),
        Bitstream(BitstreamError),
        PoolTimeout,
        InvalidDimensions,
    }

    impl From<BitstreamError> for VaapiError {
        fn from(err: BitstreamError) -> Self {
            Self::Bitstream(err)
        }
    }

    struct SlotFds {
        fds: Vec<Mutex<Vec<c_int>>>,
    }

    impl SlotFds {
        fn new(count: usize) -> Self {
            let mut fds = Vec::with_capacity(count);
            for _ in 0..count {
                fds.push(Mutex::new(Vec::new()));
            }
            Self { fds }
        }

        fn push_dup(&self, slot: usize, raw_fd: c_int) {
            if raw_fd < 0 || slot >= self.fds.len() {
                return;
            }
            let dup_fd = unsafe { libc::fcntl(raw_fd, libc::F_DUPFD_CLOEXEC, 0) };
            if dup_fd >= 0 {
                self.fds[slot].lock().push(dup_fd);
            }
        }
    }

    impl Drop for SlotFds {
        fn drop(&mut self) {
            for slot in &self.fds {
                let mut list = slot.lock();
                for fd in list.drain(..) {
                    if fd >= 0 {
                        unsafe { libc::close(fd) };
                    }
                }
            }
        }
    }

    struct VaapiBusyCheck {
        slot_fds: Arc<SlotFds>,
    }

    impl SlotBusyCheck for VaapiBusyCheck {
        fn is_busy(&self, slot_index: usize) -> bool {
            let Some(slot) = self.slot_fds.fds.get(slot_index) else {
                return false;
            };
            let mut list = slot.lock();
            let mut any_busy = false;
            list.retain(|&fd| {
                if fd < 0 {
                    return false;
                }
                let mut pfd = libc::pollfd {
                    fd,
                    events: libc::POLLIN,
                    revents: 0,
                };
                let ret = unsafe { libc::poll(&mut pfd, 1, 0) };
                if ret > 0 && (pfd.revents & libc::POLLIN) != 0 {
                    any_busy = true;
                    true
                } else {
                    unsafe { libc::close(fd) };
                    false
                }
            });
            any_busy
        }
    }

    pub struct VaapiShared {
        lib: Arc<VaLib>,
        dpy: VaDisplay,
        config_id: VaConfigId,
        context_id: VaContextId,
        surfaces: Vec<VaSurfaceId>,
        drm_fd: c_int,
        slot_fds: Arc<SlotFds>,
    }

    // SAFETY: VA-API driver state is synchronized per session, and drop only destroys objects once
    // all SlotLeases holding Arc<VaapiShared> are released.
    unsafe impl Send for VaapiShared {}
    // SAFETY: SlotFds is Mutex-guarded; read-only fields never mutate after construction.
    unsafe impl Sync for VaapiShared {}

    impl Drop for VaapiShared {
        fn drop(&mut self) {
            unsafe {
                if self.context_id != VA_INVALID_ID {
                    (self.lib.va_destroy_context)(self.dpy, self.context_id);
                }
                if !self.surfaces.is_empty() {
                    (self.lib.va_destroy_surfaces)(
                        self.dpy,
                        self.surfaces.as_mut_ptr(),
                        self.surfaces.len() as c_int,
                    );
                }
                if self.config_id != VA_INVALID_ID {
                    (self.lib.va_destroy_config)(self.dpy, self.config_id);
                }
                if !self.dpy.is_null() {
                    (self.lib.va_terminate)(self.dpy);
                }
                if self.drm_fd >= 0 {
                    libc::close(self.drm_fd);
                }
            }
        }
    }

    pub struct VaapiFrameOutput {
        pub lease: Arc<SlotLease>,
        pub shared: Arc<VaapiShared>,
        pub slot_index: usize,
        pub timestamp_us: i64,
        pub duration_us: i64,
        pub width: u32,
        pub height: u32,
        pub display_width: u32,
        pub display_height: u32,
        pub bit_depth: u8,
        pub color_primaries: u8,
        pub transfer_characteristics: u8,
        pub matrix_coefficients: u8,
        pub full_range: bool,
        pub dmabuf: Option<VaDrmPrimeSurfaceDescriptor>,
    }

    impl VaapiFrameOutput {
        pub fn take_dmabuf(&mut self) -> Option<VaDrmPrimeSurfaceDescriptor> {
            self.dmabuf.take()
        }
    }

    impl Drop for VaapiFrameOutput {
        fn drop(&mut self) {
            if let Some(desc) = self.dmabuf.take() {
                for i in 0..desc.num_objects.min(4) as usize {
                    if desc.objects[i].fd >= 0 {
                        unsafe { libc::close(desc.objects[i].fd) };
                    }
                }
            }
        }
    }

    #[derive(Clone)]
    struct Vp9DpbEntry {
        lease: Arc<SlotLease>,
        surface_id: VaSurfaceId,
        width: u32,
        height: u32,
        bit_depth: u8,
        color_primaries: u8,
        transfer_characteristics: u8,
        matrix_coefficients: u8,
        full_range: bool,
    }

    #[derive(Clone)]
    struct Av1DpbEntry {
        ref_lease: Arc<SlotLease>,
        ref_surface_id: VaSurfaceId,
        display_lease: Arc<SlotLease>,
        display_surface_id: VaSurfaceId,
        width: u32,
        height: u32,
        display_width: u32,
        display_height: u32,
        bit_depth: u8,
        color_primaries: u8,
        transfer_characteristics: u8,
        matrix_coefficients: u8,
        full_range: bool,
    }

    fn open_drm_fd(provided_fd: c_int) -> Result<c_int, VaapiError> {
        if provided_fd >= 0 {
            let dup_fd = unsafe { libc::fcntl(provided_fd, libc::F_DUPFD_CLOEXEC, 0) };
            if dup_fd >= 0 {
                return Ok(dup_fd);
            }
        }
        for idx in 128..136 {
            let path = format!("/dev/dri/renderD{idx}");
            if let Ok(cpath) = CString::new(path) {
                let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
                if fd >= 0 {
                    return Ok(fd);
                }
            }
        }
        Err(VaapiError::DeviceOpenFailed)
    }

    fn map_profile(codec: Codec, profile_num: u8, bit_depth: u8) -> Result<VaProfile, VaapiError> {
        match codec {
            Codec::Vp9 => {
                if bit_depth == 10 || profile_num == 2 {
                    Ok(VA_PROFILE_VP9_PROFILE2)
                } else if profile_num == 0 && bit_depth == 8 {
                    Ok(VA_PROFILE_VP9_PROFILE0)
                } else {
                    Err(VaapiError::UnsupportedProfile)
                }
            }
            Codec::Av1 => {
                if profile_num == 0 {
                    Ok(VA_PROFILE_AV1_PROFILE0)
                } else if profile_num == 1 {
                    Ok(VA_PROFILE_AV1_PROFILE1)
                } else {
                    Err(VaapiError::UnsupportedProfile)
                }
            }
        }
    }

    fn check_va_profile_support(
        lib: &VaLib,
        dpy: VaDisplay,
        profile: VaProfile,
        rt_format: u32,
    ) -> bool {
        let max_ep = unsafe { (lib.va_max_num_entrypoints)(dpy) };
        if max_ep <= 0 || max_ep > 128 {
            return false;
        }
        let mut eps = vec![0 as VaEntrypoint; max_ep as usize];
        let mut num_ep: c_int = 0;
        let st = unsafe {
            (lib.va_query_config_entrypoints)(dpy, profile, eps.as_mut_ptr(), &mut num_ep)
        };
        if st != VA_STATUS_SUCCESS || num_ep <= 0 {
            return false;
        }
        if !eps[..num_ep as usize].contains(&VA_ENTRYPOINT_VLD) {
            return false;
        }
        let mut attrib = VaConfigAttrib {
            typ: VA_CONFIG_ATTRIB_RT_FORMAT,
            value: 0,
        };
        let st = unsafe {
            (lib.va_get_config_attributes)(dpy, profile, VA_ENTRYPOINT_VLD, &mut attrib, 1)
        };
        if st != VA_STATUS_SUCCESS || attrib.value == VA_ATTRIB_NOT_SUPPORTED {
            return false;
        }
        (attrib.value & rt_format) != 0
    }

    fn align_up(v: u32, align: u32) -> u32 {
        (v + align - 1) & !(align - 1)
    }

    fn map_vp9_colorspace(cs: u8) -> (u8, u8, u8) {
        // VP9 color_space: 0=unknown, 1=BT.601, 2=BT.709, 3=SMPTE-170, 4=SMPTE-240, 5=BT.2020, 6=Reserved, 7=sRGB
        // Return TC_UNSPECIFIED (2) for BT.2020 so container HDR transfer (PQ/HLG) is preserved.
        match cs {
            1 | 3 => (6, 6, 6),
            2 => (1, 1, 1),
            4 => (7, 7, 7),
            5 => (9, 2, 9),
            _ => (2, 2, 2),
        }
    }

    struct BufferListGuard<'a> {
        lib: &'a VaLib,
        dpy: VaDisplay,
        ids: Vec<VaBufferId>,
    }

    impl<'a> BufferListGuard<'a> {
        fn new(lib: &'a VaLib, dpy: VaDisplay) -> Self {
            Self {
                lib,
                dpy,
                ids: Vec::new(),
            }
        }

        fn create(
            &mut self,
            ctx: VaContextId,
            typ: c_int,
            elem_size: usize,
            num_elems: usize,
            data: *const c_void,
        ) -> Result<VaBufferId, VaapiError> {
            let mut buf_id: VaBufferId = VA_INVALID_ID;
            let st = unsafe {
                (self.lib.va_create_buffer)(
                    self.dpy,
                    ctx,
                    typ,
                    elem_size as c_uint,
                    num_elems as c_uint,
                    data,
                    &mut buf_id,
                )
            };
            if st != VA_STATUS_SUCCESS || buf_id == VA_INVALID_ID {
                return Err(VaapiError::VaError("vaCreateBuffer", st));
            }
            self.ids.push(buf_id);
            Ok(buf_id)
        }
    }

    impl Drop for BufferListGuard<'_> {
        fn drop(&mut self) {
            for id in self.ids.drain(..) {
                unsafe {
                    (self.lib.va_destroy_buffer)(self.dpy, id);
                }
            }
        }
    }

    pub fn probe_support_for_size(
        codec: Codec,
        bit_depth: u8,
        width: u32,
        height: u32,
        provided_drm_fd: c_int,
    ) -> bool {
        let Ok(lib) = VaLib::load() else {
            return false;
        };
        let Ok(drm_fd) = open_drm_fd(provided_drm_fd) else {
            return false;
        };
        let dpy = unsafe { (lib.va_get_display_drm)(drm_fd) };
        if dpy.is_null() {
            unsafe { libc::close(drm_fd) };
            return false;
        }
        let mut major = 0;
        let mut minor = 0;
        let st = unsafe { (lib.va_initialize)(dpy, &mut major, &mut minor) };
        if st != VA_STATUS_SUCCESS {
            unsafe { libc::close(drm_fd) };
            return false;
        }
        let rt_format = if bit_depth == 10 {
            VA_RT_FORMAT_YUV420_10
        } else {
            VA_RT_FORMAT_YUV420
        };
        let profile = match codec {
            Codec::Vp9 => {
                if bit_depth == 10 {
                    VA_PROFILE_VP9_PROFILE2
                } else {
                    VA_PROFILE_VP9_PROFILE0
                }
            }
            Codec::Av1 => VA_PROFILE_AV1_PROFILE0,
        };
        let mut supported = check_va_profile_support(&lib, dpy, profile, rt_format);

        if supported && width > 0 && height > 0 {
            if let Some(query_surface_attribs) = lib.va_query_surface_attributes {
                let mut cfg_attrib = VaConfigAttrib {
                    typ: VA_CONFIG_ATTRIB_RT_FORMAT,
                    value: rt_format,
                };
                let mut config_id: VaConfigId = VA_INVALID_ID;
                let st_cfg = unsafe {
                    (lib.va_create_config)(
                        dpy,
                        profile,
                        VA_ENTRYPOINT_VLD,
                        &mut cfg_attrib,
                        1,
                        &mut config_id,
                    )
                };
                if st_cfg == VA_STATUS_SUCCESS && config_id != VA_INVALID_ID {
                    let mut num_attribs: c_uint = 0;
                    let st_count = unsafe {
                        query_surface_attribs(dpy, config_id, ptr::null_mut(), &mut num_attribs)
                    };
                    if st_count == VA_STATUS_SUCCESS && num_attribs > 0 && num_attribs <= 1024 {
                        let mut attribs = vec![
                            VaSurfaceAttrib {
                                typ: 0,
                                flags: 0,
                                value: VaGenericValue {
                                    typ: 0,
                                    value: VaGenericValueUnion { i: 0 },
                                },
                            };
                            num_attribs as usize
                        ];
                        let st_list = unsafe {
                            query_surface_attribs(
                                dpy,
                                config_id,
                                attribs.as_mut_ptr(),
                                &mut num_attribs,
                            )
                        };
                        if st_list == VA_STATUS_SUCCESS {
                            for attr in attribs.iter().take(num_attribs as usize) {
                                if attr.value.typ != VA_GENERIC_VALUE_TYPE_INTEGER {
                                    continue;
                                }
                                let val = unsafe { attr.value.value.i };
                                if val <= 0 {
                                    continue;
                                }
                                let uval = val as u32;
                                match attr.typ {
                                    VA_SURFACE_ATTRIB_MIN_WIDTH if width < uval => {
                                        supported = false
                                    }
                                    VA_SURFACE_ATTRIB_MAX_WIDTH if width > uval => {
                                        supported = false
                                    }
                                    VA_SURFACE_ATTRIB_MIN_HEIGHT if height < uval => {
                                        supported = false
                                    }
                                    VA_SURFACE_ATTRIB_MAX_HEIGHT if height > uval => {
                                        supported = false
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    unsafe {
                        (lib.va_destroy_config)(dpy, config_id);
                    }
                }
            }
        }

        unsafe {
            (lib.va_terminate)(dpy);
            libc::close(drm_fd);
        }
        supported
    }

    pub fn probe_support(codec: Codec, bit_depth: u8, provided_drm_fd: c_int) -> bool {
        probe_support_for_size(codec, bit_depth, 0, 0, provided_drm_fd)
    }

    pub fn attach_slot_refcount_fd(shared: &Arc<VaapiShared>, slot_index: usize, raw_fd: c_int) {
        shared.slot_fds.push_dup(slot_index, raw_fd);
    }

    pub struct VaapiDecoder {
        lib: Arc<VaLib>,
        codec: Codec,
        owned_drm_fd: Option<c_int>,
        requested_pool_size: usize,
        coded_width: u32,
        coded_height: u32,
        bit_depth: u8,
        profile_num: u8,
        shared: Option<Arc<VaapiShared>>,
        pool: Option<SurfacePool>,
        vp9_parser: Vp9Parser,
        av1_parser: Av1Parser,
        vp9_dpb: [Option<Vp9DpbEntry>; NUM_REF_FRAMES],
        av1_dpb: [Option<Av1DpbEntry>; NUM_REF_FRAMES],
    }

    impl Drop for VaapiDecoder {
        fn drop(&mut self) {
            self.vp9_dpb = Default::default();
            self.av1_dpb = Default::default();
            self.pool = None;
            self.shared = None;
            if let Some(fd) = self.owned_drm_fd.take() {
                unsafe { libc::close(fd) };
            }
        }
    }

    impl VaapiDecoder {
        pub fn new(
            codec: Codec,
            width: u32,
            height: u32,
            bit_depth: u8,
            pool_size: usize,
            provided_drm_fd: c_int,
            extradata: &[u8],
        ) -> Result<Self, VaapiError> {
            if width == 0 || height == 0 || width > 16384 || height > 16384 {
                return Err(VaapiError::InvalidDimensions);
            }
            let lib = VaLib::load()?;
            let owned_drm_fd = if provided_drm_fd >= 0 {
                let dup = unsafe { libc::fcntl(provided_drm_fd, libc::F_DUPFD_CLOEXEC, 0) };
                if dup >= 0 {
                    Some(dup)
                } else {
                    None
                }
            } else {
                None
            };
            let mut av1_parser = Av1Parser::new();
            if codec == Codec::Av1 && !extradata.is_empty() {
                let _ = av1_parser.parse_extradata(extradata);
            }
            let effective_pool = pool_size.clamp(12, 32);
            let mut dec = Self {
                lib,
                codec,
                owned_drm_fd,
                requested_pool_size: effective_pool,
                coded_width: width.max(16),
                coded_height: height.max(16),
                bit_depth,
                profile_num: if bit_depth == 10 && codec == Codec::Vp9 {
                    2
                } else {
                    0
                },
                shared: None,
                pool: None,
                vp9_parser: Vp9Parser::new(),
                av1_parser,
                vp9_dpb: Default::default(),
                av1_dpb: Default::default(),
            };
            dec.allocate_pipeline(dec.coded_width, dec.coded_height, bit_depth, dec.profile_num)?;
            Ok(dec)
        }

        fn allocate_pipeline(
            &mut self,
            width: u32,
            height: u32,
            bit_depth: u8,
            profile_num: u8,
        ) -> Result<(), VaapiError> {
            if width == 0 || height == 0 || width > 16384 || height > 16384 {
                return Err(VaapiError::InvalidDimensions);
            }
            // Drop old pool & shared resources cleanly before recreating.
            self.vp9_dpb = Default::default();
            self.av1_dpb = Default::default();
            self.pool = None;
            self.shared = None;

            let drm_fd = open_drm_fd(self.owned_drm_fd.unwrap_or(-1))?;
            let dpy = unsafe { (self.lib.va_get_display_drm)(drm_fd) };
            if dpy.is_null() {
                unsafe { libc::close(drm_fd) };
                return Err(VaapiError::DeviceOpenFailed);
            }
            let mut major = 0;
            let mut minor = 0;
            let st = unsafe { (self.lib.va_initialize)(dpy, &mut major, &mut minor) };
            if st != VA_STATUS_SUCCESS {
                unsafe { libc::close(drm_fd) };
                return Err(VaapiError::VaError("vaInitialize", st));
            }

            let profile = match map_profile(self.codec, profile_num, bit_depth) {
                Ok(p) => p,
                Err(e) => {
                    unsafe {
                        (self.lib.va_terminate)(dpy);
                        libc::close(drm_fd);
                    }
                    return Err(e);
                }
            };
            let rt_format = if bit_depth == 10 {
                VA_RT_FORMAT_YUV420_10
            } else {
                VA_RT_FORMAT_YUV420
            };
            if !check_va_profile_support(&self.lib, dpy, profile, rt_format) {
                unsafe {
                    (self.lib.va_terminate)(dpy);
                    libc::close(drm_fd);
                }
                return Err(VaapiError::UnsupportedProfile);
            }

            let mut config_attrib = VaConfigAttrib {
                typ: VA_CONFIG_ATTRIB_RT_FORMAT,
                value: rt_format,
            };
            let mut config_id: VaConfigId = VA_INVALID_ID;
            let st = unsafe {
                (self.lib.va_create_config)(
                    dpy,
                    profile,
                    VA_ENTRYPOINT_VLD,
                    &mut config_attrib,
                    1,
                    &mut config_id,
                )
            };
            if st != VA_STATUS_SUCCESS || config_id == VA_INVALID_ID {
                unsafe {
                    (self.lib.va_terminate)(dpy);
                    libc::close(drm_fd);
                }
                return Err(VaapiError::VaError("vaCreateConfig", st));
            }

            let align = match self.codec {
                Codec::Av1 => 64,
                Codec::Vp9 => 16,
            };
            let surf_w = align_up(width, align);
            let surf_h = align_up(height, align);
            let fourcc = if bit_depth == 10 {
                VA_FOURCC_P010
            } else {
                VA_FOURCC_NV12
            };

            let mut surfaces = vec![VA_INVALID_SURFACE; self.requested_pool_size];
            let mut attribs_full = [
                VaSurfaceAttrib {
                    typ: VA_SURFACE_ATTRIB_PIXEL_FORMAT,
                    flags: VA_SURFACE_ATTRIB_SETTABLE,
                    value: VaGenericValue {
                        typ: VA_GENERIC_VALUE_TYPE_INTEGER,
                        value: VaGenericValueUnion { i: fourcc as i32 },
                    },
                },
                VaSurfaceAttrib {
                    typ: VA_SURFACE_ATTRIB_USAGE_HINT,
                    flags: VA_SURFACE_ATTRIB_SETTABLE,
                    value: VaGenericValue {
                        typ: VA_GENERIC_VALUE_TYPE_INTEGER,
                        value: VaGenericValueUnion {
                            i: VA_SURFACE_ATTRIB_USAGE_HINT_DECODER
                                | VA_SURFACE_ATTRIB_USAGE_HINT_EXPORT,
                        },
                    },
                },
            ];
            let mut st = unsafe {
                (self.lib.va_create_surfaces)(
                    dpy,
                    rt_format,
                    surf_w,
                    surf_h,
                    surfaces.as_mut_ptr(),
                    surfaces.len() as c_uint,
                    attribs_full.as_mut_ptr(),
                    attribs_full.len() as c_uint,
                )
            };
            if st != VA_STATUS_SUCCESS {
                st = unsafe {
                    (self.lib.va_create_surfaces)(
                        dpy,
                        rt_format,
                        surf_w,
                        surf_h,
                        surfaces.as_mut_ptr(),
                        surfaces.len() as c_uint,
                        attribs_full.as_mut_ptr(),
                        1,
                    )
                };
            }
            if st != VA_STATUS_SUCCESS {
                st = unsafe {
                    (self.lib.va_create_surfaces)(
                        dpy,
                        rt_format,
                        surf_w,
                        surf_h,
                        surfaces.as_mut_ptr(),
                        surfaces.len() as c_uint,
                        ptr::null_mut(),
                        0,
                    )
                };
            }
            if st != VA_STATUS_SUCCESS {
                unsafe {
                    (self.lib.va_destroy_config)(dpy, config_id);
                    (self.lib.va_terminate)(dpy);
                    libc::close(drm_fd);
                }
                return Err(VaapiError::VaError("vaCreateSurfaces", st));
            }

            let mut context_id: VaContextId = VA_INVALID_ID;
            let st = unsafe {
                (self.lib.va_create_context)(
                    dpy,
                    config_id,
                    surf_w as c_int,
                    surf_h as c_int,
                    VA_PROGRESSIVE,
                    surfaces.as_mut_ptr(),
                    surfaces.len() as c_int,
                    &mut context_id,
                )
            };
            if st != VA_STATUS_SUCCESS || context_id == VA_INVALID_ID {
                unsafe {
                    (self.lib.va_destroy_surfaces)(
                        dpy,
                        surfaces.as_mut_ptr(),
                        surfaces.len() as c_int,
                    );
                    (self.lib.va_destroy_config)(dpy, config_id);
                    (self.lib.va_terminate)(dpy);
                    libc::close(drm_fd);
                }
                return Err(VaapiError::VaError("vaCreateContext", st));
            }

            let slot_fds = Arc::new(SlotFds::new(surfaces.len()));
            let busy_check = Arc::new(VaapiBusyCheck {
                slot_fds: Arc::clone(&slot_fds),
            });
            let pool = SurfacePool::new(surfaces.len(), busy_check);
            let shared = Arc::new(VaapiShared {
                lib: Arc::clone(&self.lib),
                dpy,
                config_id,
                context_id,
                surfaces,
                drm_fd,
                slot_fds,
            });

            self.coded_width = width;
            self.coded_height = height;
            self.bit_depth = bit_depth;
            self.profile_num = profile_num;
            self.shared = Some(shared);
            self.pool = Some(pool);
            Ok(())
        }

        pub fn reset(&mut self) {
            self.vp9_parser.reset();
            self.av1_parser.reset();
            self.vp9_dpb = Default::default();
            self.av1_dpb = Default::default();
        }

        pub fn decode_packet(
            &mut self,
            data: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Vec<VaapiFrameOutput>, VaapiError> {
            match self.codec {
                Codec::Vp9 => self.decode_vp9_packet(data, timestamp_us, duration_us),
                Codec::Av1 => self.decode_av1_packet(data, timestamp_us, duration_us),
            }
        }

        fn export_surface(
            &self,
            shared: &Arc<VaapiShared>,
            surface_id: VaSurfaceId,
        ) -> Result<VaDrmPrimeSurfaceDescriptor, VaapiError> {
            let st = unsafe { (shared.lib.va_sync_surface)(shared.dpy, surface_id) };
            if st != VA_STATUS_SUCCESS {
                return Err(VaapiError::VaError("vaSyncSurface", st));
            }
            let mut desc = VaDrmPrimeSurfaceDescriptor::default();
            for obj in &mut desc.objects {
                obj.fd = -1;
            }
            let st = unsafe {
                (shared.lib.va_export_surface_handle)(
                    shared.dpy,
                    surface_id,
                    VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2,
                    VA_EXPORT_SURFACE_READ_ONLY | VA_EXPORT_SURFACE_SEPARATE_LAYERS,
                    (&mut desc as *mut VaDrmPrimeSurfaceDescriptor).cast::<c_void>(),
                )
            };
            if st != VA_STATUS_SUCCESS {
                for i in 0..desc.num_objects.min(4) as usize {
                    if desc.objects[i].fd >= 0 {
                        unsafe { libc::close(desc.objects[i].fd) };
                    }
                }
                return Err(VaapiError::VaError("vaExportSurfaceHandle", st));
            }
            Ok(desc)
        }

        fn decode_vp9_packet(
            &mut self,
            data: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Vec<VaapiFrameOutput>, VaapiError> {
            let subframes = split_vp9_superframe(data)?;
            let mut outputs = Vec::new();
            for subframe in subframes {
                match self.vp9_parser.parse_subframe(subframe)? {
                    Vp9FrameAction::ShowExisting { ref_slot } => {
                        let entry = self.vp9_dpb[ref_slot as usize]
                            .clone()
                            .ok_or(VaapiError::Bitstream(BitstreamError::MissingReference(
                                ref_slot,
                            )))?;
                        let shared = self.shared.as_ref().ok_or(VaapiError::PoolTimeout)?.clone();
                        let desc = self.export_surface(&shared, entry.surface_id)?;
                        let slot_index = entry.lease.slot_index();
                        outputs.push(VaapiFrameOutput {
                            lease: entry.lease,
                            shared,
                            slot_index,
                            timestamp_us,
                            duration_us,
                            width: entry.width,
                            height: entry.height,
                            display_width: entry.width,
                            display_height: entry.height,
                            bit_depth: entry.bit_depth,
                            color_primaries: entry.color_primaries,
                            transfer_characteristics: entry.transfer_characteristics,
                            matrix_coefficients: entry.matrix_coefficients,
                            full_range: entry.full_range,
                            dmabuf: Some(desc),
                        });
                    }
                    Vp9FrameAction::DecodeFrame { header, slice_data } => {
                        if header.width != self.coded_width
                            || header.height != self.coded_height
                            || header.bit_depth != self.bit_depth
                            || header.profile != self.profile_num
                        {
                            self.allocate_pipeline(
                                header.width,
                                header.height,
                                header.bit_depth,
                                header.profile,
                            )?;
                        }
                        if let Some(out) = self.submit_vp9_frame(
                            &header,
                            slice_data,
                            timestamp_us,
                            duration_us,
                        )? {
                            outputs.push(out);
                        }
                    }
                }
            }
            Ok(outputs)
        }

        fn submit_vp9_frame(
            &mut self,
            header: &Vp9FrameHeader,
            slice_data: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Option<VaapiFrameOutput>, VaapiError> {
            let pool = self.pool.as_ref().ok_or(VaapiError::PoolTimeout)?;
            let lease = Arc::new(
                pool.acquire(ACQUIRE_TIMEOUT)
                    .ok_or(VaapiError::PoolTimeout)?,
            );
            let shared = self.shared.as_ref().ok_or(VaapiError::PoolTimeout)?.clone();
            let slot_index = lease.slot_index();
            let target_surface = shared.surfaces[slot_index];

            let mcomp_filter = header.filtermode ^ u8::from(header.filtermode <= 1);
            let allow_hp_mv = if header.keyframe {
                0
            } else {
                u32::from(header.highprecisionmvs)
            };
            let pic_fields: u32 = ((header.subsampling_x as u32 & 1) << 0)
                | ((header.subsampling_y as u32 & 1) << 1)
                | ((u32::from(!header.keyframe) & 1) << 2)
                | ((u32::from(!header.invisible) & 1) << 3)
                | ((u32::from(header.errorres) & 1) << 4)
                | ((u32::from(header.intraonly) & 1) << 5)
                | ((allow_hp_mv & 1) << 6)
                | (((mcomp_filter as u32) & 0x7) << 7)
                | ((u32::from(header.parallelmode) & 1) << 10)
                | (((header.resetctx as u32) & 0x3) << 11)
                | ((u32::from(header.refreshctx) & 1) << 13)
                | (((header.framectxid as u32) & 0x3) << 14)
                | ((u32::from(header.seg_enabled) & 1) << 16)
                | ((u32::from(header.seg_temporal) & 1) << 17)
                | ((u32::from(header.seg_update_map) & 1) << 18)
                | (((header.refidx[0] as u32) & 0x7) << 19)
                | (((header.signbias[0] as u32) & 1) << 22)
                | (((header.refidx[1] as u32) & 0x7) << 23)
                | (((header.signbias[1] as u32) & 1) << 26)
                | (((header.refidx[2] as u32) & 0x7) << 27)
                | (((header.signbias[2] as u32) & 1) << 30)
                | ((u32::from(header.lossless) & 1) << 31);

            let mut reference_frames = [VA_INVALID_SURFACE; 8];
            for i in 0..NUM_REF_FRAMES {
                if let Some(ref entry) = self.vp9_dpb[i] {
                    reference_frames[i] = entry.surface_id;
                }
            }

            let pic_param = VaDecPictureParameterBufferVp9 {
                frame_width: header.width as u16,
                frame_height: header.height as u16,
                reference_frames,
                pic_fields,
                filter_level: header.lf_level,
                sharpness_level: header.lf_sharpness,
                log2_tile_rows: header.log2_tile_rows,
                log2_tile_columns: header.log2_tile_cols,
                frame_header_length_in_bytes: header.uncompressed_header_size.min(255) as u8,
                first_partition_size: header.compressed_header_size,
                mb_segment_tree_probs: header.seg_prob,
                segment_pred_probs: if header.seg_temporal {
                    header.seg_pred_prob
                } else {
                    [255; 3]
                },
                profile: header.profile,
                bit_depth: header.bit_depth,
                va_reserved: [0; 8],
            };

            let mut slice_param = VaSliceParameterBufferVp9 {
                slice_data_size: slice_data.len() as u32,
                slice_data_offset: 0,
                slice_data_flag: VA_SLICE_DATA_FLAG_ALL,
                seg_param: [VaSegmentParameterVp9::default(); 8],
                va_reserved: [0; 4],
            };
            for i in 0..8 {
                let seg = &header.seg_feat[i];
                let flags = (u16::from(seg.ref_enabled) & 1)
                    | (((seg.ref_val as u16) & 0x3) << 1)
                    | ((u16::from(seg.skip_enabled) & 1) << 3);
                slice_param.seg_param[i] = VaSegmentParameterVp9 {
                    segment_flags: flags,
                    filter_level: seg.lflvl,
                    luma_ac_quant_scale: seg.qmul[0][1],
                    luma_dc_quant_scale: seg.qmul[0][0],
                    chroma_ac_quant_scale: seg.qmul[1][1],
                    chroma_dc_quant_scale: seg.qmul[1][0],
                    va_reserved: [0; 4],
                };
            }

            {
                let mut bufs = BufferListGuard::new(&shared.lib, shared.dpy);
                let pic_buf = bufs.create(
                    shared.context_id,
                    VA_PICTURE_PARAMETER_BUFFER_TYPE,
                    std::mem::size_of::<VaDecPictureParameterBufferVp9>(),
                    1,
                    (&pic_param as *const VaDecPictureParameterBufferVp9).cast::<c_void>(),
                )?;
                let slice_param_buf = bufs.create(
                    shared.context_id,
                    VA_SLICE_PARAMETER_BUFFER_TYPE,
                    std::mem::size_of::<VaSliceParameterBufferVp9>(),
                    1,
                    (&slice_param as *const VaSliceParameterBufferVp9).cast::<c_void>(),
                )?;
                let slice_data_buf = bufs.create(
                    shared.context_id,
                    VA_SLICE_DATA_BUFFER_TYPE,
                    slice_data.len(),
                    1,
                    slice_data.as_ptr().cast::<c_void>(),
                )?;

                let st = unsafe {
                    (shared.lib.va_begin_picture)(shared.dpy, shared.context_id, target_surface)
                };
                if st != VA_STATUS_SUCCESS {
                    return Err(VaapiError::VaError("vaBeginPicture", st));
                }
                let mut render_bufs = [pic_buf, slice_param_buf, slice_data_buf];
                let st_render = unsafe {
                    (shared.lib.va_render_picture)(
                        shared.dpy,
                        shared.context_id,
                        render_bufs.as_mut_ptr(),
                        render_bufs.len() as c_int,
                    )
                };
                let st_end =
                    unsafe { (shared.lib.va_end_picture)(shared.dpy, shared.context_id) };
                if st_render != VA_STATUS_SUCCESS {
                    return Err(VaapiError::VaError("vaRenderPicture", st_render));
                }
                if st_end != VA_STATUS_SUCCESS {
                    return Err(VaapiError::VaError("vaEndPicture", st_end));
                }
            }

            let (cp, tc, mc) = map_vp9_colorspace(header.color_space);
            let entry = Vp9DpbEntry {
                lease: Arc::clone(&lease),
                surface_id: target_surface,
                width: header.width,
                height: header.height,
                bit_depth: header.bit_depth,
                color_primaries: cp,
                transfer_characteristics: tc,
                matrix_coefficients: mc,
                full_range: header.color_range_full,
            };
            for i in 0..NUM_REF_FRAMES {
                if (header.refreshrefmask & (1 << i)) != 0 {
                    self.vp9_dpb[i] = Some(entry.clone());
                }
            }

            if header.invisible {
                return Ok(None);
            }

            let desc = self.export_surface(&shared, target_surface)?;
            Ok(Some(VaapiFrameOutput {
                lease,
                shared,
                slot_index,
                timestamp_us,
                duration_us,
                width: header.width,
                height: header.height,
                display_width: header.width,
                display_height: header.height,
                bit_depth: header.bit_depth,
                color_primaries: cp,
                transfer_characteristics: tc,
                matrix_coefficients: mc,
                full_range: header.color_range_full,
                dmabuf: Some(desc),
            }))
        }

        fn decode_av1_packet(
            &mut self,
            data: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Vec<VaapiFrameOutput>, VaapiError> {
            let actions = self.av1_parser.parse_packet(data)?;
            let mut outputs = Vec::new();
            for action in actions {
                match action {
                    Av1FrameAction::ShowExisting {
                        ref_slot,
                        refresh_frame_flags,
                        ..
                    } => {
                        let entry = self.av1_dpb[ref_slot as usize]
                            .clone()
                            .ok_or(VaapiError::Bitstream(BitstreamError::MissingReference(
                                ref_slot,
                            )))?;
                        if refresh_frame_flags != 0 {
                            for i in 0..NUM_REF_FRAMES {
                                if (refresh_frame_flags & (1 << i)) != 0 {
                                    self.av1_dpb[i] = Some(entry.clone());
                                }
                            }
                        }
                        let shared = self.shared.as_ref().ok_or(VaapiError::PoolTimeout)?.clone();
                        let desc = self.export_surface(&shared, entry.display_surface_id)?;
                        let slot_index = entry.display_lease.slot_index();
                        outputs.push(VaapiFrameOutput {
                            lease: entry.display_lease,
                            shared,
                            slot_index,
                            timestamp_us,
                            duration_us,
                            width: entry.width,
                            height: entry.height,
                            display_width: entry.display_width,
                            display_height: entry.display_height,
                            bit_depth: entry.bit_depth,
                            color_primaries: entry.color_primaries,
                            transfer_characteristics: entry.transfer_characteristics,
                            matrix_coefficients: entry.matrix_coefficients,
                            full_range: entry.full_range,
                            dmabuf: Some(desc),
                        });
                    }
                    Av1FrameAction::DecodeFrame {
                        seq,
                        header,
                        tiles,
                        bitstream,
                    } => {
                        let max_w = (seq.max_frame_width_minus_1 as u32 + 1).max(header.frame_width);
                        let max_h =
                            (seq.max_frame_height_minus_1 as u32 + 1).max(header.frame_height);
                        if header.frame_width > self.coded_width
                            || header.frame_height > self.coded_height
                            || max_w != self.coded_width
                            || max_h != self.coded_height
                            || seq.bit_depth != self.bit_depth
                            || seq.seq_profile != self.profile_num
                        {
                            self.allocate_pipeline(
                                max_w,
                                max_h,
                                seq.bit_depth,
                                seq.seq_profile,
                            )?;
                        }
                        if let Some(out) = self.submit_av1_frame(
                            &seq,
                            &header,
                            &tiles,
                            &bitstream,
                            timestamp_us,
                            duration_us,
                        )? {
                            outputs.push(out);
                        }
                    }
                }
            }
            Ok(outputs)
        }

        fn submit_av1_frame(
            &mut self,
            seq: &Av1SequenceHeader,
            header: &Av1FrameHeader,
            tiles: &[Av1TileEntry],
            bitstream: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Option<VaapiFrameOutput>, VaapiError> {
            let pool = self.pool.as_ref().ok_or(VaapiError::PoolTimeout)?;
            let apply_grain = seq.film_grain_params_present && header.film_grain.apply_grain;

            let disp_lease = Arc::new(
                pool.acquire(ACQUIRE_TIMEOUT)
                    .ok_or(VaapiError::PoolTimeout)?,
            );
            let ref_lease = if apply_grain {
                Arc::new(
                    pool.acquire(ACQUIRE_TIMEOUT)
                        .ok_or(VaapiError::PoolTimeout)?,
                )
            } else {
                Arc::clone(&disp_lease)
            };

            let shared = self.shared.as_ref().ok_or(VaapiError::PoolTimeout)?.clone();
            let disp_slot_index = disp_lease.slot_index();
            let disp_surface = shared.surfaces[disp_slot_index];
            let ref_surface = shared.surfaces[ref_lease.slot_index()];

            let bit_depth_idx = match seq.bit_depth {
                8 => 0u8,
                10 => 1u8,
                12 => 2u8,
                _ => return Err(VaapiError::UnsupportedProfile),
            };

            let seq_info_fields: u32 = (u32::from(seq.still_picture) & 1)
                | ((u32::from(seq.use_128x128_superblock) & 1) << 1)
                | ((u32::from(seq.enable_filter_intra) & 1) << 2)
                | ((u32::from(seq.enable_intra_edge_filter) & 1) << 3)
                | ((u32::from(seq.enable_interintra_compound) & 1) << 4)
                | ((u32::from(seq.enable_masked_compound) & 1) << 5)
                | ((u32::from(seq.enable_dual_filter) & 1) << 6)
                | ((u32::from(seq.enable_order_hint) & 1) << 7)
                | ((u32::from(seq.enable_jnt_comp) & 1) << 8)
                | ((u32::from(seq.enable_cdef) & 1) << 9)
                | ((u32::from(seq.color_config.mono_chrome) & 1) << 10)
                | ((u32::from(seq.color_config.color_range) & 1) << 11)
                | (((seq.color_config.subsampling_x as u32) & 1) << 12)
                | (((seq.color_config.subsampling_y as u32) & 1) << 13)
                | (((seq.color_config.chroma_sample_position as u32) & 1) << 14)
                | ((u32::from(seq.film_grain_params_present) & 1) << 15);

            let pic_info_fields: u32 = ((header.frame_type as u32) & 0x3)
                | ((u32::from(header.show_frame) & 1) << 2)
                | ((u32::from(header.showable_frame) & 1) << 3)
                | ((u32::from(header.error_resilient_mode) & 1) << 4)
                | ((u32::from(header.disable_cdf_update) & 1) << 5)
                | (((header.allow_screen_content_tools as u32) & 1) << 6)
                | (((header.force_integer_mv as u32) & 1) << 7)
                | ((u32::from(header.allow_intrabc) & 1) << 8)
                | ((u32::from(header.use_superres) & 1) << 9)
                | ((u32::from(header.allow_high_precision_mv) & 1) << 10)
                | ((u32::from(header.is_motion_mode_switchable) & 1) << 11)
                | ((u32::from(header.use_ref_frame_mvs) & 1) << 12)
                | ((u32::from(header.disable_frame_end_update_cdf) & 1) << 13)
                | ((u32::from(header.uniform_tile_spacing_flag) & 1) << 14)
                | ((u32::from(header.allow_warped_motion) & 1) << 15);

            let loop_filter_info_fields: u8 = (header.loop_filter_sharpness & 0x7)
                | (u8::from(header.loop_filter_delta_enabled) << 3)
                | (u8::from(header.loop_filter_delta_update) << 4);

            let mode_control_fields: u32 = (u32::from(header.delta_q_present) & 1)
                | (((header.delta_q_res as u32) & 0x3) << 1)
                | ((u32::from(header.delta_lf_present) & 1) << 3)
                | (((header.delta_lf_res as u32) & 0x3) << 4)
                | ((u32::from(header.delta_lf_multi) & 1) << 6)
                | (((header.tx_mode as u32) & 0x3) << 7)
                | ((u32::from(header.reference_select) & 1) << 9)
                | ((u32::from(header.reduced_tx_set) & 1) << 10)
                | ((u32::from(header.skip_mode_present) & 1) << 11);

            let remap_lr = |v: u8| -> u16 {
                match v {
                    0 => 0,
                    1 => 3,
                    2 => 1,
                    3 => 2,
                    _ => 0,
                }
            };
            let loop_restoration_fields: u16 = (remap_lr(header.lr_type[0]) & 0x3)
                | ((remap_lr(header.lr_type[1]) & 0x3) << 2)
                | ((remap_lr(header.lr_type[2]) & 0x3) << 4)
                | (((header.lr_unit_shift as u16) & 0x3) << 6)
                | (((header.lr_uv_shift as u16) & 1) << 8);

            let qmatrix_fields: u16 = u16::from(header.using_qmatrix)
                | (((header.qm_y as u16) & 0xf) << 1)
                | (((header.qm_u as u16) & 0xf) << 5)
                | (((header.qm_v as u16) & 0xf) << 9);

            let mut ref_frame_map = [VA_INVALID_SURFACE; 8];
            if !(header.frame_type == AV1_FRAME_KEY && header.show_frame) {
                for i in 0..NUM_REF_FRAMES {
                    if let Some(ref entry) = self.av1_dpb[i] {
                        ref_frame_map[i] = entry.ref_surface_id;
                    }
                }
            }

            let mut seg_info = VaSegmentationStructAv1::default();
            seg_info.segment_info_fields = (u32::from(header.segmentation_enabled) & 1)
                | ((u32::from(header.segmentation_update_map) & 1) << 1)
                | ((u32::from(header.segmentation_temporal_update) & 1) << 2)
                | ((u32::from(header.segmentation_update_data) & 1) << 3);

            const SEG_SIGNED: [bool; 8] = [true, true, true, true, true, false, false, false];
            const SEG_MAX: [i16; 8] = [255, 63, 63, 63, 63, 7, 0, 0];
            for s in 0..8 {
                let mut mask = 0u8;
                for f in 0..8 {
                    if header.feature_enabled[s][f] {
                        mask |= 1u8 << f;
                    }
                    let val = header.feature_value[s][f];
                    seg_info.feature_data[s][f] = if SEG_SIGNED[f] {
                        val.clamp(-SEG_MAX[f], SEG_MAX[f])
                    } else {
                        val.clamp(0, SEG_MAX[f])
                    };
                }
                seg_info.feature_mask[s] = mask;
            }

            let mut fg_info = VaFilmGrainStructAv1::default();
            if apply_grain {
                let fg = &header.film_grain;
                fg_info.film_grain_info_fields = 1
                    | ((u32::from(fg.chroma_scaling_from_luma) & 1) << 1)
                    | (((fg.grain_scaling_minus_8 as u32) & 0x3) << 2)
                    | (((fg.ar_coeff_lag as u32) & 0x3) << 4)
                    | (((fg.ar_coeff_shift_minus_6 as u32) & 0x3) << 6)
                    | (((fg.grain_scale_shift as u32) & 0x3) << 8)
                    | ((u32::from(fg.overlap_flag) & 1) << 10)
                    | ((u32::from(fg.clip_to_restricted_range) & 1) << 11);
                fg_info.grain_seed = fg.grain_seed;
                fg_info.num_y_points = fg.num_y_points;
                fg_info.point_y_value = fg.point_y_value;
                fg_info.point_y_scaling = fg.point_y_scaling;
                fg_info.num_cb_points = fg.num_cb_points;
                fg_info.point_cb_value = fg.point_cb_value;
                fg_info.point_cb_scaling = fg.point_cb_scaling;
                fg_info.num_cr_points = fg.num_cr_points;
                fg_info.point_cr_value = fg.point_cr_value;
                fg_info.point_cr_scaling = fg.point_cr_scaling;
                for i in 0..24 {
                    fg_info.ar_coeffs_y[i] = (fg.ar_coeffs_y_plus_128[i] as i16 - 128) as i8;
                }
                for i in 0..25 {
                    fg_info.ar_coeffs_cb[i] = (fg.ar_coeffs_cb_plus_128[i] as i16 - 128) as i8;
                    fg_info.ar_coeffs_cr[i] = (fg.ar_coeffs_cr_plus_128[i] as i16 - 128) as i8;
                }
                fg_info.cb_mult = fg.cb_mult;
                fg_info.cb_luma_mult = fg.cb_luma_mult;
                fg_info.cb_offset = fg.cb_offset;
                fg_info.cr_mult = fg.cr_mult;
                fg_info.cr_luma_mult = fg.cr_luma_mult;
                fg_info.cr_offset = fg.cr_offset;
            }

            let mut width_in_sbs = [0u16; 63];
            let mut height_in_sbs = [0u16; 63];
            for i in 0..(header.tile_cols as usize).min(63) {
                width_in_sbs[i] = header.width_in_sbs_minus_1[i];
            }
            for i in 0..(header.tile_rows as usize).min(63) {
                height_in_sbs[i] = header.height_in_sbs_minus_1[i];
            }

            let mut cdef_y = [0u8; 8];
            let mut cdef_uv = [0u8; 8];
            for i in 0..(1usize << header.cdef_bits).min(8) {
                cdef_y[i] =
                    (header.cdef_y_pri_strength[i] << 2) | (header.cdef_y_sec_strength[i] & 0x03);
                cdef_uv[i] =
                    (header.cdef_uv_pri_strength[i] << 2) | (header.cdef_uv_sec_strength[i] & 0x03);
            }

            let mut wm = [VaWarpedMotionParamsAv1::default(); 7];
            for i in 0..7 {
                let ref_idx = i + 1;
                wm[i].wmtype = header.gm_type[ref_idx] as u32;
                wm[i].invalid = u8::from(header.gm_invalid[ref_idx]);
                for j in 0..6 {
                    wm[i].wmmat[j] = header.gm_params[ref_idx][j];
                }
            }

            let mut ref_deltas = [0i8; 8];
            ref_deltas.copy_from_slice(&header.loop_filter_ref_deltas[..AV1_TOTAL_REFS_PER_FRAME]);

            let mut ref_frame_idx = [0u8; 7];
            ref_frame_idx.copy_from_slice(&header.ref_frame_idx[..AV1_REFS_PER_FRAME]);

            let pic_param = VaDecPictureParameterBufferAv1 {
                profile: seq.seq_profile,
                order_hint_bits_minus_1: seq.order_hint_bits_minus_1,
                bit_depth_idx,
                matrix_coefficients: seq.color_config.matrix_coefficients,
                seq_info_fields,
                current_frame: ref_surface,
                current_display_picture: disp_surface,
                anchor_frames_num: 0,
                anchor_frames_list: ptr::null_mut(),
                frame_width_minus1: (header.frame_width - 1) as u16,
                frame_height_minus1: (header.frame_height - 1) as u16,
                output_frame_width_in_tiles_minus_1: 0,
                output_frame_height_in_tiles_minus_1: 0,
                ref_frame_map,
                ref_frame_idx,
                primary_ref_frame: header.primary_ref_frame,
                order_hint: header.order_hint as u8,
                seg_info,
                film_grain_info: fg_info,
                tile_cols: header.tile_cols as u8,
                tile_rows: header.tile_rows as u8,
                width_in_sbs_minus_1: width_in_sbs,
                height_in_sbs_minus_1: height_in_sbs,
                tile_count_minus_1: 0,
                context_update_tile_id: header.context_update_tile_id,
                pic_info_fields,
                superres_scale_denominator: if header.use_superres {
                    header.coded_denom + 9
                } else {
                    8
                },
                interp_filter: header.interpolation_filter,
                filter_level: [header.loop_filter_level[0], header.loop_filter_level[1]],
                filter_level_u: header.loop_filter_level[2],
                filter_level_v: header.loop_filter_level[3],
                loop_filter_info_fields,
                ref_deltas,
                mode_deltas: header.loop_filter_mode_deltas,
                base_qindex: header.base_q_idx,
                y_dc_delta_q: header.delta_q_y_dc,
                u_dc_delta_q: header.delta_q_u_dc,
                u_ac_delta_q: header.delta_q_u_ac,
                v_dc_delta_q: header.delta_q_v_dc,
                v_ac_delta_q: header.delta_q_v_ac,
                qmatrix_fields,
                mode_control_fields,
                cdef_damping_minus_3: header.cdef_damping_minus_3,
                cdef_bits: header.cdef_bits,
                cdef_y_strengths: cdef_y,
                cdef_uv_strengths: cdef_uv,
                loop_restoration_fields,
                wm,
                va_reserved: [0; 8],
            };

            let tg_end = tiles.len().saturating_sub(1) as u16;
            let slice_params: Vec<VaSliceParameterBufferAv1> = tiles
                .iter()
                .map(|t| VaSliceParameterBufferAv1 {
                    slice_data_size: t.size,
                    slice_data_offset: t.offset,
                    slice_data_flag: VA_SLICE_DATA_FLAG_ALL,
                    tile_row: t.row,
                    tile_column: t.column,
                    tg_start: 0,
                    tg_end,
                    anchor_frame_idx: 0,
                    tile_idx_in_tile_list: 0,
                    va_reserved: [0; 4],
                })
                .collect();

            {
                let mut bufs = BufferListGuard::new(&shared.lib, shared.dpy);
                let pic_buf = bufs.create(
                    shared.context_id,
                    VA_PICTURE_PARAMETER_BUFFER_TYPE,
                    std::mem::size_of::<VaDecPictureParameterBufferAv1>(),
                    1,
                    (&pic_param as *const VaDecPictureParameterBufferAv1).cast::<c_void>(),
                )?;
                let slice_param_buf = bufs.create(
                    shared.context_id,
                    VA_SLICE_PARAMETER_BUFFER_TYPE,
                    std::mem::size_of::<VaSliceParameterBufferAv1>(),
                    slice_params.len(),
                    slice_params.as_ptr().cast::<c_void>(),
                )?;
                let slice_data_buf = bufs.create(
                    shared.context_id,
                    VA_SLICE_DATA_BUFFER_TYPE,
                    bitstream.len(),
                    1,
                    bitstream.as_ptr().cast::<c_void>(),
                )?;

                let st = unsafe {
                    (shared.lib.va_begin_picture)(shared.dpy, shared.context_id, ref_surface)
                };
                if st != VA_STATUS_SUCCESS {
                    return Err(VaapiError::VaError("vaBeginPicture", st));
                }
                let mut render_bufs = [pic_buf, slice_param_buf, slice_data_buf];
                let st_render = unsafe {
                    (shared.lib.va_render_picture)(
                        shared.dpy,
                        shared.context_id,
                        render_bufs.as_mut_ptr(),
                        render_bufs.len() as c_int,
                    )
                };
                let st_end =
                    unsafe { (shared.lib.va_end_picture)(shared.dpy, shared.context_id) };
                if st_render != VA_STATUS_SUCCESS {
                    return Err(VaapiError::VaError("vaRenderPicture", st_render));
                }
                if st_end != VA_STATUS_SUCCESS {
                    return Err(VaapiError::VaError("vaEndPicture", st_end));
                }
            }

            if header.frame_type == AV1_FRAME_KEY && header.show_frame {
                self.av1_dpb = Default::default();
            }

            let entry = Av1DpbEntry {
                ref_lease,
                ref_surface_id: ref_surface,
                display_lease: Arc::clone(&disp_lease),
                display_surface_id: disp_surface,
                width: header.upscaled_width,
                height: header.frame_height,
                display_width: header.render_width,
                display_height: header.render_height,
                bit_depth: seq.bit_depth,
                color_primaries: seq.color_config.color_primaries,
                transfer_characteristics: seq.color_config.transfer_characteristics,
                matrix_coefficients: seq.color_config.matrix_coefficients,
                full_range: seq.color_config.color_range,
            };
            for i in 0..NUM_REF_FRAMES {
                if (header.refresh_frame_flags & (1 << i)) != 0 {
                    self.av1_dpb[i] = Some(entry.clone());
                }
            }

            if !header.show_frame {
                return Ok(None);
            }

            let desc = self.export_surface(&shared, disp_surface)?;
            Ok(Some(VaapiFrameOutput {
                lease: disp_lease,
                shared,
                slot_index: disp_slot_index,
                timestamp_us,
                duration_us,
                width: header.upscaled_width,
                height: header.frame_height,
                display_width: header.render_width,
                display_height: header.render_height,
                bit_depth: seq.bit_depth,
                color_primaries: seq.color_config.color_primaries,
                transfer_characteristics: seq.color_config.transfer_characteristics,
                matrix_coefficients: seq.color_config.matrix_coefficients,
                full_range: seq.color_config.color_range,
                dmabuf: Some(desc),
            }))
        }
    }
}

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
pub use imp::*;
