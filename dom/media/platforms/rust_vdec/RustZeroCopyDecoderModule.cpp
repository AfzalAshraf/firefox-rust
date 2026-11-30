/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#include "RustZeroCopyDecoderModule.h"

#include "AOMDecoder.h"
#include "RustZeroCopyMediaDataDecoder.h"
#include "VPXDecoder.h"
#include "VideoLimits.h"
#include "VideoUtils.h"
#include "mozilla/Logging.h"
#include "mozilla/StaticPrefs_media.h"
#include "mozilla/UniquePtrExtensions.h"
#include "mozilla/gfx/gfxVars.h"
#include "nsXULAppAPI.h"

#ifdef XP_WIN
#  include "mozilla/gfx/DeviceManagerDx.h"
#endif

#ifdef MOZ_WIDGET_GTK
#  include "mozilla/widget/DMABufDevice.h"
#endif

namespace mozilla {

namespace vdec_ffi = media::vdec_ffi;

/* static */
already_AddRefed<PlatformDecoderModule> RustZeroCopyDecoderModule::Create() {
  return MakeAndAddRef<RustZeroCopyDecoderModule>();
}

nsresult RustZeroCopyDecoderModule::Startup() { return NS_OK; }

/* static */
Maybe<vdec_ffi::RustVdecCodec> RustZeroCopyDecoderModule::GetCodec(
    const nsACString& aMimeType) {
  if (VPXDecoder::IsVP9(aMimeType)) {
    return Some(vdec_ffi::RustVdecCodec::Vp9);
  }
  if (AOMDecoder::IsAV1(aMimeType)) {
    return Some(vdec_ffi::RustVdecCodec::Av1);
  }
  return Nothing();
}

bool RustZeroCopyDecoderModule::SupportsColorDepth(
    gfx::ColorDepth aColorDepth, DecoderDoctorDiagnostics* aDiagnostics) const {
  return aColorDepth == gfx::ColorDepth::COLOR_8 ||
         aColorDepth == gfx::ColorDepth::COLOR_10;
}

/* static */
size_t RustZeroCopyDecoderModule::GetResolutionBucket(int32_t aWidth,
                                                      int32_t aHeight) {
  if (aWidth > 4096 || aHeight > 2160) {
    return 2;  // >4K (up to 8K)
  }
  if (aWidth > 1920 || aHeight > 1080) {
    return 1;  // >1080p up to 4K
  }
  return 0;  // <=1080p or unspecified
}

bool RustZeroCopyDecoderModule::ProbeHardwareSupport(
    vdec_ffi::RustVdecCodec aCodec, gfx::ColorDepth aColorDepth, int32_t aWidth,
    int32_t aHeight) const {
  const size_t codecIdx = aCodec == vdec_ffi::RustVdecCodec::Vp9 ? 0 : 1;
  const size_t depthIdx = aColorDepth == gfx::ColorDepth::COLOR_10 ? 1 : 0;
  const bool exactAbove8k = aWidth > 7680 || aHeight > 4320;
  const size_t bucket = GetResolutionBucket(aWidth, aHeight);

  if (!exactAbove8k) {
    MutexAutoLock lock(mProbeMutex);
    if (mSupportCache[codecIdx][depthIdx][bucket].isSome()) {
      return mSupportCache[codecIdx][depthIdx][bucket].ref();
    }
  }

  uint32_t probeW = 0;
  uint32_t probeH = 0;
  if (exactAbove8k) {
    probeW = static_cast<uint32_t>(aWidth);
    probeH = static_cast<uint32_t>(aHeight);
  } else if (bucket == 2) {
    probeW = 7680;
    probeH = 4320;
  } else if (bucket == 1) {
    probeW = 3840;
    probeH = 2160;
  }

  const vdec_ffi::RustVdecColorDepth ffiDepth =
      aColorDepth == gfx::ColorDepth::COLOR_10
          ? vdec_ffi::RustVdecColorDepth::Bit10
          : vdec_ffi::RustVdecColorDepth::Bit8;

  bool supported = false;
#ifdef XP_WIN
  void* devicePtr = nullptr;
  RefPtr<ID3D11Device> heldDevice;
  if (auto* dm = gfx::DeviceManagerDx::Get()) {
    if (XRE_IsGPUProcess()) {
      heldDevice = dm->GetCompositorDevice();
    }
    if (!heldDevice) {
      gfx::DeviceManagerDx::DeviceFlagSet flags;
      if (gfx::gfxVars::IsInitialized() &&
          !gfx::gfxVars::UseSoftwareWebRender()) {
        flags += gfx::DeviceManagerDx::DeviceFlag::isHardwareWebRenderInUse;
      }
      heldDevice = dm->CreateDecoderDevice(flags);
    }
    devicePtr = heldDevice.get();
  }
  supported = vdec_ffi::rust_vdec_probe_support_for_size(
      aCodec, ffiDepth, probeW, probeH, -1, devicePtr);
#elif defined(MOZ_WIDGET_GTK)
  if (gfx::gfxVars::IsInitialized() && gfx::gfxVars::UseDMABuf()) {
    UniqueFileHandle drmFd;
    {
      widget::DMABufDeviceLock device;
      if (device.GetDMABufDevice()) {
        int rawFd = device.GetDMABufDevice()->OpenDRMFd();
        if (rawFd >= 0) {
          drmFd.reset(rawFd);
        }
      }
    }
    supported = vdec_ffi::rust_vdec_probe_support_for_size(
        aCodec, ffiDepth, probeW, probeH, drmFd ? drmFd.get() : -1, nullptr);
  }
#else
  (void)ffiDepth;
  (void)probeW;
  (void)probeH;
#endif

  if (!exactAbove8k) {
    MutexAutoLock lock(mProbeMutex);
    mSupportCache[codecIdx][depthIdx][bucket] = Some(supported);
  }
  MOZ_LOG_FMT(sPDMLog, LogLevel::Debug,
              "RustZeroCopyDecoderModule::ProbeHardwareSupport codec={} "
              "bitDepth={} probe={}x{} supported={}",
              aCodec == vdec_ffi::RustVdecCodec::Vp9 ? "vp9" : "av1",
              aColorDepth == gfx::ColorDepth::COLOR_10 ? 10 : 8, probeW,
              probeH, supported);
  return supported;
}

media::DecodeSupportSet RustZeroCopyDecoderModule::SupportsMimeType(
    const nsACString& aMimeType,
    DecoderDoctorDiagnostics* aDiagnostics) const {
  UniquePtr<TrackInfo> trackInfo = CreateTrackInfoWithMIMEType(aMimeType);
  if (!trackInfo) {
    return media::DecodeSupportSet{};
  }
  return Supports(SupportDecoderParams(*trackInfo), aDiagnostics);
}

media::DecodeSupportSet RustZeroCopyDecoderModule::Supports(
    const SupportDecoderParams& aParams,
    DecoderDoctorDiagnostics* aDiagnostics) const {
  if (!StaticPrefs::media_rust_zero_copy_vdec_enabled() ||
      !vdec_ffi::rust_vdec_is_enabled()) {
    return media::DecodeSupportSet{};
  }

  if (aParams.mMediaEngineId || XRE_IsUtilityProcess() ||
      aParams.mOptions.contains(
          CreateDecoderParams::Option::HardwareDecoderNotAllowed)) {
    return media::DecodeSupportSet{};
  }

  const auto& trackInfo = aParams.mConfig;
  const auto* videoInfo = trackInfo.GetAsVideoInfo();
  if (!videoInfo) {
    return media::DecodeSupportSet{};
  }

  const Maybe<vdec_ffi::RustVdecCodec> codec = GetCodec(trackInfo.mMimeType);
  if (codec.isNothing()) {
    return media::DecodeSupportSet{};
  }

  if (*codec == vdec_ffi::RustVdecCodec::Av1 &&
      !StaticPrefs::media_av1_enabled()) {
    return media::DecodeSupportSet{};
  }

  if (videoInfo->HasAlpha()) {
    return media::DecodeSupportSet{};
  }

  if (*codec == vdec_ffi::RustVdecCodec::Vp9 &&
      aParams.mOptions.contains(CreateDecoderParams::Option::LowLatency)) {
    return media::DecodeSupportSet{};
  }

  if (!SupportsColorDepth(videoInfo->mColorDepth, aDiagnostics)) {
    return media::DecodeSupportSet{};
  }

  if (videoInfo->mColorDepth == gfx::ColorDepth::COLOR_10 &&
      aParams.mOptions.contains(
          CreateDecoderParams::Option::Output8BitPerChannel)) {
    return media::DecodeSupportSet{};
  }

  if (!gfx::gfxVars::GetCanUseHardwareVideoDecodingOrDefault()) {
    return media::DecodeSupportSet{};
  }

  if (gfx::gfxVars::IsInitialized()) {
    if (*codec == vdec_ffi::RustVdecCodec::Vp9 &&
        !gfx::gfxVars::UseVP9HwDecode()) {
      return media::DecodeSupportSet{};
    }
    if (*codec == vdec_ffi::RustVdecCodec::Av1 &&
        !gfx::gfxVars::UseAV1HwDecode()) {
      return media::DecodeSupportSet{};
    }
  }

#ifdef MOZ_WIDGET_GTK
  if (!gfx::gfxVars::IsInitialized() || !gfx::gfxVars::UseDMABuf()) {
    return media::DecodeSupportSet{};
  }
#endif

  const int32_t width =
      videoInfo->mImage.width > 0 ? videoInfo->mImage.width
                                  : videoInfo->mDisplay.width;
  const int32_t height =
      videoInfo->mImage.height > 0 ? videoInfo->mImage.height
                                   : videoInfo->mDisplay.height;
  if (width > MAX_VIDEO_WIDTH || height > MAX_VIDEO_HEIGHT) {
    return media::DecodeSupportSet{};
  }

#if !defined(XP_WIN) && !defined(MOZ_WIDGET_GTK)
  return media::DecodeSupportSet{};
#else
  if (!ProbeHardwareSupport(*codec, videoInfo->mColorDepth, width, height)) {
    return media::DecodeSupportSet{};
  }

  return media::DecodeSupport::HardwareDecode;
#endif
}

RefPtr<PlatformDecoderModule::CreateDecoderPromise>
RustZeroCopyDecoderModule::AsyncCreateDecoder(
    const CreateDecoderParams& aParams) {
  if (Supports(SupportDecoderParams(aParams), nullptr).isEmpty()) {
    return CreateDecoderPromiseFrom(nullptr, aParams);
  }

  if (XRE_IsGPUProcess() && !aParams.mKnowsCompositor) {
    return CreateDecoderPromiseFrom(
        nullptr, aParams,
        MediaResult(NS_ERROR_DOM_MEDIA_INITIALIZATION_ERR,
                    RESULT_DETAIL("Missing KnowsCompositor in GPU process")));
  }

  const Maybe<vdec_ffi::RustVdecCodec> codec =
      GetCodec(aParams.mConfig.mMimeType);
  if (codec.isNothing()) {
    return CreateDecoderPromiseFrom(nullptr, aParams);
  }

  RefPtr<RustZeroCopyMediaDataDecoder> decoder =
      new RustZeroCopyMediaDataDecoder(aParams, *codec);
  return decoder->InitSession();
}

}  // namespace mozilla
