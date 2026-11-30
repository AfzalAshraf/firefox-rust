/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

/// Default open-source (MPL-2.0) Brave-Shields-style filter ruleset.
/// Covers major ad networks, trackers, analytics, fingerprinting beacons,
/// cryptominers, tracking query parameters, and YouTube ad/telemetry endpoints
/// while explicitly safeguarding 4K/8K media playback streams.
pub const DEFAULT_GENERAL_RULES: &str = r#"
! === Core Ad Networks & Trackers ===
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||adservice.google.com^
||pagead2.googlesyndication.com^
||tpc.googlesyndication.com^
||google-analytics.com^
||ssl.google-analytics.com^
||googletagmanager.com^
||googletagservices.com^
||analytics.google.com^
||adnxs.com^
||adsrvr.org^
||amazon-adsystem.com^
||criteo.com^
||criteo.net^
||outbrain.com^
||taboola.com^
||pubmatic.com^
||rubiconproject.com^
||openx.net^
||casalemedia.com^
||scorecardresearch.com^
||quantserve.com^
||demdex.net^
||omtrdc.net^
||2o7.net^
||krxd.net^
||bluekai.com^
||mathtag.com^
||moatads.com^
||adsafeprotected.com^
||doubleverify.com^
||bidswitch.net^
||indexww.com^
||smartadserver.com^
||sharethrough.com^
||teads.tv^
||zemanta.com^
||media.net^
||adform.net^
||adroll.com^
||rlcdn.com^
||tapad.com^
||liadm.com^
||liveintent.com^
||bounceexchange.com^
||yieldmo.com^
||spotxchange.com^
||springserve.com^
||innovid.com^
||flashtalking.com^
||serving-sys.com^
||sizmek.com^

! === Telemetry, Session Replay & Fingerprinting Beacons ===
||hotjar.com^$third-party
||static.hotjar.com^
||fullstory.com^$third-party
||mouseflow.com^$third-party
||crazyegg.com^$third-party
||mixpanel.com^$third-party
||api.mixpanel.com^
||amplitude.com^$third-party
||api.amplitude.com^
||api2.amplitude.com^
||segment.io^$third-party
||api.segment.io^
||cdn.segment.com^
||heapanalytics.com^$third-party
||clarity.ms^$third-party
||mc.yandex.ru^
||connect.facebook.net/signals/$third-party
||facebook.com/tr/$third-party
||pixel.facebook.com^
||analytics.twitter.com^
||ads-twitter.com^
||analytics.tiktok.com^
||ads.linkedin.com^
||px.ads.linkedin.com^
||bat.bing.com^
||ad.mail.ru^
||sentry.io/api/$third-party
||bugsnag.com^$third-party
||nr-data.net^$third-party
||newrelic.com^$third-party
||chartbeat.com^$third-party
||parsely.com^$third-party
||fingerprintjs.com^$third-party
||fpjs.io^$third-party

! === Cryptominers ===
||coinhive.com^
||coin-hive.com^
||authedmine.com^
||cryptoloot.pro^
||crypto-loot.com^
||jsecoin.com^
||minero.cc^
||webminepool.com^
||ppoi.org^

! === Generic Ad / Tracking Paths (3rd-party / XHR / Script / Image) ===
/pagead/js/adsbygoogle.js$script
/pagead/conversion/$third-party
/pixel.gif?$image,third-party
/beacon.js$script,third-party
/collect?v=$ping,image,xmlhttprequest,third-party

! === Generic Cosmetic Rules ===
##.adsbygoogle
##ins.adsbygoogle
##[id^="google_ads_iframe"]
##.sponsored-post
##.ad-container
"#;

/// YouTube-specific ad, tracking, and cosmetic blocking rules.
/// Explicitly preserves video playback streams (`googlevideo.com/videoplayback`)
/// and player/metadata endpoints required for smooth 4K/8K playback.
pub const DEFAULT_YOUTUBE_RULES: &str = r#"
! === Safeguard YouTube 4K/8K Media & Player API ===
@@||googlevideo.com/videoplayback$important
@@||youtube.com/youtubei/v1/player$important
@@||youtube.com/s/player/$important
@@||i.ytimg.com/vi/$important

! === Block YouTube Ad & Telemetry Endpoints ===
||youtube.com/pagead/$important
||youtube.com/api/stats/ads$important
||youtube.com/ptracking$important
||youtube.com/get_midroll_info$important
||youtube.com/youtubei/v1/log_event
||youtube.com/youtubei/v1/ad_break
||googlevideo.com/ptracking$important
||googlevideo.com/pagead/$important
||youtube.com/error_204?*$ping,image,xmlhttprequest
||youtube.com/csi_204$ping,image,xmlhttprequest
||youtube-nocookie.com/pagead/$important
||youtube-nocookie.com/api/stats/ads$important

! === YouTube Cosmetic Ad & Promo Hiding ===
youtube.com##ytd-ad-slot-renderer
youtube.com##ytd-in-feed-ad-layout-renderer
youtube.com##ytd-display-ad-renderer
youtube.com##ytd-promoted-sparkles-web-renderer
youtube.com##ytd-promoted-video-renderer
youtube.com##ytd-banner-promo-renderer
youtube.com##ytd-statement-banner-renderer
youtube.com##ytd-mealbar-promo-renderer
youtube.com##ytd-companion-slot-renderer
youtube.com###player-ads
youtube.com###masthead-ad
youtube.com##.ytp-ad-module
youtube.com##.ytp-ad-overlay-container
youtube.com##.ytp-ad-player-overlay
youtube.com##.ytp-ad-progress-list
youtube.com##.ytp-suggested-action
m.youtube.com##ytm-promoted-sparkles-web-renderer
m.youtube.com##ytm-companion-ad-renderer
"#;
