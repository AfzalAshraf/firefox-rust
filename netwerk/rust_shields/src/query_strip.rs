/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::HashSet;

use crate::parser::RemoveParamRule;

/// Default privacy-preserving query parameters removed from cross-site navigations & redirects.
const DEFAULT_GLOBAL_TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "utm_name",
    "utm_reader",
    "utm_viz_id",
    "utm_pubreferrer",
    "utm_swu",
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "msclkid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "oly_enc_id",
    "oly_anon_id",
    "__s",
    "rb_clickid",
    "wickedid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "s_cid",
];

/// Host-specific share/tracking query parameters.
/// Note: `si` on YouTube is a share-tracking token; video playback params (`v`, `t`, `list`, `index`)
/// are strictly preserved.
const YOUTUBE_TRACKING_PARAMS: &[&str] = &["si", "pp"];

#[derive(Clone, Debug)]
pub struct QueryStripper {
    global_params: HashSet<String>,
    custom_rules: Vec<RemoveParamRule>,
}

impl QueryStripper {
    pub fn new(custom_rules: Vec<RemoveParamRule>) -> Self {
        let mut global_params = HashSet::with_capacity(DEFAULT_GLOBAL_TRACKING_PARAMS.len());
        for &p in DEFAULT_GLOBAL_TRACKING_PARAMS {
            global_params.insert(p.to_string());
        }
        Self {
            global_params,
            custom_rules,
        }
    }

    #[inline]
    fn host_matches_domain(host: &str, domain: &str) -> bool {
        if host == domain {
            return true;
        }
        host.len() > domain.len()
            && host.ends_with(domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
    }

    fn should_strip_param(&self, host: &str, name_lower: &str) -> bool {
        if self.global_params.contains(name_lower) {
            return true;
        }
        if (Self::host_matches_domain(host, "youtube.com")
            || Self::host_matches_domain(host, "youtu.be"))
            && YOUTUBE_TRACKING_PARAMS.contains(&name_lower)
        {
            return true;
        }
        for rule in &self.custom_rules {
            if !rule.param.eq_ignore_ascii_case(name_lower) {
                continue;
            }
            if rule
                .excluded_domains
                .iter()
                .any(|d| Self::host_matches_domain(host, d))
            {
                continue;
            }
            if rule.included_domains.is_empty()
                || rule
                    .included_domains
                    .iter()
                    .any(|d| Self::host_matches_domain(host, d))
            {
                return true;
            }
        }
        false
    }

    /// Strips tracking query parameters from `url_str`.
    /// Returns `(Some(stripped_url), stripped_count)` if any parameters were removed,
    /// or `(None, 0)` when the URL is unchanged.
    pub fn strip_url(&self, url_str: &str, host_lower: &str) -> (Option<String>, u32) {
        let Some(q_idx) = memchr::memchr(b'?', url_str.as_bytes()) else {
            return (None, 0);
        };
        let prefix = &url_str[..q_idx];
        let after_q = &url_str[q_idx + 1..];
        let (query, fragment) = match memchr::memchr(b'#', after_q.as_bytes()) {
            Some(f_idx) => (&after_q[..f_idx], Some(&after_q[f_idx..])),
            None => (after_q, None),
        };
        if query.is_empty() {
            return (None, 0);
        }

        let mut kept: Vec<&str> = Vec::new();
        let mut stripped_count = 0u32;

        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let name = match memchr::memchr(b'=', pair.as_bytes()) {
                Some(eq) => &pair[..eq],
                None => pair,
            };
            let name_lower = name.to_ascii_lowercase();
            if self.should_strip_param(host_lower, &name_lower) {
                stripped_count += 1;
            } else {
                kept.push(pair);
            }
        }

        if stripped_count == 0 {
            return (None, 0);
        }

        let mut out = String::with_capacity(url_str.len());
        out.push_str(prefix);
        if !kept.is_empty() {
            out.push('?');
            for (i, item) in kept.iter().enumerate() {
                if i > 0 {
                    out.push('&');
                }
                out.push_str(item);
            }
        }
        if let Some(frag) = fragment {
            out.push_str(frag);
        }
        (Some(out), stripped_count)
    }
}
