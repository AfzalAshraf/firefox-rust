/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#ifndef RUST_ZERO_COPY_DECODER_MODULE_H_
#define RUST_ZERO_COPY_DECODER_MODULE_H_

#include "PlatformDecoderModule.h"
#include "mozilla/Maybe.h"
#include "mozilla/Mutex.h"
#include "mozilla/media/zero_copy_vdec_ffi.h"

namespace mozilla {

class RustZeroCopyDecoderModule final : public PlatformDecoderModule {
 public:
  static already_AddRefed<PlatformDecoderModule> Create();

  nsresult Startup() override;

  const char* Name() const override { return "RustZeroCopyDecoderModule"; }

  media::DecodeSupportSet SupportsMimeType(
      const nsACString& aMimeType,
      DecoderDoctorDiagnostics* aDiagnostics) const override;

  media::DecodeSupportSet Supports(
      const SupportDecoderParams& aParams,
      DecoderDoctorDiagnostics* aDiagnostics) const override;

  RefPtr<CreateDecoderPromise> AsyncCreateDecoder(
      const CreateDecoderParams& aParams) override;

 protected:
  bool SupportsColorDepth(
      gfx::ColorDepth aColorDepth,
      DecoderDoctorDiagnostics* aDiagnostics) const override;

 private:
  RustZeroCopyDecoderModule() = default;
  ~RustZeroCopyDecoderModule() override = default;

  static Maybe<media::vdec_ffi::RustVdecCodec> GetCodec(
      const nsACString& aMimeType);
  static size_t GetResolutionBucket(int32_t aWidth, int32_t aHeight);
  bool ProbeHardwareSupport(media::vdec_ffi::RustVdecCodec aCodec,
                            gfx::ColorDepth aColorDepth, int32_t aWidth,
                            int32_t aHeight) const;

  mutable Mutex mProbeMutex{"RustZeroCopyDecoderModule"};
  // Cache indexed by [codec][depth][resolutionBucket: 0=<=1080p, 1=<=4K, 2=<=8K].
  mutable Maybe<bool> mSupportCache[2][2][3] MOZ_GUARDED_BY(mProbeMutex);
};

}  // namespace mozilla

#endif  // RUST_ZERO_COPY_DECODER_MODULE_H_
