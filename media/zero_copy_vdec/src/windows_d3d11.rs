/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::Arc;
    use std::time::Duration;

    use windows::Win32::Foundation::{
        CloseHandle, DuplicateHandle, DUPLICATE_SAME_ACCESS, HANDLE, HMODULE,
    };
    use windows::Win32::Graphics::Direct3D::{
        D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
    };
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Asynchronous, ID3D11Device, ID3D11DeviceContext,
        ID3D11Multithread, ID3D11Query, ID3D11Resource, ID3D11Texture2D, ID3D11VideoContext,
        ID3D11VideoDecoder, ID3D11VideoDecoderOutputView, ID3D11VideoDevice, D3D11_BIND_DECODER,
        D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
        D3D11_DECODER_PROFILE_AV1_VLD_PROFILE0, D3D11_DECODER_PROFILE_AV1_VLD_PROFILE1,
        D3D11_DECODER_PROFILE_AV1_VLD_PROFILE2, D3D11_DECODER_PROFILE_VP9_VLD_10BIT_PROFILE2,
        D3D11_DECODER_PROFILE_VP9_VLD_PROFILE0, D3D11_QUERY_DESC, D3D11_QUERY_EVENT,
        D3D11_RESOURCE_MISC_SHARED, D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_SDK_VERSION,
        D3D11_TEX2D_VDOV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_VDOV_DIMENSION_TEXTURE2D,
        D3D11_VIDEO_DECODER_BUFFER_BITSTREAM, D3D11_VIDEO_DECODER_BUFFER_DESC,
        D3D11_VIDEO_DECODER_BUFFER_PICTURE_PARAMETERS, D3D11_VIDEO_DECODER_BUFFER_SLICE_CONTROL,
        D3D11_VIDEO_DECODER_CONFIG, D3D11_VIDEO_DECODER_DESC,
        D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC, D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC_0,
    };
    use windows::Win32::Graphics::Dxgi::{IDXGIAdapter, IDXGIResource1, DXGI_SHARED_RESOURCE_READ};
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT, DXGI_FORMAT_NV12, DXGI_FORMAT_P010, DXGI_SAMPLE_DESC,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, Sleep};
    use windows_core::{BOOL, GUID, HRESULT, Interface, PCWSTR};

    use crate::bitstream::{
        split_vp9_superframe, Av1FrameAction, Av1FrameHeader, Av1Parser, Av1SequenceHeader,
        Av1TileEntry, BitstreamError, Vp9FrameAction, Vp9FrameHeader, Vp9Parser,
        AV1_REFS_PER_FRAME, AV1_SEG_LVL_MAX, AV1_TOTAL_REFS_PER_FRAME, NUM_REF_FRAMES,
    };
    use crate::pool::{SlotBusyCheck, SlotLease, SurfacePool};

    const HRESULT_E_PENDING: HRESULT = HRESULT(0x8000_000Au32 as i32);
    const DXVA2_NO_ENCRYPT: GUID = GUID::from_u128(0x1b81_bed0_a0c7_11d3_b984_00c0_4f2e_73c5);
    const ACQUIRE_TIMEOUT: Duration = Duration::from_millis(2000);

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaPicEntryVpx {
        b_pic_entry: u8,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct DxvaSegmentationVp9 {
        segment_info_flags: u8,
        tree_probs: [u8; 7],
        pred_probs: [u8; 3],
        feature_data: [[i16; 4]; 8],
        feature_mask: [u8; 8],
    }

    impl Default for DxvaSegmentationVp9 {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct DxvaPicParamsVp9 {
        curr_pic: DxvaPicEntryVpx,
        profile: u8,
        format_and_picture_info_flags: u16,
        width: u32,
        height: u32,
        bit_depth_minus_8_luma: u8,
        bit_depth_minus_8_chroma: u8,
        interp_filter: u8,
        reserved_8_bits: u8,
        ref_frame_map: [DxvaPicEntryVpx; 8],
        ref_frame_coded_width: [u32; 8],
        ref_frame_coded_height: [u32; 8],
        frame_refs: [DxvaPicEntryVpx; 3],
        ref_frame_sign_bias: [i8; 4],
        filter_level: i8,
        sharpness_level: i8,
        control_info_flags: u8,
        ref_deltas: [i8; 4],
        mode_deltas: [i8; 2],
        base_qindex: i16,
        y_dc_delta_q: i8,
        uv_dc_delta_q: i8,
        uv_ac_delta_q: i8,
        st_vp9_segments: DxvaSegmentationVp9,
        log2_tile_cols: u8,
        log2_tile_rows: u8,
        uncompressed_header_size_byte_aligned: u16,
        first_partition_size: u16,
        reserved_16_bits: u16,
        reserved_32_bits: u32,
        status_report_feedback_number: u32,
    }

    impl Default for DxvaPicParamsVp9 {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaSliceVpxShort {
        bsnal_unit_data_location: u32,
        slice_bytes_in_buffer: u32,
        w_bad_slice_chopping: u16,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaPicEntryAv1 {
        width: u32,
        height: u32,
        wmmat: [i32; 6],
        global_motion_flags: u8,
        index: u8,
        reserved_16_bits: u16,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct DxvaAv1Tiles {
        cols: u8,
        rows: u8,
        context_update_id: u16,
        widths: [u16; 64],
        heights: [u16; 64],
    }

    impl Default for DxvaAv1Tiles {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaAv1LoopFilter {
        filter_level: [u8; 2],
        filter_level_u: u8,
        filter_level_v: u8,
        sharpness_level: u8,
        control_flags: u8,
        ref_deltas: [i8; 8],
        mode_deltas: [i8; 2],
        delta_lf_res: u8,
        frame_restoration_type: [u8; 3],
        log2_restoration_unit_size: [u16; 3],
        reserved_16_bits: u16,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaAv1Quantization {
        control_flags: u8,
        base_qindex: u8,
        y_dc_delta_q: i8,
        u_dc_delta_q: i8,
        v_dc_delta_q: i8,
        u_ac_delta_q: i8,
        v_ac_delta_q: i8,
        qm_y: u8,
        qm_u: u8,
        qm_v: u8,
        reserved_16_bits: u16,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaAv1Cdef {
        control_flags: u8,
        y_strengths: [u8; 8],
        uv_strengths: [u8; 8],
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct DxvaAv1Segmentation {
        control_flags: u8,
        reserved_24_bits: [u8; 3],
        feature_mask: [u8; 8],
        feature_data: [[i16; 8]; 8],
    }

    impl Default for DxvaAv1Segmentation {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct DxvaAv1FilmGrain {
        control_flags: u16,
        grain_seed: u16,
        scaling_points_y: [[u8; 2]; 14],
        num_y_points: u8,
        scaling_points_cb: [[u8; 2]; 10],
        num_cb_points: u8,
        scaling_points_cr: [[u8; 2]; 10],
        num_cr_points: u8,
        ar_coeffs_y: [u8; 24],
        ar_coeffs_cb: [u8; 25],
        ar_coeffs_cr: [u8; 25],
        cb_mult: u8,
        cb_luma_mult: u8,
        cr_mult: u8,
        cr_luma_mult: u8,
        reserved_8_bits: u8,
        cb_offset: i16,
        cr_offset: i16,
    }

    impl Default for DxvaAv1FilmGrain {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct DxvaPicParamsAv1 {
        width: u32,
        height: u32,
        max_width: u32,
        max_height: u32,
        curr_pic_texture_index: u8,
        superres_denom: u8,
        bitdepth: u8,
        seq_profile: u8,
        tiles: DxvaAv1Tiles,
        coding_param_tool_flags: u32,
        format_and_picture_info_flags: u8,
        primary_ref_frame: u8,
        order_hint: u8,
        order_hint_bits: u8,
        frame_refs: [DxvaPicEntryAv1; 7],
        ref_frame_map_texture_index: [u8; 8],
        loop_filter: DxvaAv1LoopFilter,
        quantization: DxvaAv1Quantization,
        cdef: DxvaAv1Cdef,
        interp_filter: u8,
        segmentation: DxvaAv1Segmentation,
        film_grain: DxvaAv1FilmGrain,
        reserved_32_bits: u32,
        status_report_feedback_number: u32,
    }

    impl Default for DxvaPicParamsAv1 {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy, Default)]
    struct DxvaTileAv1 {
        data_offset: u32,
        data_size: u32,
        row: u16,
        column: u16,
        reserved_16_bits: u16,
        anchor_frame: u8,
        reserved_8_bits: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Codec {
        Vp9,
        Av1,
    }

    #[derive(Debug)]
    pub enum D3d11Error {
        DeviceInitFailed(HRESULT),
        UnsupportedProfile,
        Bitstream(BitstreamError),
        PoolTimeout,
        InvalidDimensions,
        DecoderCallFailed(&'static str, HRESULT),
    }

    impl From<BitstreamError> for D3d11Error {
        fn from(err: BitstreamError) -> Self {
            Self::Bitstream(err)
        }
    }

    impl From<windows_core::Error> for D3d11Error {
        fn from(err: windows_core::Error) -> Self {
            Self::DecoderCallFailed("windows_core", err.code())
        }
    }

    struct NoopBusyCheck;
    impl SlotBusyCheck for NoopBusyCheck {
        fn is_busy(&self, _slot_index: usize) -> bool {
            false
        }
    }

    pub struct D3d11Shared {
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        video_device: ID3D11VideoDevice,
        video_context: ID3D11VideoContext,
        decoder: ID3D11VideoDecoder,
        array_texture: ID3D11Texture2D,
        views: Vec<ID3D11VideoDecoderOutputView>,
        export_textures: Vec<ID3D11Texture2D>,
        event_query: Option<ID3D11Query>,
        same_device: bool,
    }

    // SAFETY: D3D11 multithread protection is enabled on `device`; COM smart pointers
    // hold independent AddRef'd lifetimes and drop cleans up cleanly on any thread.
    unsafe impl Send for D3d11Shared {}
    // SAFETY: COM pointers are thread-safe under ID3D11Multithread protection.
    unsafe impl Sync for D3d11Shared {}

    pub struct D3d11FrameOutput {
        pub lease: Arc<SlotLease>,
        pub shared: Arc<D3d11Shared>,
        pub texture_raw: *mut c_void,
        pub array_index: u32,
        pub shared_handle: *mut c_void,
        pub same_device: bool,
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
    }

    impl D3d11FrameOutput {
        pub fn take_shared_handle(&mut self) -> *mut c_void {
            let h = self.shared_handle;
            self.shared_handle = ptr::null_mut();
            h
        }
    }

    impl Drop for D3d11FrameOutput {
        fn drop(&mut self) {
            if !self.shared_handle.is_null() {
                unsafe {
                    let _ = CloseHandle(HANDLE(self.shared_handle));
                }
                self.shared_handle = ptr::null_mut();
            }
        }
    }

    #[derive(Clone)]
    struct Vp9DpbEntry {
        lease: Arc<SlotLease>,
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
        lease: Arc<SlotLease>,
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

    fn align_up(v: u32, align: u32) -> u32 {
        (v + align - 1) & !(align - 1)
    }

    fn map_vp9_colorspace(cs: u8) -> (u8, u8, u8) {
        // Return TC_UNSPECIFIED (2) for BT.2020 so container HDR transfer (PQ/HLG) is preserved.
        match cs {
            1 | 3 => (6, 6, 6),
            2 => (1, 1, 1),
            4 => (7, 7, 7),
            5 => (9, 2, 9),
            _ => (2, 2, 2),
        }
    }

    fn obtain_device(
        provided_device: *mut c_void,
    ) -> Result<(ID3D11Device, ID3D11DeviceContext, bool), D3d11Error> {
        if !provided_device.is_null() {
            // SAFETY: caller guarantees `provided_device` is a valid non-null ID3D11Device*
            // alive for the duration of this call; `from_raw_borrowed` borrows without owning
            // and `.clone()` increments the COM refcount.
            let borrowed = unsafe { ID3D11Device::from_raw_borrowed(&provided_device) };
            if let Some(dev) = borrowed {
                let device = dev.clone();
                if let Ok(mt) = device.cast::<ID3D11Multithread>() {
                    unsafe {
                        let _ = mt.SetMultithreadProtected(true);
                    }
                }
                let context = unsafe {
                    device
                        .GetImmediateContext()
                        .map_err(|e| D3d11Error::DeviceInitFailed(e.code()))?
                };
                return Ok((device, context, true));
            }
        }

        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut device_opt = None;
        let mut ctx_opt = None;
        unsafe {
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE(ptr::null_mut()),
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device_opt),
                None,
                Some(&mut ctx_opt),
            )
            .map_err(|e| D3d11Error::DeviceInitFailed(e.code()))?;
        }
        let device = device_opt.ok_or(D3d11Error::DeviceInitFailed(HRESULT(-1)))?;
        let context = ctx_opt.ok_or(D3d11Error::DeviceInitFailed(HRESULT(-1)))?;
        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            unsafe {
                let _ = mt.SetMultithreadProtected(true);
            }
        }
        Ok((device, context, false))
    }

    fn select_profile_and_format(
        video_device: &ID3D11VideoDevice,
        codec: Codec,
        profile_num: u8,
        bit_depth: u8,
    ) -> Result<(GUID, DXGI_FORMAT), D3d11Error> {
        let (guid, format) = match codec {
            Codec::Vp9 => {
                if bit_depth == 10 || profile_num == 2 {
                    (
                        D3D11_DECODER_PROFILE_VP9_VLD_10BIT_PROFILE2,
                        DXGI_FORMAT_P010,
                    )
                } else if profile_num == 0 && bit_depth == 8 {
                    (D3D11_DECODER_PROFILE_VP9_VLD_PROFILE0, DXGI_FORMAT_NV12)
                } else {
                    return Err(D3d11Error::UnsupportedProfile);
                }
            }
            Codec::Av1 => {
                let fmt = if bit_depth == 10 {
                    DXGI_FORMAT_P010
                } else {
                    DXGI_FORMAT_NV12
                };
                let guid = match profile_num {
                    0 => D3D11_DECODER_PROFILE_AV1_VLD_PROFILE0,
                    1 => D3D11_DECODER_PROFILE_AV1_VLD_PROFILE1,
                    2 => D3D11_DECODER_PROFILE_AV1_VLD_PROFILE2,
                    _ => return Err(D3d11Error::UnsupportedProfile),
                };
                (guid, fmt)
            }
        };

        let profile_count = unsafe { video_device.GetVideoDecoderProfileCount() };
        let mut found = false;
        for idx in 0..profile_count {
            if let Ok(p) = unsafe { video_device.GetVideoDecoderProfile(idx) } {
                if p == guid {
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return Err(D3d11Error::UnsupportedProfile);
        }

        let supported: BOOL = unsafe {
            video_device
                .CheckVideoDecoderFormat(&guid, format)
                .map_err(|_| D3d11Error::UnsupportedProfile)?
        };
        if !supported.as_bool() {
            return Err(D3d11Error::UnsupportedProfile);
        }
        Ok((guid, format))
    }

    fn select_decoder_config(
        video_device: &ID3D11VideoDevice,
        desc: &D3D11_VIDEO_DECODER_DESC,
    ) -> Result<D3D11_VIDEO_DECODER_CONFIG, D3d11Error> {
        let count = unsafe { video_device.GetVideoDecoderConfigCount(desc)? };
        let mut best_cfg: Option<D3D11_VIDEO_DECODER_CONFIG> = None;
        let mut best_score = 0u32;

        for idx in 0..count {
            let mut cfg = D3D11_VIDEO_DECODER_CONFIG::default();
            if unsafe { video_device.GetVideoDecoderConfig(desc, idx, &mut cfg) }.is_err() {
                continue;
            }
            let base = if cfg.ConfigBitstreamRaw == 1 {
                2
            } else if cfg.ConfigBitstreamRaw == 2 {
                1
            } else {
                continue;
            };
            let no_enc = if cfg.guidConfigBitstreamEncryption == DXVA2_NO_ENCRYPT
                || cfg.guidConfigBitstreamEncryption == GUID::zeroed()
            {
                16
            } else {
                0
            };
            let score = base + no_enc;
            if score > best_score {
                best_score = score;
                best_cfg = Some(cfg);
            }
        }

        best_cfg.ok_or(D3d11Error::UnsupportedProfile)
    }

    pub fn probe_support_for_size(
        codec: Codec,
        bit_depth: u8,
        width: u32,
        height: u32,
        provided_device: *mut c_void,
    ) -> bool {
        let Ok((device, _ctx, _same)) = obtain_device(provided_device) else {
            return false;
        };
        let Ok(video_device) = device.cast::<ID3D11VideoDevice>() else {
            return false;
        };
        let profile_num = if codec == Codec::Vp9 && bit_depth == 10 {
            2
        } else {
            0
        };
        let Ok((guid, format)) =
            select_profile_and_format(&video_device, codec, profile_num, bit_depth)
        else {
            return false;
        };
        if width > 0 && height > 0 {
            let align = match codec {
                Codec::Av1 => 128,
                Codec::Vp9 => 16,
            };
            let desc = D3D11_VIDEO_DECODER_DESC {
                Guid: guid,
                SampleWidth: align_up(width, align),
                SampleHeight: align_up(height, align),
                OutputFormat: format,
            };
            return select_decoder_config(&video_device, &desc).is_ok();
        }
        true
    }

    pub fn probe_support(codec: Codec, bit_depth: u8, provided_device: *mut c_void) -> bool {
        probe_support_for_size(codec, bit_depth, 0, 0, provided_device)
    }

    pub struct D3d11Decoder {
        codec: Codec,
        device: ID3D11Device,
        same_device: bool,
        requested_pool_size: usize,
        coded_width: u32,
        coded_height: u32,
        bit_depth: u8,
        profile_num: u8,
        shared: Option<Arc<D3d11Shared>>,
        pool: Option<SurfacePool>,
        vp9_parser: Vp9Parser,
        av1_parser: Av1Parser,
        vp9_dpb: [Option<Vp9DpbEntry>; NUM_REF_FRAMES],
        av1_dpb: [Option<Av1DpbEntry>; NUM_REF_FRAMES],
        vp9_report_id: u32,
    }

    // SAFETY: D3D11Decoder is used under external sequential access (`decode_packet`/`reset`);
    // all COM resources are refcounted and MT-protected.
    unsafe impl Send for D3d11Decoder {}

    impl D3d11Decoder {
        pub fn new(
            codec: Codec,
            width: u32,
            height: u32,
            bit_depth: u8,
            pool_size: usize,
            provided_device: *mut c_void,
            extradata: &[u8],
        ) -> Result<Self, D3d11Error> {
            if width == 0 || height == 0 || width > 16384 || height > 16384 {
                return Err(D3d11Error::InvalidDimensions);
            }
            let (device, _ctx, same_device) = obtain_device(provided_device)?;
            let mut av1_parser = Av1Parser::new();
            if codec == Codec::Av1 && !extradata.is_empty() {
                let _ = av1_parser.parse_extradata(extradata);
            }
            let effective_pool = pool_size.clamp(12, 32);
            let mut dec = Self {
                codec,
                device,
                same_device,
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
                vp9_report_id: 0,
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
        ) -> Result<(), D3d11Error> {
            if width == 0 || height == 0 || width > 16384 || height > 16384 {
                return Err(D3d11Error::InvalidDimensions);
            }

            self.vp9_dpb = Default::default();
            self.av1_dpb = Default::default();
            self.pool = None;
            self.shared = None;

            let device = self.device.clone();
            let same_device = self.same_device;
            let context = unsafe {
                device
                    .GetImmediateContext()
                    .map_err(|e| D3d11Error::DeviceInitFailed(e.code()))?
            };
            let video_device: ID3D11VideoDevice = device
                .cast()
                .map_err(|e| D3d11Error::DeviceInitFailed(e.code()))?;
            let video_context: ID3D11VideoContext = context
                .cast()
                .map_err(|e| D3d11Error::DeviceInitFailed(e.code()))?;

            let (guid, format) =
                select_profile_and_format(&video_device, self.codec, profile_num, bit_depth)?;

            let align = match self.codec {
                Codec::Av1 => 128,
                Codec::Vp9 => 16,
            };
            let surf_w = align_up(width, align);
            let surf_h = align_up(height, align);

            let mut tex_desc = D3D11_TEXTURE2D_DESC {
                Width: surf_w,
                Height: surf_h,
                MipLevels: 1,
                ArraySize: self.requested_pool_size as u32,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_DECODER.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut array_tex_opt = None;
            if unsafe { device.CreateTexture2D(&tex_desc, None, Some(&mut array_tex_opt)) }.is_err()
            {
                tex_desc.BindFlags = D3D11_BIND_DECODER.0 as u32;
                unsafe {
                    device
                        .CreateTexture2D(&tex_desc, None, Some(&mut array_tex_opt))
                        .map_err(|e| D3d11Error::DecoderCallFailed("CreateTexture2D(array)", e.code()))?;
                }
            }
            let array_texture = array_tex_opt
                .ok_or(D3d11Error::DecoderCallFailed("CreateTexture2D(null)", HRESULT(-1)))?;
            let array_resource: ID3D11Resource = array_texture.cast()?;

            let dec_desc = D3D11_VIDEO_DECODER_DESC {
                Guid: guid,
                SampleWidth: width,
                SampleHeight: height,
                OutputFormat: format,
            };
            let cfg = select_decoder_config(&video_device, &dec_desc)?;
            let decoder = unsafe {
                video_device
                    .CreateVideoDecoder(&dec_desc, &cfg)
                    .map_err(|e| D3d11Error::DecoderCallFailed("CreateVideoDecoder", e.code()))?
            };

            let mut views = Vec::with_capacity(self.requested_pool_size);
            for i in 0..self.requested_pool_size {
                let view_desc = D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC {
                    DecodeProfile: guid,
                    ViewDimension: D3D11_VDOV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_VDOV {
                            ArraySlice: i as u32,
                        },
                    },
                };
                let mut view_opt = None;
                unsafe {
                    video_device
                        .CreateVideoDecoderOutputView(
                            &array_resource,
                            &view_desc,
                            Some(&mut view_opt),
                        )
                        .map_err(|e| {
                            D3d11Error::DecoderCallFailed("CreateVideoDecoderOutputView", e.code())
                        })?;
                }
                let view = view_opt.ok_or(D3d11Error::DecoderCallFailed(
                    "CreateVideoDecoderOutputView(null)",
                    HRESULT(-1),
                ))?;
                views.push(view);
            }

            let mut export_textures = Vec::new();
            let mut event_query = None;
            if !same_device {
                export_textures.reserve(self.requested_pool_size);
                for _ in 0..self.requested_pool_size {
                    let exp_desc = D3D11_TEXTURE2D_DESC {
                        Width: surf_w,
                        Height: surf_h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: format,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        CPUAccessFlags: 0,
                        MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0
                            | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0)
                            as u32,
                    };
                    let mut exp_opt = None;
                    unsafe {
                        device
                            .CreateTexture2D(&exp_desc, None, Some(&mut exp_opt))
                            .map_err(|e| {
                                D3d11Error::DecoderCallFailed("CreateTexture2D(export)", e.code())
                            })?;
                    }
                    export_textures.push(exp_opt.ok_or(D3d11Error::DecoderCallFailed(
                        "CreateTexture2D(export null)",
                        HRESULT(-1),
                    ))?);
                }

                let q_desc = D3D11_QUERY_DESC {
                    Query: D3D11_QUERY_EVENT,
                    MiscFlags: 0,
                };
                let mut q_opt = None;
                unsafe {
                    device
                        .CreateQuery(&q_desc, Some(&mut q_opt))
                        .map_err(|e| D3d11Error::DecoderCallFailed("CreateQuery", e.code()))?;
                }
                event_query = q_opt;
            }

            let pool = SurfacePool::new(self.requested_pool_size, Arc::new(NoopBusyCheck));
            let shared = Arc::new(D3d11Shared {
                device,
                context,
                video_device,
                video_context,
                decoder,
                array_texture,
                views,
                export_textures,
                event_query,
                same_device,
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
        ) -> Result<Vec<D3d11FrameOutput>, D3d11Error> {
            match self.codec {
                Codec::Vp9 => self.decode_vp9_packet(data, timestamp_us, duration_us),
                Codec::Av1 => self.decode_av1_packet(data, timestamp_us, duration_us),
            }
        }

        fn build_output(
            &self,
            shared: Arc<D3d11Shared>,
            lease: Arc<SlotLease>,
            timestamp_us: i64,
            duration_us: i64,
            width: u32,
            height: u32,
            display_width: u32,
            display_height: u32,
            bit_depth: u8,
            color_primaries: u8,
            transfer_characteristics: u8,
            matrix_coefficients: u8,
            full_range: bool,
        ) -> Result<D3d11FrameOutput, D3d11Error> {
            let slot = lease.slot_index();
            if shared.same_device {
                unsafe {
                    shared.context.Flush();
                }
                return Ok(D3d11FrameOutput {
                    lease,
                    texture_raw: shared.array_texture.as_raw(),
                    array_index: slot as u32,
                    shared_handle: ptr::null_mut(),
                    same_device: true,
                    shared,
                    timestamp_us,
                    duration_us,
                    width,
                    height,
                    display_width,
                    display_height,
                    bit_depth,
                    color_primaries,
                    transfer_characteristics,
                    matrix_coefficients,
                    full_range,
                });
            }

            let src_res: ID3D11Resource = shared.array_texture.cast()?;
            let dst_tex = &shared.export_textures[slot];
            let dst_res: ID3D11Resource = dst_tex.cast()?;
            unsafe {
                shared
                    .context
                    .CopySubresourceRegion(&dst_res, 0, 0, 0, 0, &src_res, slot as u32, None);
                if let Some(ref q) = shared.event_query {
                    let async_q: ID3D11Asynchronous = q.cast()?;
                    shared.context.End(&async_q);
                    shared.context.Flush();
                    let mut done: u32 = 0;
                    for attempt in 0..1000u32 {
                        if shared
                            .context
                            .GetData(&async_q, Some((&mut done as *mut u32).cast()), 4, 0)
                            .is_ok()
                            && done != 0
                        {
                            break;
                        }
                        if attempt < 16 {
                            for _ in 0..16 {
                                std::hint::spin_loop();
                            }
                            std::thread::yield_now();
                        } else {
                            Sleep(1);
                        }
                    }
                } else {
                    shared.context.Flush();
                }
            }

            let dxgi_res: IDXGIResource1 = dst_tex.cast()?;
            let raw_handle = unsafe {
                dxgi_res
                    .CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0, PCWSTR::null())
                    .map_err(|e| D3d11Error::DecoderCallFailed("CreateSharedHandle", e.code()))?
            };
            let mut dup_handle = HANDLE::default();
            let dup_res = unsafe {
                let proc = GetCurrentProcess();
                DuplicateHandle(
                    proc,
                    raw_handle,
                    proc,
                    &mut dup_handle,
                    0,
                    false,
                    DUPLICATE_SAME_ACCESS,
                )
            };
            unsafe {
                let _ = CloseHandle(raw_handle);
            }
            dup_res.map_err(|e| D3d11Error::DecoderCallFailed("DuplicateHandle", e.code()))?;

            Ok(D3d11FrameOutput {
                lease,
                texture_raw: dst_tex.as_raw(),
                array_index: 0,
                shared_handle: dup_handle.0,
                same_device: false,
                shared,
                timestamp_us,
                duration_us,
                width,
                height,
                display_width,
                display_height,
                bit_depth,
                color_primaries,
                transfer_characteristics,
                matrix_coefficients,
                full_range,
            })
        }

        fn submit_buffers<P, S>(
            shared: &D3d11Shared,
            slot: usize,
            pic_params: &P,
            slice_params: &[S],
            bitstream: &[u8],
        ) -> Result<(), D3d11Error> {
            let view = &shared.views[slot];
            let mut begin_ok = false;
            for attempt in 0..80u32 {
                match unsafe {
                    shared
                        .video_context
                        .DecoderBeginFrame(&shared.decoder, view, 0, None)
                } {
                    Ok(()) => {
                        begin_ok = true;
                        break;
                    }
                    Err(e) if e.code() == HRESULT_E_PENDING => {
                        if attempt < 16 {
                            for _ in 0..16 {
                                std::hint::spin_loop();
                            }
                            std::thread::yield_now();
                        } else {
                            unsafe { Sleep(1) };
                        }
                    }
                    Err(e) => return Err(D3d11Error::DecoderCallFailed("DecoderBeginFrame", e.code())),
                }
            }
            if !begin_ok {
                return Err(D3d11Error::DecoderCallFailed(
                    "DecoderBeginFrame(E_PENDING)",
                    HRESULT_E_PENDING,
                ));
            }

            let submit_res = (|| -> Result<(), D3d11Error> {
                // 1. Picture parameters
                let mut pp_size = 0u32;
                let mut pp_ptr = ptr::null_mut();
                unsafe {
                    shared.video_context.GetDecoderBuffer(
                        &shared.decoder,
                        D3D11_VIDEO_DECODER_BUFFER_PICTURE_PARAMETERS,
                        &mut pp_size,
                        &mut pp_ptr,
                    )?;
                }
                let pp_bytes = std::mem::size_of::<P>();
                if pp_ptr.is_null() || (pp_size as usize) < pp_bytes {
                    unsafe {
                        let _ = shared.video_context.ReleaseDecoderBuffer(
                            &shared.decoder,
                            D3D11_VIDEO_DECODER_BUFFER_PICTURE_PARAMETERS,
                        );
                    }
                    return Err(D3d11Error::DecoderCallFailed(
                        "GetDecoderBuffer(PP too small)",
                        HRESULT(-1),
                    ));
                }
                unsafe {
                    ptr::copy_nonoverlapping((pic_params as *const P).cast::<u8>(), pp_ptr.cast(), pp_bytes);
                    shared.video_context.ReleaseDecoderBuffer(
                        &shared.decoder,
                        D3D11_VIDEO_DECODER_BUFFER_PICTURE_PARAMETERS,
                    )?;
                }

                // 2. Bitstream (padded up to 128-byte alignment per DXVA spec)
                let mut bs_size = 0u32;
                let mut bs_ptr = ptr::null_mut();
                unsafe {
                    shared.video_context.GetDecoderBuffer(
                        &shared.decoder,
                        D3D11_VIDEO_DECODER_BUFFER_BITSTREAM,
                        &mut bs_size,
                        &mut bs_ptr,
                    )?;
                }
                if bs_ptr.is_null() || (bs_size as usize) < bitstream.len() {
                    unsafe {
                        let _ = shared.video_context.ReleaseDecoderBuffer(
                            &shared.decoder,
                            D3D11_VIDEO_DECODER_BUFFER_BITSTREAM,
                        );
                    }
                    return Err(D3d11Error::DecoderCallFailed(
                        "GetDecoderBuffer(BS too small)",
                        HRESULT(-1),
                    ));
                }
                let rem = bitstream.len() & 127;
                let pad = if rem == 0 {
                    0
                } else {
                    (128 - rem).min((bs_size as usize) - bitstream.len())
                };
                let padded_bs_len = bitstream.len() + pad;
                unsafe {
                    ptr::copy_nonoverlapping(bitstream.as_ptr(), bs_ptr.cast::<u8>(), bitstream.len());
                    if pad > 0 {
                        ptr::write_bytes(bs_ptr.cast::<u8>().add(bitstream.len()), 0, pad);
                    }
                    shared.video_context.ReleaseDecoderBuffer(
                        &shared.decoder,
                        D3D11_VIDEO_DECODER_BUFFER_BITSTREAM,
                    )?;
                }

                // 3. Slice control
                let mut sc_size = 0u32;
                let mut sc_ptr = ptr::null_mut();
                unsafe {
                    shared.video_context.GetDecoderBuffer(
                        &shared.decoder,
                        D3D11_VIDEO_DECODER_BUFFER_SLICE_CONTROL,
                        &mut sc_size,
                        &mut sc_ptr,
                    )?;
                }
                let sc_bytes = std::mem::size_of_val(slice_params);
                if sc_ptr.is_null() || (sc_size as usize) < sc_bytes {
                    unsafe {
                        let _ = shared.video_context.ReleaseDecoderBuffer(
                            &shared.decoder,
                            D3D11_VIDEO_DECODER_BUFFER_SLICE_CONTROL,
                        );
                    }
                    return Err(D3d11Error::DecoderCallFailed(
                        "GetDecoderBuffer(SC too small)",
                        HRESULT(-1),
                    ));
                }
                unsafe {
                    ptr::copy_nonoverlapping(
                        slice_params.as_ptr().cast::<u8>(),
                        sc_ptr.cast(),
                        sc_bytes,
                    );
                    shared.video_context.ReleaseDecoderBuffer(
                        &shared.decoder,
                        D3D11_VIDEO_DECODER_BUFFER_SLICE_CONTROL,
                    )?;
                }

                let descs = [
                    D3D11_VIDEO_DECODER_BUFFER_DESC {
                        BufferType: D3D11_VIDEO_DECODER_BUFFER_PICTURE_PARAMETERS,
                        DataSize: pp_bytes as u32,
                        ..Default::default()
                    },
                    D3D11_VIDEO_DECODER_BUFFER_DESC {
                        BufferType: D3D11_VIDEO_DECODER_BUFFER_BITSTREAM,
                        DataSize: padded_bs_len as u32,
                        ..Default::default()
                    },
                    D3D11_VIDEO_DECODER_BUFFER_DESC {
                        BufferType: D3D11_VIDEO_DECODER_BUFFER_SLICE_CONTROL,
                        DataSize: sc_bytes as u32,
                        ..Default::default()
                    },
                ];
                unsafe {
                    shared
                        .video_context
                        .SubmitDecoderBuffers(&shared.decoder, &descs)
                        .map_err(|e| {
                            D3d11Error::DecoderCallFailed("SubmitDecoderBuffers", e.code())
                        })?;
                }
                Ok(())
            })();

            let end_res = unsafe { shared.video_context.DecoderEndFrame(&shared.decoder) };
            submit_res?;
            end_res.map_err(|e| D3d11Error::DecoderCallFailed("DecoderEndFrame", e.code()))?;
            Ok(())
        }

        fn decode_vp9_packet(
            &mut self,
            data: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Vec<D3d11FrameOutput>, D3d11Error> {
            let subframes = split_vp9_superframe(data)?;
            let mut outputs = Vec::new();
            for subframe in subframes {
                match self.vp9_parser.parse_subframe(subframe)? {
                    Vp9FrameAction::ShowExisting { ref_slot } => {
                        let entry = self.vp9_dpb[ref_slot as usize]
                            .clone()
                            .ok_or(D3d11Error::Bitstream(BitstreamError::MissingReference(
                                ref_slot,
                            )))?;
                        let shared = self.shared.as_ref().ok_or(D3d11Error::PoolTimeout)?.clone();
                        outputs.push(self.build_output(
                            shared,
                            entry.lease,
                            timestamp_us,
                            duration_us,
                            entry.width,
                            entry.height,
                            entry.width,
                            entry.height,
                            entry.bit_depth,
                            entry.color_primaries,
                            entry.transfer_characteristics,
                            entry.matrix_coefficients,
                            entry.full_range,
                        )?);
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
        ) -> Result<Option<D3d11FrameOutput>, D3d11Error> {
            let pool = self.pool.as_ref().ok_or(D3d11Error::PoolTimeout)?;
            let lease = Arc::new(
                pool.acquire(ACQUIRE_TIMEOUT)
                    .ok_or(D3d11Error::PoolTimeout)?,
            );
            let shared = self.shared.as_ref().ok_or(D3d11Error::PoolTimeout)?.clone();
            let slot = lease.slot_index();

            let mut pp = DxvaPicParamsVp9::default();
            pp.curr_pic = DxvaPicEntryVpx {
                b_pic_entry: slot as u8,
            };
            pp.profile = header.profile;
            let allow_hp = if header.keyframe {
                0
            } else {
                u16::from(header.highprecisionmvs)
            };
            pp.format_and_picture_info_flags = (u16::from(!header.keyframe) << 0)
                | (u16::from(!header.invisible) << 1)
                | (u16::from(header.errorres) << 2)
                | ((u16::from(header.subsampling_x) & 1) << 3)
                | ((u16::from(header.subsampling_y) & 1) << 4)
                | (u16::from(header.refreshctx) << 6)
                | (u16::from(header.parallelmode) << 7)
                | (u16::from(header.intraonly) << 8)
                | ((u16::from(header.framectxid) & 3) << 9)
                | ((u16::from(header.resetctx) & 3) << 11)
                | (allow_hp << 13);

            pp.width = header.width;
            pp.height = header.height;
            pp.bit_depth_minus_8_luma = header.bit_depth.saturating_sub(8);
            pp.bit_depth_minus_8_chroma = header.bit_depth.saturating_sub(8);
            pp.interp_filter = header.filtermode ^ u8::from(header.filtermode <= 1);

            for i in 0..NUM_REF_FRAMES {
                if let Some(ref entry) = self.vp9_dpb[i] {
                    pp.ref_frame_map[i] = DxvaPicEntryVpx {
                        b_pic_entry: entry.lease.slot_index() as u8,
                    };
                    pp.ref_frame_coded_width[i] = entry.width;
                    pp.ref_frame_coded_height[i] = entry.height;
                } else {
                    pp.ref_frame_map[i] = DxvaPicEntryVpx { b_pic_entry: 0xff };
                }
            }
            for i in 0..3 {
                let ref_idx = header.refidx[i] as usize;
                pp.frame_refs[i] = if let Some(ref entry) = self.vp9_dpb[ref_idx] {
                    DxvaPicEntryVpx {
                        b_pic_entry: entry.lease.slot_index() as u8,
                    }
                } else {
                    DxvaPicEntryVpx { b_pic_entry: 0xff }
                };
                pp.ref_frame_sign_bias[i + 1] = header.signbias[i] as i8;
            }

            pp.filter_level = header.lf_level as i8;
            pp.sharpness_level = header.lf_sharpness as i8;
            pp.control_info_flags = u8::from(header.lf_delta_enabled)
                | (u8::from(header.lf_delta_updated) << 1)
                | (u8::from(header.use_last_frame_mvs) << 2);
            pp.ref_deltas = header.lf_delta_ref;
            pp.mode_deltas = header.lf_delta_mode;

            pp.base_qindex = header.yac_qi as i16;
            pp.y_dc_delta_q = header.ydc_qdelta;
            pp.uv_dc_delta_q = header.uvdc_qdelta;
            pp.uv_ac_delta_q = header.uvac_qdelta;

            pp.st_vp9_segments.segment_info_flags = u8::from(header.seg_enabled)
                | (u8::from(header.seg_update_map) << 1)
                | (u8::from(header.seg_temporal) << 2)
                | (u8::from(header.seg_absolute_vals) << 3);
            pp.st_vp9_segments.tree_probs = header.seg_prob;
            pp.st_vp9_segments.pred_probs = if header.seg_temporal {
                header.seg_pred_prob
            } else {
                [255; 3]
            };
            for i in 0..8 {
                let f = &header.seg_feat[i];
                pp.st_vp9_segments.feature_mask[i] = u8::from(f.q_enabled)
                    | (u8::from(f.lf_enabled) << 1)
                    | (u8::from(f.ref_enabled) << 2)
                    | (u8::from(f.skip_enabled) << 3);
                pp.st_vp9_segments.feature_data[i][0] = f.q_val;
                pp.st_vp9_segments.feature_data[i][1] = f.lf_val;
                pp.st_vp9_segments.feature_data[i][2] = f.ref_val as i16;
                pp.st_vp9_segments.feature_data[i][3] = 0;
            }

            pp.log2_tile_cols = header.log2_tile_cols;
            pp.log2_tile_rows = header.log2_tile_rows;
            pp.uncompressed_header_size_byte_aligned = header.uncompressed_header_size as u16;
            pp.first_partition_size = header.compressed_header_size;
            self.vp9_report_id = self.vp9_report_id.wrapping_add(1);
            pp.status_report_feedback_number = 1u32.wrapping_add(self.vp9_report_id);

            let aligned_bs_len = ((slice_data.len() + 127) & !127) as u32;
            let slice = [DxvaSliceVpxShort {
                bsnal_unit_data_location: 0,
                slice_bytes_in_buffer: aligned_bs_len,
                w_bad_slice_chopping: 0,
            }];

            Self::submit_buffers(&shared, slot, &pp, &slice, slice_data)?;

            let (cp, tc, mc) = map_vp9_colorspace(header.color_space);
            let entry = Vp9DpbEntry {
                lease: Arc::clone(&lease),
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

            Ok(Some(self.build_output(
                shared,
                lease,
                timestamp_us,
                duration_us,
                header.width,
                header.height,
                header.width,
                header.height,
                header.bit_depth,
                cp,
                tc,
                mc,
                header.color_range_full,
            )?))
        }

        fn decode_av1_packet(
            &mut self,
            data: &[u8],
            timestamp_us: i64,
            duration_us: i64,
        ) -> Result<Vec<D3d11FrameOutput>, D3d11Error> {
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
                            .ok_or(D3d11Error::Bitstream(BitstreamError::MissingReference(
                                ref_slot,
                            )))?;
                        if refresh_frame_flags != 0 {
                            for i in 0..NUM_REF_FRAMES {
                                if (refresh_frame_flags & (1 << i)) != 0 {
                                    self.av1_dpb[i] = Some(entry.clone());
                                }
                            }
                        }
                        let shared = self.shared.as_ref().ok_or(D3d11Error::PoolTimeout)?.clone();
                        outputs.push(self.build_output(
                            shared,
                            entry.lease,
                            timestamp_us,
                            duration_us,
                            entry.width,
                            entry.height,
                            entry.display_width,
                            entry.display_height,
                            entry.bit_depth,
                            entry.color_primaries,
                            entry.transfer_characteristics,
                            entry.matrix_coefficients,
                            entry.full_range,
                        )?);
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
        ) -> Result<Option<D3d11FrameOutput>, D3d11Error> {
            let pool = self.pool.as_ref().ok_or(D3d11Error::PoolTimeout)?;
            let lease = Arc::new(
                pool.acquire(ACQUIRE_TIMEOUT)
                    .ok_or(D3d11Error::PoolTimeout)?,
            );
            let shared = self.shared.as_ref().ok_or(D3d11Error::PoolTimeout)?.clone();
            let slot = lease.slot_index();

            let mut pp = DxvaPicParamsAv1::default();
            pp.width = header.upscaled_width;
            pp.height = header.frame_height;
            pp.max_width = seq.max_frame_width_minus_1 as u32 + 1;
            pp.max_height = seq.max_frame_height_minus_1 as u32 + 1;
            pp.curr_pic_texture_index = slot as u8;
            pp.superres_denom = if header.use_superres {
                header.coded_denom + 9
            } else {
                8
            };
            pp.bitdepth = seq.bit_depth;
            pp.seq_profile = seq.seq_profile;

            pp.tiles.cols = header.tile_cols as u8;
            pp.tiles.rows = header.tile_rows as u8;
            pp.tiles.context_update_id = header.context_update_tile_id;
            for i in 0..(header.tile_cols as usize).min(64) {
                pp.tiles.widths[i] = header.width_in_sbs_minus_1[i] + 1;
            }
            for i in 0..(header.tile_rows as usize).min(64) {
                pp.tiles.heights[i] = header.height_in_sbs_minus_1[i] + 1;
            }

            pp.coding_param_tool_flags = (u32::from(seq.use_128x128_superblock) << 0)
                | (u32::from(seq.enable_intra_edge_filter) << 1)
                | (u32::from(seq.enable_interintra_compound) << 2)
                | (u32::from(seq.enable_masked_compound) << 3)
                | (u32::from(header.allow_warped_motion) << 4)
                | (u32::from(seq.enable_dual_filter) << 5)
                | (u32::from(seq.enable_jnt_comp) << 6)
                | (u32::from(header.allow_screen_content_tools) << 7)
                | (u32::from(header.force_integer_mv) << 8)
                | (u32::from(seq.enable_cdef) << 9)
                | (u32::from(seq.enable_restoration) << 10)
                | (u32::from(seq.film_grain_params_present) << 11)
                | (u32::from(header.allow_intrabc) << 12)
                | (u32::from(header.allow_high_precision_mv) << 13)
                | (u32::from(header.is_motion_mode_switchable) << 14)
                | (u32::from(seq.enable_filter_intra) << 15)
                | (u32::from(header.disable_frame_end_update_cdf) << 16)
                | (u32::from(header.disable_cdf_update) << 17)
                | (u32::from(header.reference_select) << 18)
                | (u32::from(header.skip_mode_present) << 19)
                | (u32::from(header.reduced_tx_set) << 20)
                | (u32::from(header.use_superres) << 21)
                | ((u32::from(header.tx_mode) & 3) << 22)
                | (u32::from(header.use_ref_frame_mvs) << 24)
                | (u32::from(seq.enable_ref_frame_mvs) << 25)
                | (1u32 << 26);

            pp.format_and_picture_info_flags = (header.frame_type & 3)
                | (u8::from(header.show_frame) << 2)
                | (u8::from(header.showable_frame) << 3)
                | (u8::from(seq.color_config.subsampling_x) << 4)
                | (u8::from(seq.color_config.subsampling_y) << 5)
                | (u8::from(seq.color_config.mono_chrome) << 6);

            pp.primary_ref_frame = header.primary_ref_frame;
            pp.order_hint = header.order_hint as u8;
            pp.order_hint_bits = if seq.enable_order_hint {
                seq.order_hint_bits_minus_1 + 1
            } else {
                0
            };

            pp.ref_frame_map_texture_index = [0xff; 8];
            if !(header.frame_type == crate::bitstream::AV1_FRAME_KEY && header.show_frame) {
                for i in 0..NUM_REF_FRAMES {
                    if let Some(ref entry) = self.av1_dpb[i] {
                        pp.ref_frame_map_texture_index[i] = entry.lease.slot_index() as u8;
                    }
                }
            }
            for i in 0..AV1_REFS_PER_FRAME {
                let ref_idx = header.ref_frame_idx[i] as usize;
                let ref_entry = if header.frame_type == crate::bitstream::AV1_FRAME_KEY
                    && header.show_frame
                {
                    None
                } else {
                    self.av1_dpb.get(ref_idx).and_then(|x| x.as_ref())
                };
                pp.frame_refs[i].width = ref_entry.map_or(0, |e| e.width);
                pp.frame_refs[i].height = ref_entry.map_or(0, |e| e.height);
                pp.frame_refs[i].index = if ref_entry.is_some() {
                    ref_idx as u8
                } else {
                    0xff
                };
                let gm_slot = 1 + i;
                pp.frame_refs[i].global_motion_flags = u8::from(header.gm_invalid[gm_slot])
                    | ((header.gm_type[gm_slot] & 3) << 1);
                pp.frame_refs[i].wmmat = header.gm_params[gm_slot];
            }

            let remap_lr = |v: u8| -> u8 {
                match v {
                    0 => 0,
                    1 => 3,
                    2 => 1,
                    3 => 2,
                    _ => 0,
                }
            };
            pp.loop_filter.filter_level =
                [header.loop_filter_level[0], header.loop_filter_level[1]];
            pp.loop_filter.filter_level_u = header.loop_filter_level[2];
            pp.loop_filter.filter_level_v = header.loop_filter_level[3];
            pp.loop_filter.sharpness_level = header.loop_filter_sharpness;
            pp.loop_filter.control_flags = u8::from(header.loop_filter_delta_enabled)
                | (u8::from(header.loop_filter_delta_update) << 1)
                | (u8::from(header.delta_lf_multi) << 2)
                | (u8::from(header.delta_lf_present) << 3);
            let mut ref_deltas = [0i8; AV1_TOTAL_REFS_PER_FRAME];
            ref_deltas.copy_from_slice(&header.loop_filter_ref_deltas[..AV1_TOTAL_REFS_PER_FRAME]);
            pp.loop_filter.ref_deltas = ref_deltas;
            pp.loop_filter.mode_deltas = header.loop_filter_mode_deltas;
            pp.loop_filter.delta_lf_res = header.delta_lf_res;
            pp.loop_filter.frame_restoration_type = [
                remap_lr(header.lr_type[0]),
                remap_lr(header.lr_type[1]),
                remap_lr(header.lr_type[2]),
            ];
            let uses_lr = header.lr_type[0] != 0 || header.lr_type[1] != 0 || header.lr_type[2] != 0;
            let lr_u = u16::from(header.lr_unit_shift);
            let lr_uv = u16::from(header.lr_uv_shift);
            pp.loop_filter.log2_restoration_unit_size = if uses_lr {
                [6 + lr_u, 6 + lr_u - lr_uv, 6 + lr_u - lr_uv]
            } else {
                [8, 8, 8]
            };

            pp.quantization.control_flags =
                u8::from(header.delta_q_present) | ((header.delta_q_res & 3) << 1);
            pp.quantization.base_qindex = header.base_q_idx;
            pp.quantization.y_dc_delta_q = header.delta_q_y_dc;
            pp.quantization.u_dc_delta_q = header.delta_q_u_dc;
            pp.quantization.v_dc_delta_q = header.delta_q_v_dc;
            pp.quantization.u_ac_delta_q = header.delta_q_u_ac;
            pp.quantization.v_ac_delta_q = header.delta_q_v_ac;
            pp.quantization.qm_y = if header.using_qmatrix {
                header.qm_y
            } else {
                0xff
            };
            pp.quantization.qm_u = if header.using_qmatrix {
                header.qm_u
            } else {
                0xff
            };
            pp.quantization.qm_v = if header.using_qmatrix {
                header.qm_v
            } else {
                0xff
            };

            pp.cdef.control_flags =
                (header.cdef_damping_minus_3 & 3) | ((header.cdef_bits & 3) << 2);
            for i in 0..8 {
                pp.cdef.y_strengths[i] =
                    (header.cdef_y_pri_strength[i] & 0x3f)
                        | ((header.cdef_y_sec_strength[i] & 0x03) << 6);
                pp.cdef.uv_strengths[i] =
                    (header.cdef_uv_pri_strength[i] & 0x3f)
                        | ((header.cdef_uv_sec_strength[i] & 0x03) << 6);
            }

            pp.interp_filter = header.interpolation_filter;

            pp.segmentation.control_flags = u8::from(header.segmentation_enabled)
                | (u8::from(header.segmentation_update_map) << 1)
                | (u8::from(header.segmentation_update_data) << 2)
                | (u8::from(header.segmentation_temporal_update) << 3);
            for s in 0..8 {
                let mut mask = 0u8;
                for f in 0..AV1_SEG_LVL_MAX {
                    if header.feature_enabled[s][f] {
                        mask |= 1u8 << f;
                    }
                    pp.segmentation.feature_data[s][f] = header.feature_value[s][f];
                }
                pp.segmentation.feature_mask[s] = mask;
            }

            if seq.film_grain_params_present && header.film_grain.apply_grain {
                let fg = &header.film_grain;
                let mc_identity = u16::from(seq.color_config.matrix_coefficients == 0);
                pp.film_grain.control_flags = 1
                    | ((u16::from(fg.grain_scaling_minus_8) & 3) << 1)
                    | (u16::from(fg.chroma_scaling_from_luma) << 3)
                    | ((u16::from(fg.ar_coeff_lag) & 3) << 4)
                    | ((u16::from(fg.ar_coeff_shift_minus_6) & 3) << 6)
                    | ((u16::from(fg.grain_scale_shift) & 3) << 8)
                    | (u16::from(fg.overlap_flag) << 10)
                    | (u16::from(fg.clip_to_restricted_range) << 11)
                    | (mc_identity << 12);
                pp.film_grain.grain_seed = fg.grain_seed;
                pp.film_grain.num_y_points = fg.num_y_points;
                for i in 0..(fg.num_y_points as usize).min(14) {
                    pp.film_grain.scaling_points_y[i] =
                        [fg.point_y_value[i], fg.point_y_scaling[i]];
                }
                pp.film_grain.num_cb_points = fg.num_cb_points;
                for i in 0..(fg.num_cb_points as usize).min(10) {
                    pp.film_grain.scaling_points_cb[i] =
                        [fg.point_cb_value[i], fg.point_cb_scaling[i]];
                }
                pp.film_grain.num_cr_points = fg.num_cr_points;
                for i in 0..(fg.num_cr_points as usize).min(10) {
                    pp.film_grain.scaling_points_cr[i] =
                        [fg.point_cr_value[i], fg.point_cr_scaling[i]];
                }
                pp.film_grain.ar_coeffs_y = fg.ar_coeffs_y_plus_128;
                pp.film_grain.ar_coeffs_cb = fg.ar_coeffs_cb_plus_128;
                pp.film_grain.ar_coeffs_cr = fg.ar_coeffs_cr_plus_128;
                pp.film_grain.cb_mult = fg.cb_mult;
                pp.film_grain.cb_luma_mult = fg.cb_luma_mult;
                pp.film_grain.cr_mult = fg.cr_mult;
                pp.film_grain.cr_luma_mult = fg.cr_luma_mult;
                pp.film_grain.cb_offset = fg.cb_offset as i16;
                pp.film_grain.cr_offset = fg.cr_offset as i16;
            }
            pp.status_report_feedback_number = 0;

            let dxva_tiles: Vec<DxvaTileAv1> = tiles
                .iter()
                .map(|t| DxvaTileAv1 {
                    data_offset: t.offset,
                    data_size: t.size,
                    row: t.row,
                    column: t.column,
                    reserved_16_bits: 0,
                    anchor_frame: 0xff,
                    reserved_8_bits: 0,
                })
                .collect();

            Self::submit_buffers(&shared, slot, &pp, &dxva_tiles, bitstream)?;

            if header.frame_type == crate::bitstream::AV1_FRAME_KEY && header.show_frame {
                self.av1_dpb = Default::default();
            }
            let entry = Av1DpbEntry {
                lease: Arc::clone(&lease),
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

            Ok(Some(self.build_output(
                shared,
                lease,
                timestamp_us,
                duration_us,
                header.upscaled_width,
                header.frame_height,
                header.render_width,
                header.render_height,
                seq.bit_depth,
                seq.color_config.color_primaries,
                seq.color_config.transfer_characteristics,
                seq.color_config.matrix_coefficients,
                seq.color_config.color_range,
            )?))
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::*;
