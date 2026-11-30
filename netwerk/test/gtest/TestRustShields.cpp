/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#include "gtest/gtest.h"
#include "mozilla/Preferences.h"
#include "mozilla/StaticPrefs_privacy.h"
#include "mozilla/net/rust_shields_ffi.h"
#include "nsString.h"

using namespace mozilla;
using namespace mozilla::net::shields_ffi;

namespace {

class AutoResetRustShields {
 public:
  AutoResetRustShields()
      : mPrevEnabled(Preferences::GetBool("privacy.rust-shields.enabled", true)),
        mPrevYt(Preferences::GetBool("privacy.rust-shields.block-youtube-ads",
                                     true)),
        mPrevStrip(Preferences::GetBool(
            "privacy.rust-shields.strip-query-params", true)) {
    Preferences::SetBool("privacy.rust-shields.enabled", true);
    Preferences::SetBool("privacy.rust-shields.block-youtube-ads", true);
    Preferences::SetBool("privacy.rust-shields.strip-query-params", true);
    rust_shields_reset_default_rules();
  }

  ~AutoResetRustShields() {
    rust_shields_reset_default_rules();
    Preferences::SetBool("privacy.rust-shields.enabled", mPrevEnabled);
    Preferences::SetBool("privacy.rust-shields.block-youtube-ads", mPrevYt);
    Preferences::SetBool("privacy.rust-shields.strip-query-params", mPrevStrip);
  }

 private:
  bool mPrevEnabled;
  bool mPrevYt;
  bool mPrevStrip;
};

RustShieldsDecision CheckBlock(const char* aUrl, const char* aSource,
                               bool aThirdParty,
                               RustShieldsResourceType aType) {
  return rust_shields_should_block(
      reinterpret_cast<const uint8_t*>(aUrl), strlen(aUrl),
      aSource ? reinterpret_cast<const uint8_t*>(aSource) : nullptr,
      aSource ? strlen(aSource) : 0, aThirdParty, aType);
}

}  // namespace

TEST(RustShields, BlocksTrackersAndPreservesLegitRequests)
{
  AutoResetRustShields guard;

  EXPECT_EQ(
      CheckBlock("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                 "https://example.com/", true, RustShieldsResourceType::Script),
      RustShieldsDecision::Block);

  EXPECT_EQ(
      CheckBlock("https://www.google-analytics.com/analytics.js",
                 "https://example.com/", true, RustShieldsResourceType::Script),
      RustShieldsDecision::Block);

  EXPECT_EQ(
      CheckBlock("https://example.com/static/app.js",
                 "https://example.com/", false, RustShieldsResourceType::Script),
      RustShieldsDecision::Allow);

  // Never block localhost or non-HTTP(S) schemes.
  EXPECT_EQ(
      CheckBlock("http://localhost:8080/pagead/js/adsbygoogle.js",
                 "http://localhost:8080/", false, RustShieldsResourceType::Script),
      RustShieldsDecision::Allow);
  EXPECT_EQ(
      CheckBlock("data:text/javascript,console.log(1)",
                 "https://example.com/", false, RustShieldsResourceType::Script),
      RustShieldsDecision::Allow);
}

TEST(RustShields, BlocksYouTubeAdsWhilePreserving8KMediaStreams)
{
  AutoResetRustShields guard;

  // YouTube ad/telemetry endpoints MUST be blocked.
  EXPECT_EQ(
      CheckBlock("https://www.youtube.com/pagead/adview?ai=1",
                 "https://www.youtube.com/watch?v=test8k", false,
                 RustShieldsResourceType::XmlHttpRequest),
      RustShieldsDecision::BlockYouTubeAd);
  EXPECT_EQ(
      CheckBlock("https://www.youtube.com/api/stats/ads?adformat=1",
                 "https://www.youtube.com/watch?v=test8k", false,
                 RustShieldsResourceType::Ping),
      RustShieldsDecision::BlockYouTubeAd);
  EXPECT_EQ(
      CheckBlock("https://www.youtube.com/get_midroll_info?v=test8k",
                 "https://www.youtube.com/watch?v=test8k", false,
                 RustShieldsResourceType::XmlHttpRequest),
      RustShieldsDecision::BlockYouTubeAd);

  // YouTube 8K playback media and player API MUST remain unblocked.
  EXPECT_EQ(
      CheckBlock("https://rr1---sn-4g5e6nsz.googlevideo.com/videoplayback?itag=337&mime=video%2Fwebm",
                 "https://www.youtube.com/watch?v=test8k", true,
                 RustShieldsResourceType::Media),
      RustShieldsDecision::Allow);
  EXPECT_EQ(
      CheckBlock("https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
                 "https://www.youtube.com/watch?v=test8k", false,
                 RustShieldsResourceType::XmlHttpRequest),
      RustShieldsDecision::Allow);
}

TEST(RustShields, QueryStrippingAndCosmeticsAndSiteToggle)
{
  AutoResetRustShields guard;

  const char* dirty =
      "https://www.youtube.com/watch?v=aqz-KE-bpKQ&si=tracking123&utm_source=x&t=42s#t=42";
  uint32_t count = 0;
  char* stripped = rust_shields_strip_query_params(
      reinterpret_cast<const uint8_t*>(dirty), strlen(dirty), &count);
  ASSERT_NE(stripped, nullptr);
  EXPECT_EQ(count, 2u);
  EXPECT_STREQ(stripped, "https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=42s#t=42");
  rust_shields_free_string(stripped);

  // Cosmetic CSS for YouTube contains ad container rules.
  const char* ytHost = "www.youtube.com";
  char* css = rust_shields_cosmetic_css(
      reinterpret_cast<const uint8_t*>(ytHost), strlen(ytHost));
  ASSERT_NE(css, nullptr);
  EXPECT_NE(strstr(css, "ytd-ad-slot-renderer"), nullptr);
  EXPECT_NE(strstr(css, ".ytp-ad-module"), nullptr);
  rust_shields_free_string(css);

  // Per-site disable bypasses blocking, stripping, and cosmetics.
  const char* site = "example.com";
  rust_shields_set_site_disabled(reinterpret_cast<const uint8_t*>(site),
                                 strlen(site), true);
  EXPECT_TRUE(rust_shields_is_site_disabled(
      reinterpret_cast<const uint8_t*>(site), strlen(site)));
  EXPECT_EQ(
      CheckBlock("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                 "https://example.com/", true, RustShieldsResourceType::Script),
      RustShieldsDecision::Allow);

  // Custom rules with @@ exception and $domain= option.
  const char* custom =
      "||tracker.test^$third-party,script\n"
      "@@||safe.tracker.test^$script\n";
  EXPECT_TRUE(rust_shields_load_rules(
      reinterpret_cast<const uint8_t*>(custom), strlen(custom), false));
  EXPECT_EQ(CheckBlock("https://cdn.tracker.test/t.js", "https://news.test/",
                       true, RustShieldsResourceType::Script),
            RustShieldsDecision::Block);
  EXPECT_EQ(CheckBlock("https://safe.tracker.test/ok.js", "https://news.test/",
                       true, RustShieldsResourceType::Script),
            RustShieldsDecision::Allow);

  RustShieldsStats stats = {};
  rust_shields_get_stats(&stats);
  EXPECT_GT(stats.requests_checked, 0u);
  EXPECT_GT(stats.requests_blocked, 0u);
}
