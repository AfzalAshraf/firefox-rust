/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#ifndef RUST_ZERO_COPY_MEDIA_DATA_DECODER_H_
#define RUST_ZERO_COPY_MEDIA_DATA_DECODER_H_

#include "PlatformDecoderModule.h"
#include "mozilla/RefPtr.h"
#include "mozilla/TaskQueue.h"
#include "mozilla/media/zero_copy_vdec_ffi.h"

#ifdef XP_WIN
struct ID3D11Device;
namespace mozilla::layers {
class FenceD3D11;
}
#endif

namespace mozilla {

class RustZeroCopyMediaDataDecoder final : public MediaDataDecoder {
 public:
  NS_INLINE_DECL_THREADSAFE_REFCOUNTING(RustZeroCopyMediaDataDecoder, final)

  RustZeroCopyMediaDataDecoder(const CreateDecoderParams& aParams,
                               media::vdec_ffi::RustVdecCodec aCodec);

  RefPtr<PlatformDecoderModule::CreateDecoderPromise> InitSession();

  RefPtr<InitPromise> Init() override;
  RefPtr<DecodePromise> Decode(MediaRawData* aSample) override;
  RefPtr<DecodePromise> Drain() override;
  RefPtr<FlushPromise> Flush() override;
  RefPtr<ShutdownPromise> Shutdown() override;

  bool IsHardwareAccelerated(nsACString& aFailureReason) const override {
    return true;
  }

  nsCString GetDescriptionName() const override {
    return "rust zero-copy video decoder"_ns;
  }

  nsCString GetCodecName() const override;

 private:
  ~RustZeroCopyMediaDataDecoder() override;

  RefPtr<DecodePromise> ProcessDecode(MediaRawData* aSample);
  MediaResult CreateVideoData(const media::vdec_ffi::RustVdecFrame* aFrame,
                              const MediaRawData* aSample,
                              RefPtr<VideoData>& aOutVideoData);

  const VideoInfo mInfo;
  const media::vdec_ffi::RustVdecCodec mCodec;
  RefPtr<layers::KnowsCompositor> mImageAllocator;
  RefPtr<layers::ImageContainer> mImageContainer;
  RefPtr<TaskQueue> mTaskQueue;

  media::vdec_ffi::RustVdecSession* mSession = nullptr;
  bool mIsShutdown = false;
  PerformanceRecorderMulti<DecodeStage> mPerformanceRecorder;

#ifdef XP_WIN
  RefPtr<ID3D11Device> mD3D11Device;
  RefPtr<layers::FenceD3D11> mWriteFence;
#endif
};

}  // namespace mozilla

#endif  // RUST_ZERO_COPY_MEDIA_DATA_DECODER_H_
