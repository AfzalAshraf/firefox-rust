/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#include "RustZeroCopyMediaDataDecoder.h"

#include <utility>

#include "ImageContainer.h"
#include "MediaData.h"
#include "MediaResult.h"
#include "TimeUnits.h"
#include "VideoUtils.h"
#include "gfxUtils.h"
#include "mozilla/Logging.h"
#include "mozilla/ProfilerMarkers.h"
#include "mozilla/ScopeExit.h"
#include "mozilla/StaticPrefs_media.h"
#include "mozilla/UniquePtrExtensions.h"
#include "mozilla/gfx/gfxVars.h"
#include "nsError.h"
#include "nsPrintfCString.h"
#include "nsXULAppAPI.h"

#ifdef XP_WIN
#  include <d3d11.h>

#  include "mozilla/gfx/2D.h"
#  include "mozilla/gfx/DeviceManagerDx.h"
#  include "mozilla/gfx/FileHandleWrapper.h"
#  include "mozilla/gfx/SourceSurfaceRawData.h"
#  include "mozilla/layers/CompositeProcessFencesHolderMap.h"
#  include "mozilla/layers/D3D11ZeroCopyTextureImage.h"
#  include "mozilla/layers/FenceD3D11.h"
#  include "mozilla/layers/TextureClient.h"
#  include "mozilla/layers/TextureD3D11.h"
#endif

#ifdef MOZ_WIDGET_GTK
#  include <unistd.h>

#  include "mozilla/layers/DMABUFSurfaceImage.h"
#  include "mozilla/widget/DMABufDevice.h"
#  include "mozilla/widget/DMABufSurface.h"
#  include "mozilla/widget/va_drmcommon.h"
#endif

namespace mozilla {

namespace vdec_ffi = media::vdec_ffi;
using media::TimeUnit;

namespace {

constexpr uint32_t kDefaultPoolSize = 16;

uint32_t ComputePoolSize(uint32_t aWidth, uint32_t aHeight,
                         gfx::ColorDepth aColorDepth) {
  // 8K P010 surfaces consume ~100 MiB each; 12 surfaces keeps DPB (8 refs) +
  // WebRender front/back frames fed without stalling or exhausting GPU VRAM.
  if (aWidth > 4096 || aHeight > 2160) {
    return aColorDepth == gfx::ColorDepth::COLOR_10 ? 12 : 14;
  }
  return kDefaultPoolSize;
}

#ifdef XP_WIN

class RustZeroCopyD3D11Image final : public layers::D3D11ZeroCopyTextureImage {
 public:
  RustZeroCopyD3D11Image(ID3D11Texture2D* aTexture, uint32_t aArrayIndex,
                         vdec_ffi::RustVdecFrameLease* aLease,
                         const gfx::IntSize& aSize, const gfx::IntRect& aRect,
                         gfx::SurfaceFormat aFormat,
                         gfx::ColorSpace2 aColorSpace,
                         gfx::ColorRange aColorRange,
                         gfx::TransferFunction aTransferFunction,
                         const Maybe<gfx::HDRMetadata>& aHDRMetadata,
                         gfx::ColorDepth aColorDepth)
      : D3D11ZeroCopyTextureImage(aTexture, aArrayIndex, aSize, aRect, aFormat,
                                  aColorSpace, aColorRange, aTransferFunction,
                                  aHDRMetadata, aColorDepth),
        mLease(vdec_ffi::rust_vdec_frame_clone(aLease)) {}

  void AllocateRustTextureClient(layers::KnowsCompositor* aKnowsCompositor,
                                 const RefPtr<layers::FenceD3D11>& aWriteFence) {
    if (mTextureClient || !aKnowsCompositor) {
      return;
    }
    vdec_ffi::RustVdecFrameLease* tcLease =
        vdec_ffi::rust_vdec_frame_clone(mLease);
    std::function<void()> deallocCallback;
    if (tcLease) {
      deallocCallback = [tcLease]() {
        vdec_ffi::rust_vdec_frame_release(tcLease);
      };
    }
    mTextureClient = layers::D3D11TextureData::CreateTextureClient(
        mTexture, mArrayIndex, mSize, mFormat, mColorSpace, mColorRange,
        mTransferFunction, mHDRMetadata, aKnowsCompositor, nullptr, aWriteFence,
        std::move(deallocCallback));
    if (mTextureClient) {
      if (auto* d3dData =
              mTextureClient->GetInternalData()->AsD3D11TextureData()) {
        d3dData->IncrementAndSignalWriteFence();
      }
    }
  }

  layers::TextureClient* GetTextureClient(
      layers::KnowsCompositor* aKnowsCompositor) override {
    if (!mTextureClient && aKnowsCompositor) {
      AllocateRustTextureClient(aKnowsCompositor, nullptr);
    }
    return mTextureClient;
  }

 protected:
  ~RustZeroCopyD3D11Image() override {
    if (mLease) {
      vdec_ffi::rust_vdec_frame_release(mLease);
      mLease = nullptr;
    }
  }

 private:
  vdec_ffi::RustVdecFrameLease* mLease = nullptr;
};

class RustZeroCopyD3D11SharedImage final : public layers::Image {
 public:
  RustZeroCopyD3D11SharedImage(ID3D11Texture2D* aTexture,
                               RefPtr<gfx::FileHandleWrapper> aSharedHandle,
                               vdec_ffi::RustVdecFrameLease* aLease,
                               const gfx::IntSize& aSize,
                               const gfx::IntRect& aPictureRect,
                               gfx::SurfaceFormat aFormat,
                               gfx::ColorSpace2 aColorSpace,
                               gfx::ColorRange aColorRange,
                               gfx::TransferFunction aTransferFunction,
                               const Maybe<gfx::HDRMetadata>& aHDRMetadata,
                               gfx::ColorDepth aColorDepth)
      : Image(nullptr, layers::ImageFormat::D3D11_SHARE_HANDLE_TEXTURE),
        mTexture(aTexture),
        mSharedHandle(std::move(aSharedHandle)),
        mLease(vdec_ffi::rust_vdec_frame_clone(aLease)),
        mSize(aSize),
        mPictureRect(aPictureRect),
        mFormat(aFormat),
        mColorSpace(aColorSpace),
        mColorRange(aColorRange),
        mTransferFunction(aTransferFunction),
        mHDRMetadata(aHDRMetadata),
        mColorDepth(aColorDepth) {}

  gfx::IntSize GetSize() const override { return mSize; }
  gfx::IntRect GetPictureRect() const override { return mPictureRect; }
  gfx::ColorDepth GetColorDepth() const override { return mColorDepth; }

  layers::TextureClient* GetTextureClient(
      layers::KnowsCompositor* aKnowsCompositor) override {
    if (!mTextureClient && aKnowsCompositor && mSharedHandle) {
      vdec_ffi::RustVdecFrameLease* tcLease =
          vdec_ffi::rust_vdec_frame_clone(mLease);
      std::function<void()> deallocCallback;
      if (tcLease) {
        deallocCallback = [tcLease]() {
          vdec_ffi::rust_vdec_frame_release(tcLease);
        };
      }
      mTextureClient = layers::D3D11TextureData::CreateFromSharedHandle(
          mTexture, mSharedHandle, mSize, mFormat, mColorSpace, mColorRange,
          mTransferFunction, mHDRMetadata, aKnowsCompositor,
          std::move(deallocCallback));
    }
    return mTextureClient;
  }

  already_AddRefed<gfx::SourceSurface> GetAsSourceSurface() override {
    if (!mTexture) {
      return nullptr;
    }
    RefPtr<gfx::SourceSurface> sourceSurface =
        gfx::Factory::CreateBGRA8DataSourceSurfaceForD3D11Texture(
            mTexture, 0, mColorSpace, mColorRange, mTransferFunction);
    if (sourceSurface && sourceSurface->GetSize() != mSize) {
      MOZ_RELEASE_ASSERT(sourceSurface->GetType() ==
                         gfx::SurfaceType::DATA_ALIGNED);
      RefPtr<gfx::SourceSurfaceAlignedRawData> rawData =
          static_cast<gfx::SourceSurfaceAlignedRawData*>(sourceSurface.get());
      auto* data = rawData->GetData();
      auto stride = rawData->Stride();
      auto size = rawData->GetSize();
      auto format = rawData->GetFormat();
      sourceSurface = gfx::Factory::CreateWrappingDataSourceSurface(
          data, stride, Min(size, mSize), format,
          [](void* aClosure) {
            RefPtr<gfx::SourceSurfaceAlignedRawData> surface = dont_AddRef(
                static_cast<gfx::SourceSurfaceAlignedRawData*>(aClosure));
          },
          rawData.forget().take());
    }
    return sourceSurface.forget();
  }

  nsresult BuildSurfaceDescriptorBuffer(
      layers::SurfaceDescriptorBuffer& aSdBuffer, BuildSdbFlags aFlags,
      const std::function<layers::MemoryOrShmem(uint32_t)>& aAllocate)
      override {
    if (mTexture) {
      nsresult rv = gfx::Factory::CreateSdbForD3D11Texture(mTexture, mSize,
                                                            aSdBuffer, aAllocate);
      if (rv != NS_ERROR_NOT_IMPLEMENTED) {
        return rv;
      }
    }
    return Image::BuildSurfaceDescriptorBuffer(aSdBuffer, aFlags, aAllocate);
  }

 protected:
  ~RustZeroCopyD3D11SharedImage() override {
    mTextureClient = nullptr;
    mTexture = nullptr;
    if (mLease) {
      vdec_ffi::rust_vdec_frame_release(mLease);
      mLease = nullptr;
    }
  }

 private:
  RefPtr<ID3D11Texture2D> mTexture;
  RefPtr<gfx::FileHandleWrapper> mSharedHandle;
  RefPtr<layers::TextureClient> mTextureClient;
  vdec_ffi::RustVdecFrameLease* mLease = nullptr;
  const gfx::IntSize mSize;
  const gfx::IntRect mPictureRect;
  const gfx::SurfaceFormat mFormat;
  const gfx::ColorSpace2 mColorSpace;
  const gfx::ColorRange mColorRange;
  const gfx::TransferFunction mTransferFunction;
  const Maybe<gfx::HDRMetadata> mHDRMetadata;
  const gfx::ColorDepth mColorDepth;
};

#endif  // XP_WIN

#ifdef MOZ_WIDGET_GTK

class RustZeroCopyDMABufImage final : public layers::DMABUFSurfaceImage {
 public:
  RustZeroCopyDMABufImage(DMABufSurface* aSurface,
                          vdec_ffi::RustVdecFrameLease* aLease,
                          const gfx::IntRect& aPictureRect,
                          gfx::ColorDepth aColorDepth)
      : DMABUFSurfaceImage(aSurface),
        mLease(vdec_ffi::rust_vdec_frame_clone(aLease)),
        mPictureRect(aPictureRect),
        mColorDepth(aColorDepth) {}

  layers::DMABUFSurfaceImage* AsDMABUFSurfaceImage() override { return this; }
  gfx::ColorDepth GetColorDepth() const override { return mColorDepth; }
  gfx::IntRect GetPictureRect() const override { return mPictureRect; }

 protected:
  ~RustZeroCopyDMABufImage() override {
    if (mLease) {
      vdec_ffi::rust_vdec_frame_release(mLease);
      mLease = nullptr;
    }
  }

 private:
  vdec_ffi::RustVdecFrameLease* mLease = nullptr;
  const gfx::IntRect mPictureRect;
  const gfx::ColorDepth mColorDepth;
};

#endif  // MOZ_WIDGET_GTK

struct DecodeCallbackContext {
  RustZeroCopyMediaDataDecoder* mDecoder = nullptr;
  const MediaRawData* mSample = nullptr;
  MediaDataDecoder::DecodedData* mResults = nullptr;
  MediaResult mError = NS_OK;
  std::function<MediaResult(const vdec_ffi::RustVdecFrame*)> mHandler;
};

void OnDecodedFrame(void* aCtx, const vdec_ffi::RustVdecFrame* aFrame) {
  auto* ctx = static_cast<DecodeCallbackContext*>(aCtx);
  if (NS_FAILED(ctx->mError)) {
#ifdef XP_WIN
    if (aFrame && aFrame->is_d3d11 && aFrame->d3d11_shared_handle) {
      UniqueFileHandle discard(
          reinterpret_cast<HANDLE>(aFrame->d3d11_shared_handle));
    }
#elif defined(MOZ_WIDGET_GTK)
    if (aFrame && !aFrame->is_d3d11) {
      const uint32_t numObjects = aFrame->dmabuf.num_objects < 4
                                      ? aFrame->dmabuf.num_objects
                                      : 4;
      for (uint32_t i = 0; i < numObjects; ++i) {
        if (aFrame->dmabuf.objects[i].fd >= 0) {
          close(aFrame->dmabuf.objects[i].fd);
        }
      }
    }
#endif
    return;
  }
  ctx->mError = ctx->mHandler(aFrame);
}

const char* StatusToString(vdec_ffi::RustVdecStatus aStatus) {
  switch (aStatus) {
    case vdec_ffi::RustVdecStatus::Ok:
      return "Ok";
    case vdec_ffi::RustVdecStatus::NeedMoreData:
      return "NeedMoreData";
    case vdec_ffi::RustVdecStatus::Unsupported:
      return "Unsupported";
    case vdec_ffi::RustVdecStatus::InvalidData:
      return "InvalidData";
    case vdec_ffi::RustVdecStatus::DecodeError:
      return "DecodeError";
    case vdec_ffi::RustVdecStatus::ResourceExhausted:
      return "ResourceExhausted";
  }
  return "Unknown";
}

}  // namespace

RustZeroCopyMediaDataDecoder::RustZeroCopyMediaDataDecoder(
    const CreateDecoderParams& aParams, vdec_ffi::RustVdecCodec aCodec)
    : mInfo(aParams.VideoConfig()),
      mCodec(aCodec),
      mImageAllocator(aParams.mKnowsCompositor),
      mImageContainer(aParams.mImageContainer),
      mTaskQueue(TaskQueue::Create(
          GetMediaThreadPool(MediaThreadType::PLATFORM_DECODER),
          "RustZeroCopyMediaDataDecoder")) {}

RustZeroCopyMediaDataDecoder::~RustZeroCopyMediaDataDecoder() {
  if (mSession) {
    vdec_ffi::rust_vdec_session_destroy(mSession);
    mSession = nullptr;
  }
}

nsCString RustZeroCopyMediaDataDecoder::GetCodecName() const {
  return mCodec == vdec_ffi::RustVdecCodec::Vp9 ? "vp9"_ns : "av1"_ns;
}

RefPtr<PlatformDecoderModule::CreateDecoderPromise>
RustZeroCopyMediaDataDecoder::InitSession() {
  RefPtr<RustZeroCopyMediaDataDecoder> self = this;
  nsCOMPtr<nsISerialEventTarget> callerTarget = GetCurrentSerialEventTarget();
  if (!callerTarget) {
    callerTarget = GetMainThreadSerialEventTarget();
  }
  return InvokeAsync(mTaskQueue, __func__, [self, callerTarget]() {
    uint32_t width = self->mInfo.mImage.width > 0
                         ? static_cast<uint32_t>(self->mInfo.mImage.width)
                         : (self->mInfo.mDisplay.width > 0
                                ? static_cast<uint32_t>(self->mInfo.mDisplay.width)
                                : 0);
    uint32_t height =
        self->mInfo.mImage.height > 0
            ? static_cast<uint32_t>(self->mInfo.mImage.height)
            : (self->mInfo.mDisplay.height > 0
                   ? static_cast<uint32_t>(self->mInfo.mDisplay.height)
                   : 0);

    if (width == 0 || height == 0) {
      MediaResult err(
          NS_ERROR_DOM_MEDIA_INITIALIZATION_ERR,
          RESULT_DETAIL("RustZeroCopyMediaDataDecoder missing dimensions"));
      return self->mTaskQueue->BeginShutdown()->Then(
          callerTarget, __func__,
          [err](const ShutdownPromise::ResolveOrRejectValue&) {
            return PlatformDecoderModule::CreateDecoderPromise::CreateAndReject(
                err, __func__);
          });
    }

    vdec_ffi::RustVdecConfig cfg = {};
    cfg.codec = self->mCodec;
    cfg.width = width;
    cfg.height = height;
    cfg.color_depth = self->mInfo.mColorDepth == gfx::ColorDepth::COLOR_10
                          ? vdec_ffi::RustVdecColorDepth::Bit10
                          : vdec_ffi::RustVdecColorDepth::Bit8;
    cfg.pool_size = ComputePoolSize(width, height, self->mInfo.mColorDepth);
    cfg.drm_fd = -1;
    cfg.d3d11_device = nullptr;
    if (self->mInfo.mExtraData && !self->mInfo.mExtraData->IsEmpty()) {
      cfg.extra_data = self->mInfo.mExtraData->Elements();
      cfg.extra_data_len = self->mInfo.mExtraData->Length();
    }

#ifdef XP_WIN
    if (auto* dm = gfx::DeviceManagerDx::Get()) {
      if (XRE_IsGPUProcess()) {
        gfx::DeviceManagerDx::DeviceFlagSet flags;
        if (self->mImageAllocator &&
            self->mImageAllocator->UsingHardwareWebRender()) {
          flags += gfx::DeviceManagerDx::DeviceFlag::isHardwareWebRenderInUse;
        }
        RefPtr<ID3D11Device> candidate = dm->CreateDecoderDevice(flags);
        if (candidate && candidate == dm->GetCompositorDevice() &&
            gfx::gfxVars::HwDecodedVideoZeroCopy()) {
          self->mD3D11Device = std::move(candidate);
          cfg.d3d11_device = self->mD3D11Device.get();
          auto* fencesHolderMap = layers::CompositeProcessFencesHolderMap::Get();
          if (fencesHolderMap &&
              layers::FenceD3D11::IsSupported(self->mD3D11Device)) {
            self->mWriteFence = layers::FenceD3D11::Create(self->mD3D11Device);
          }
        }
      }
    }
#elif defined(MOZ_WIDGET_GTK)
    UniqueFileHandle drmFd;
    if (gfx::gfxVars::IsInitialized() && gfx::gfxVars::UseDMABuf()) {
      widget::DMABufDeviceLock device;
      if (device.GetDMABufDevice()) {
        int rawFd = device.GetDMABufDevice()->OpenDRMFd();
        if (rawFd >= 0) {
          drmFd.reset(rawFd);
          cfg.drm_fd = drmFd.get();
        }
      }
    }
#endif

    vdec_ffi::RustVdecStatus status =
        vdec_ffi::rust_vdec_session_create(&cfg, &self->mSession);
    if (status != vdec_ffi::RustVdecStatus::Ok || !self->mSession) {
      self->mSession = nullptr;
#ifdef XP_WIN
      self->mD3D11Device = nullptr;
      self->mWriteFence = nullptr;
#endif
      MOZ_LOG_FMT(sPDMLog, LogLevel::Debug,
                  "RustZeroCopyMediaDataDecoder({})::InitSession failed: {}",
                  fmt::ptr(self.get()), StatusToString(status));
      MediaResult err(
          NS_ERROR_DOM_MEDIA_INITIALIZATION_ERR,
          nsPrintfCString("rust_vdec_session_create failed: %s",
                          StatusToString(status)));
      return self->mTaskQueue->BeginShutdown()->Then(
          callerTarget, __func__,
          [err](const ShutdownPromise::ResolveOrRejectValue&) {
            return PlatformDecoderModule::CreateDecoderPromise::CreateAndReject(
                err, __func__);
          });
    }

    MOZ_LOG_FMT(sPDMLog, LogLevel::Debug,
                "RustZeroCopyMediaDataDecoder({})::InitSession ready codec={} "
                "{}x{}",
                fmt::ptr(self.get()),
                self->mCodec == vdec_ffi::RustVdecCodec::Vp9 ? "vp9" : "av1",
                width, height);
    return PlatformDecoderModule::CreateDecoderPromise::CreateAndResolve(
        self, __func__);
  });
}

RefPtr<MediaDataDecoder::InitPromise> RustZeroCopyMediaDataDecoder::Init() {
  RefPtr<RustZeroCopyMediaDataDecoder> self = this;
  return InvokeAsync(mTaskQueue, __func__, [self]() {
    if (self->mIsShutdown || !self->mSession) {
      return InitPromise::CreateAndReject(
          MediaResult(NS_ERROR_DOM_MEDIA_INITIALIZATION_ERR,
                      RESULT_DETAIL("RustZeroCopyMediaDataDecoder closed")),
          __func__);
    }
    return InitPromise::CreateAndResolve(TrackInfo::kVideoTrack, __func__);
  });
}

RefPtr<MediaDataDecoder::DecodePromise> RustZeroCopyMediaDataDecoder::Decode(
    MediaRawData* aSample) {
  return InvokeAsync<MediaRawData*>(
      mTaskQueue, this, __func__, &RustZeroCopyMediaDataDecoder::ProcessDecode,
      aSample);
}

RefPtr<MediaDataDecoder::DecodePromise>
RustZeroCopyMediaDataDecoder::ProcessDecode(MediaRawData* aSample) {
  AUTO_PROFILER_LABEL("RustZeroCopyMediaDataDecoder::ProcessDecode",
                      MEDIA_PLAYBACK);
  MOZ_ASSERT(mTaskQueue->IsOnCurrentThread());

  if (mIsShutdown || !mSession) {
    return DecodePromise::CreateAndReject(
        MediaResult(NS_ERROR_DOM_MEDIA_CANCELED,
                    RESULT_DETAIL("Decoder already shut down")),
        __func__);
  }

  DecodedData results;
  DecodeCallbackContext ctx;
  ctx.mDecoder = this;
  ctx.mSample = aSample;
  ctx.mResults = &results;
  ctx.mHandler = [&](const vdec_ffi::RustVdecFrame* aFrame) -> MediaResult {
    RefPtr<VideoData> video;
    MediaResult rv = CreateVideoData(aFrame, aSample, video);
    if (NS_FAILED(rv)) {
      return rv;
    }
    if (video) {
      results.AppendElement(std::move(video));
    }
    return NS_OK;
  };

  vdec_ffi::RustVdecStatus status = vdec_ffi::rust_vdec_session_decode(
      mSession, aSample->Data(), aSample->Size(),
      aSample->mTime.ToMicroseconds(), aSample->mDuration.ToMicroseconds(),
      &OnDecodedFrame, &ctx);

  if (NS_FAILED(ctx.mError)) {
    return DecodePromise::CreateAndReject(std::move(ctx.mError), __func__);
  }

  if (status == vdec_ffi::RustVdecStatus::NeedMoreData) {
    return DecodePromise::CreateAndResolve(DecodedData(), __func__);
  }

  if (status != vdec_ffi::RustVdecStatus::Ok) {
    MOZ_LOG_FMT(sPDMLog, LogLevel::Debug,
                "RustZeroCopyMediaDataDecoder({})::ProcessDecode failed: {}",
                fmt::ptr(this), StatusToString(status));
    return DecodePromise::CreateAndReject(
        MediaResult(
            NS_ERROR_DOM_MEDIA_DECODE_ERR,
            nsPrintfCString("rust_vdec_session_decode failed: %s",
                            StatusToString(status))),
        __func__);
  }

  return DecodePromise::CreateAndResolve(std::move(results), __func__);
}

MediaResult RustZeroCopyMediaDataDecoder::CreateVideoData(
    const vdec_ffi::RustVdecFrame* aFrame, const MediaRawData* aSample,
    RefPtr<VideoData>& aOutVideoData) {
  if (!aFrame || !aFrame->lease) {
#ifdef XP_WIN
    if (aFrame && aFrame->is_d3d11 && aFrame->d3d11_shared_handle) {
      UniqueFileHandle discard(
          reinterpret_cast<HANDLE>(aFrame->d3d11_shared_handle));
    }
#elif defined(MOZ_WIDGET_GTK)
    if (aFrame && !aFrame->is_d3d11) {
      const uint32_t numObjects = aFrame->dmabuf.num_objects < 4
                                      ? aFrame->dmabuf.num_objects
                                      : 4;
      for (uint32_t i = 0; i < numObjects; ++i) {
        if (aFrame->dmabuf.objects[i].fd >= 0) {
          close(aFrame->dmabuf.objects[i].fd);
        }
      }
    }
#endif
    return MediaResult(NS_ERROR_DOM_MEDIA_DECODE_ERR,
                       RESULT_DETAIL("Invalid decoded frame from rust_vdec"));
  }

  const uint32_t dispW =
      aFrame->display_width ? aFrame->display_width : aFrame->width;
  const uint32_t dispH =
      aFrame->display_height ? aFrame->display_height : aFrame->height;
  const gfx::IntSize codedSize(static_cast<int32_t>(aFrame->width),
                               static_cast<int32_t>(aFrame->height));
  const gfx::IntRect pictureRect(0, 0, static_cast<int32_t>(dispW),
                                 static_cast<int32_t>(dispH));

  gfx::IntSize displaySize = mInfo.mDisplay;
  if (displaySize.IsEmpty() ||
      (mInfo.mImage.width > 0 && mInfo.mImage.height > 0 &&
       gfx::IntSize(static_cast<int32_t>(dispW), static_cast<int32_t>(dispH)) !=
           mInfo.mImage &&
       mInfo.mDisplay == mInfo.mImage)) {
    displaySize = gfx::IntSize(static_cast<int32_t>(dispW),
                               static_cast<int32_t>(dispH));
  }

  const gfx::ColorDepth colorDepth =
      aFrame->color_depth == vdec_ffi::RustVdecColorDepth::Bit10
          ? gfx::ColorDepth::COLOR_10
          : gfx::ColorDepth::COLOR_8;

  const auto cicpPrimaries =
      static_cast<gfx::CICP::ColourPrimaries>(aFrame->color_primaries);
  const auto cicpTransfer =
      static_cast<gfx::CICP::TransferCharacteristics>(
          aFrame->transfer_characteristics);
  const auto cicpMatrix =
      static_cast<gfx::CICP::MatrixCoefficients>(aFrame->matrix_coefficients);

  const gfx::YUVColorSpace yuvColorSpace =
      gfxUtils::CicpToColorSpace(cicpMatrix, cicpPrimaries, sPDMLog)
          .valueOr(mInfo.mColorSpace.valueOr(
              DefaultColorSpace(gfx::IntSize(pictureRect.width, pictureRect.height))));

  Maybe<gfx::ColorSpace2> colorPrimaries =
      gfxUtils::CicpToColorPrimaries(cicpPrimaries, sPDMLog);
  if (colorPrimaries.isNothing() ||
      *colorPrimaries == gfx::ColorSpace2::UNKNOWN) {
    colorPrimaries = mInfo.mColorPrimaries;
  }

  Maybe<gfx::TransferFunction> transferFunction =
      gfxUtils::CicpToTransferFunction(cicpTransfer);
  if (transferFunction.isNothing()) {
    transferFunction = mInfo.mTransferFunction;
  }

  gfx::ColorRange colorRange = aFrame->full_range ? gfx::ColorRange::FULL
                                                  : gfx::ColorRange::LIMITED;
  if (!aFrame->full_range &&
      aFrame->color_primaries == gfx::CICP::CP_UNSPECIFIED &&
      aFrame->transfer_characteristics == gfx::CICP::TC_UNSPECIFIED &&
      aFrame->matrix_coefficients == gfx::CICP::MC_UNSPECIFIED) {
    colorRange = mInfo.mColorRange;
  }

  RefPtr<layers::Image> image;

#ifdef XP_WIN
  if (aFrame->is_d3d11) {
    UniqueFileHandle ownedSharedHandle;
    if (aFrame->d3d11_shared_handle) {
      ownedSharedHandle.reset(
          reinterpret_cast<HANDLE>(aFrame->d3d11_shared_handle));
    }

    const gfx::SurfaceFormat surfaceFormat =
        colorDepth == gfx::ColorDepth::COLOR_10 ? gfx::SurfaceFormat::P010
                                                : gfx::SurfaceFormat::NV12;
    const gfx::IntSize evenSize(
        static_cast<int32_t>((aFrame->width + 1) & ~1u),
        static_cast<int32_t>((aFrame->height + 1) & ~1u));
    const gfx::ColorSpace2 colorSpace2 =
        colorPrimaries.valueOr(gfx::ToColorSpace2(yuvColorSpace));
    const gfx::TransferFunction tf =
        transferFunction.valueOr(gfx::TransferFunction::BT709);

    auto* texture = static_cast<ID3D11Texture2D*>(aFrame->d3d11_texture);
    if (aFrame->d3d11_same_device && XRE_IsGPUProcess() && texture) {
      RefPtr<RustZeroCopyD3D11Image> d3dImage = new RustZeroCopyD3D11Image(
          texture, aFrame->d3d11_array_index, aFrame->lease, evenSize,
          pictureRect, surfaceFormat, colorSpace2, colorRange, tf,
          mInfo.mHDRMetadata, colorDepth);
      if (mImageAllocator) {
        d3dImage->AllocateRustTextureClient(mImageAllocator, mWriteFence);
      }
      image = d3dImage.forget();
    } else if (ownedSharedHandle) {
      RefPtr<gfx::FileHandleWrapper> handleWrapper =
          MakeRefPtr<gfx::FileHandleWrapper>(std::move(ownedSharedHandle));
      RefPtr<RustZeroCopyD3D11SharedImage> sharedImage =
          new RustZeroCopyD3D11SharedImage(
              texture, std::move(handleWrapper), aFrame->lease, evenSize,
              pictureRect, surfaceFormat, colorSpace2, colorRange, tf,
              mInfo.mHDRMetadata, colorDepth);
      if (mImageAllocator) {
        (void)sharedImage->GetTextureClient(mImageAllocator);
      }
      image = sharedImage.forget();
    }
  }
#elif defined(MOZ_WIDGET_GTK)
  if (!aFrame->is_d3d11) {
    VADRMPRIMESurfaceDescriptor vaDesc = {};
    vaDesc.fourcc = aFrame->dmabuf.fourcc;
    vaDesc.width = aFrame->dmabuf.width;
    vaDesc.height = aFrame->dmabuf.height;
    vaDesc.num_objects = aFrame->dmabuf.num_objects;
    for (uint32_t i = 0; i < 4; ++i) {
      vaDesc.objects[i].fd = i < aFrame->dmabuf.num_objects
                                 ? aFrame->dmabuf.objects[i].fd
                                 : -1;
      vaDesc.objects[i].size = aFrame->dmabuf.objects[i].size;
      vaDesc.objects[i].drm_format_modifier = aFrame->dmabuf.objects[i].modifier;
    }
    vaDesc.num_layers = aFrame->dmabuf.num_layers;
    for (uint32_t i = 0; i < 4; ++i) {
      vaDesc.layers[i].drm_format = aFrame->dmabuf.layers[i].drm_format;
      vaDesc.layers[i].num_planes = aFrame->dmabuf.layers[i].num_planes;
      for (uint32_t j = 0; j < 4; ++j) {
        vaDesc.layers[i].object_index[j] =
            aFrame->dmabuf.layers[i].object_index[j];
        vaDesc.layers[i].offset[j] = aFrame->dmabuf.layers[i].offset[j];
        vaDesc.layers[i].pitch[j] = aFrame->dmabuf.layers[i].pitch[j];
      }
    }

    auto closeRemainingFds = MakeScopeExit([&]() {
      DMABufSurfaceYUV::ReleaseVADRMPRIMESurfaceDescriptor(vaDesc);
      for (uint32_t i = 0; i < 4; ++i) {
        if (vaDesc.objects[i].fd >= 0) {
          close(vaDesc.objects[i].fd);
          vaDesc.objects[i].fd = -1;
        }
      }
    });

    RefPtr<DMABufSurfaceYUV> surface = DMABufSurfaceYUV::CreateYUVSurface(
        vaDesc, codedSize.width, codedSize.height);
    if (!surface) {
      return MediaResult(NS_ERROR_DOM_MEDIA_DECODE_ERR,
                         RESULT_DETAIL("Failed to import VA-API DMABuf surface"));
    }

    surface->SetYUVColorSpace(yuvColorSpace);
    surface->SetColorRange(colorRange);
    if (colorPrimaries) {
      surface->SetColorPrimaries(*colorPrimaries);
    }
    if (transferFunction) {
      surface->SetTransferFunction(*transferFunction);
    }
    if (mInfo.mHDRMetadata) {
      surface->SetHDRMetadata(*mInfo.mHDRMetadata);
    }
    surface->GlobalRefCountCreate();
    int refFd = surface->GetGlobalRefCountFd();
    if (refFd > 0) {
      vdec_ffi::rust_vdec_attach_dmabuf_refcount(aFrame->lease, refFd);
    }

    image = new RustZeroCopyDMABufImage(surface, aFrame->lease, pictureRect,
                                        colorDepth);
  }
#endif

  if (!image) {
    return MediaResult(NS_ERROR_DOM_MEDIA_DECODE_ERR,
                       RESULT_DETAIL("Unsupported zero-copy frame output"));
  }

  const TimeUnit pts = TimeUnit::FromMicroseconds(aFrame->timestamp_us);
  const TimeUnit duration =
      aFrame->duration_us > 0 ? TimeUnit::FromMicroseconds(aFrame->duration_us)
                              : aSample->mDuration;
  const TimeUnit timecode =
      aSample->mTimecode.IsValid() ? aSample->mTimecode : pts;

  RefPtr<VideoData> video = VideoData::CreateFromImage(
      displaySize, aSample->mOffset, pts, duration, image, aSample->mKeyframe,
      timecode);
  if (!video) {
    return MediaResult(NS_ERROR_DOM_MEDIA_DECODE_ERR,
                       RESULT_DETAIL("VideoData::CreateFromImage failed"));
  }

  mPerformanceRecorder.Record(
      aSample->mTimecode.ToMicroseconds(), [&](DecodeStage& aStage) {
        aStage.SetResolution(codedSize.width, codedSize.height);
#ifdef XP_WIN
        aStage.SetImageFormat(DecodeStage::D3D11_SURFACE);
#elif defined(MOZ_WIDGET_GTK)
        aStage.SetImageFormat(DecodeStage::VAAPI_SURFACE);
#endif
        aStage.SetColorDepth(colorDepth);
        aStage.SetYUVColorSpace(yuvColorSpace);
        aStage.SetColorRange(colorRange);
        aStage.SetStartTimeAndEndTime(pts.ToMicroseconds(),
                                      video->GetEndTime().ToMicroseconds());
      });

  aOutVideoData = std::move(video);
  return NS_OK;
}

RefPtr<MediaDataDecoder::DecodePromise> RustZeroCopyMediaDataDecoder::Drain() {
  RefPtr<RustZeroCopyMediaDataDecoder> self = this;
  return InvokeAsync(mTaskQueue, __func__, [self]() {
    AUTO_PROFILER_LABEL("RustZeroCopyMediaDataDecoder::Drain", MEDIA_PLAYBACK);
    return DecodePromise::CreateAndResolve(DecodedData(), __func__);
  });
}

RefPtr<MediaDataDecoder::FlushPromise> RustZeroCopyMediaDataDecoder::Flush() {
  RefPtr<RustZeroCopyMediaDataDecoder> self = this;
  return InvokeAsync(mTaskQueue, __func__, [self]() {
    if (self->mSession) {
      vdec_ffi::rust_vdec_session_reset(self->mSession);
    }
    return FlushPromise::CreateAndResolve(true, __func__);
  });
}

RefPtr<ShutdownPromise> RustZeroCopyMediaDataDecoder::Shutdown() {
  RefPtr<RustZeroCopyMediaDataDecoder> self = this;
  return InvokeAsync(mTaskQueue, __func__, [self]() {
    self->mIsShutdown = true;
    if (self->mSession) {
      vdec_ffi::rust_vdec_session_destroy(self->mSession);
      self->mSession = nullptr;
    }
#ifdef XP_WIN
    self->mWriteFence = nullptr;
    self->mD3D11Device = nullptr;
#endif
    self->mImageAllocator = nullptr;
    self->mImageContainer = nullptr;
    return self->mTaskQueue->BeginShutdown();
  });
}

}  // namespace mozilla
