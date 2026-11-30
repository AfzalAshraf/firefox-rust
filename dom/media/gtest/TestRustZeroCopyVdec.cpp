/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#include "MediaInfo.h"
#include "PDMFactorySupport.h"
#include "PlatformDecoderModule.h"
#include "RustZeroCopyDecoderModule.h"
#include "VideoUtils.h"
#include "gtest/gtest.h"
#include "mozilla/Preferences.h"
#include "mozilla/ScopeExit.h"
#include "mozilla/gfx/Types.h"
#include "mozilla/media/zero_copy_vdec_ffi.h"

using namespace mozilla;

namespace vdec_ffi = mozilla::media::vdec_ffi;

namespace {

VideoInfo MakeVideoInfo(const char* aMimeType, int32_t aWidth = 1280,
                        int32_t aHeight = 720) {
  VideoInfo info(aWidth, aHeight);
  info.mMimeType = nsCString(aMimeType);
  info.mImage = gfx::IntSize(aWidth, aHeight);
  return info;
}

}  // namespace

TEST(RustZeroCopyVdec, PrefInvalidatesPDMFactorySupport)
{
  PDMFactorySupport::Invalidate();
  RefPtr<PDMFactorySupport> before = PDMFactorySupport::Instance();
  ASSERT_TRUE(before);

  const bool orig =
      Preferences::GetBool("media.rust-zero-copy-vdec.enabled", true);
  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", !orig);
  auto restore = MakeScopeExit([orig]() {
    Preferences::SetBool("media.rust-zero-copy-vdec.enabled", orig);
  });

  RefPtr<PDMFactorySupport> after = PDMFactorySupport::Instance();
  EXPECT_TRUE(after);
  EXPECT_NE(before.get(), after.get());
}

TEST(RustZeroCopyVdec, SupportsFiltersUnsupportedInputs)
{
  RefPtr<PlatformDecoderModule> pdm = RustZeroCopyDecoderModule::Create();
  ASSERT_TRUE(pdm);
  ASSERT_EQ(pdm->Startup(), NS_OK);

  const bool origPref =
      Preferences::GetBool("media.rust-zero-copy-vdec.enabled", true);
  const bool origAv1 = Preferences::GetBool("media.av1.enabled", true);
  auto restore = MakeScopeExit([origPref, origAv1]() {
    Preferences::SetBool("media.rust-zero-copy-vdec.enabled", origPref);
    Preferences::SetBool("media.av1.enabled", origAv1);
  });

  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", false);
  EXPECT_TRUE(pdm->SupportsMimeType("video/vp9"_ns, nullptr).isEmpty());
  EXPECT_TRUE(pdm->SupportsMimeType("video/av1"_ns, nullptr).isEmpty());

  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", true);
  Preferences::SetBool("media.av1.enabled", true);

  EXPECT_TRUE(pdm->SupportsMimeType("video/avc"_ns, nullptr).isEmpty());
  EXPECT_TRUE(pdm->SupportsMimeType("audio/opus"_ns, nullptr).isEmpty());

  AudioInfo audio;
  audio.mMimeType = "audio/mp4a-latm"_ns;
  EXPECT_TRUE(pdm->Supports(SupportDecoderParams(audio), nullptr).isEmpty());

  VideoInfo alphaVp9 = MakeVideoInfo("video/vp9");
  alphaVp9.SetAlpha(true);
  EXPECT_TRUE(pdm->Supports(SupportDecoderParams(alphaVp9), nullptr).isEmpty());

  VideoInfo bit12Av1 = MakeVideoInfo("video/av1");
  bit12Av1.mColorDepth = gfx::ColorDepth::COLOR_12;
  EXPECT_TRUE(pdm->Supports(SupportDecoderParams(bit12Av1), nullptr).isEmpty());

  VideoInfo bit10Av1 = MakeVideoInfo("video/av1");
  bit10Av1.mColorDepth = gfx::ColorDepth::COLOR_10;
  EXPECT_TRUE(
      pdm->Supports(
             SupportDecoderParams(
                 bit10Av1,
                 SupportDecoderParams::OptionSet(
                     SupportDecoderParams::Option::Output8BitPerChannel)),
             nullptr)
          .isEmpty());

  VideoInfo vp9 = MakeVideoInfo("video/vp9");
  EXPECT_TRUE(pdm->Supports(
                     SupportDecoderParams(
                         vp9, SupportDecoderParams::OptionSet(
                                  SupportDecoderParams::Option::LowLatency)),
                     nullptr)
                  .isEmpty());

  VideoInfo av1 = MakeVideoInfo("video/av1");
  EXPECT_TRUE(
      pdm->Supports(
             SupportDecoderParams(
                 av1,
                 SupportDecoderParams::OptionSet(
                     SupportDecoderParams::Option::HardwareDecoderNotAllowed)),
             nullptr)
          .isEmpty());

  Preferences::SetBool("media.av1.enabled", false);
  EXPECT_TRUE(pdm->Supports(SupportDecoderParams(av1), nullptr).isEmpty());
}

TEST(RustZeroCopyVdec, FFIBoundaryNullSafety)
{
  const bool origPref =
      Preferences::GetBool("media.rust-zero-copy-vdec.enabled", true);
  auto restore = MakeScopeExit([origPref]() {
    Preferences::SetBool("media.rust-zero-copy-vdec.enabled", origPref);
  });

  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", false);
  EXPECT_FALSE(vdec_ffi::rust_vdec_is_enabled());

  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", true);
  EXPECT_TRUE(vdec_ffi::rust_vdec_is_enabled());

  vdec_ffi::RustVdecSession* session = nullptr;
  EXPECT_EQ(vdec_ffi::rust_vdec_session_create(nullptr, &session),
            vdec_ffi::RustVdecStatus::InvalidData);
  EXPECT_EQ(session, nullptr);

  vdec_ffi::RustVdecConfig badCfg = {};
  badCfg.codec = vdec_ffi::RustVdecCodec::Vp9;
  badCfg.width = 0;
  badCfg.height = 720;
  badCfg.color_depth = vdec_ffi::RustVdecColorDepth::Bit8;
  badCfg.drm_fd = -1;
  EXPECT_NE(vdec_ffi::rust_vdec_session_create(&badCfg, &session),
            vdec_ffi::RustVdecStatus::Ok);
  EXPECT_EQ(session, nullptr);

  vdec_ffi::rust_vdec_session_reset(nullptr);
  vdec_ffi::rust_vdec_session_destroy(nullptr);
  EXPECT_EQ(vdec_ffi::rust_vdec_frame_clone(nullptr), nullptr);
  vdec_ffi::rust_vdec_frame_release(nullptr);
  vdec_ffi::rust_vdec_attach_dmabuf_refcount(nullptr, 1);

  EXPECT_FALSE(vdec_ffi::rust_vdec_probe_support_for_size(
      vdec_ffi::RustVdecCodec::Vp9, vdec_ffi::RustVdecColorDepth::Bit8, 0, 720,
      -1, nullptr));
  EXPECT_FALSE(vdec_ffi::rust_vdec_probe_support_for_size(
      vdec_ffi::RustVdecCodec::Av1, vdec_ffi::RustVdecColorDepth::Bit10, 20000,
      10800, -1, nullptr));

  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", false);
  EXPECT_FALSE(vdec_ffi::rust_vdec_probe_support_for_size(
      vdec_ffi::RustVdecCodec::Vp9, vdec_ffi::RustVdecColorDepth::Bit8, 7680,
      4320, -1, nullptr));
}

TEST(RustZeroCopyVdec, SupportsEnforces8KMaxBounds)
{
  RefPtr<PlatformDecoderModule> pdm = RustZeroCopyDecoderModule::Create();
  ASSERT_TRUE(pdm);
  ASSERT_EQ(pdm->Startup(), NS_OK);

  const bool origPref =
      Preferences::GetBool("media.rust-zero-copy-vdec.enabled", true);
  auto restore = MakeScopeExit([origPref]() {
    Preferences::SetBool("media.rust-zero-copy-vdec.enabled", origPref);
  });
  Preferences::SetBool("media.rust-zero-copy-vdec.enabled", true);

  // Exceeds VideoLimits.h MAX_VIDEO_WIDTH / MAX_VIDEO_HEIGHT (8192x4608).
  VideoInfo over8k = MakeVideoInfo("video/vp9", 9000, 5000);
  EXPECT_TRUE(pdm->Supports(SupportDecoderParams(over8k), nullptr).isEmpty());

  VideoInfo over8kAv1 = MakeVideoInfo("video/av1", 9000, 5000);
  EXPECT_TRUE(
      pdm->Supports(SupportDecoderParams(over8kAv1), nullptr).isEmpty());
}
