/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};
use parking_lot::RwLock;

use crate::parser::{
    match_abp_pattern, parse_line, CosmeticRule, NetworkRule, ParsedRule, PatternKind,
    RemoveParamRule, ResourceMask, ThirdPartyFilter,
};
use crate::query_strip::QueryStripper;
use crate::rules::{DEFAULT_GENERAL_RULES, DEFAULT_YOUTUBE_RULES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockVerdict {
    Allow,
    Block { is_youtube_ad: bool },
}

pub struct ParsedUrl<'a> {
    pub full_lower: String,
    pub host: &'a str,
    pub host_lower: String,
    pub after_host: &'a str,
    pub is_http_or_https: bool,
}

/// Zero-regex, allocation-light HTTP(S) URL splitter.
pub fn parse_http_url(url: &str) -> Option<ParsedUrl<'_>> {
    let bytes = url.as_bytes();
    let scheme_end = memchr::memmem::find(bytes, b"://")?;
    let scheme = &url[..scheme_end];
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let after_scheme = &url[scheme_end + 3..];
    let auth_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..auth_end];
    let after_host = &after_scheme[auth_end..];

    // Strip userinfo (`user:pass@`) if present.
    let host_port = match memchr::memrchr(b'@', authority.as_bytes()) {
        Some(at) => &authority[at + 1..],
        None => authority,
    };

    let host = if host_port.starts_with('[') {
        match memchr::memchr(b']', host_port.as_bytes()) {
            Some(end_bracket) => &host_port[..=end_bracket],
            None => return None,
        }
    } else {
        match memchr::memchr(b':', host_port.as_bytes()) {
            Some(colon) => &host_port[..colon],
            None => host_port,
        }
    };

    if host.is_empty() {
        return None;
    }

    Some(ParsedUrl {
        full_lower: url.to_ascii_lowercase(),
        host,
        host_lower: host.trim_end_matches('.').to_ascii_lowercase(),
        after_host,
        is_http_or_https: true,
    })
}

#[inline]
pub fn is_local_or_loopback_host(host_lower: &str) -> bool {
    host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower == "127.0.0.1"
        || host_lower == "[::1]"
        || host_lower == "::1"
        || host_lower == "0.0.0.0"
}

#[inline]
pub fn host_matches_domain(host_lower: &str, domain_lower: &str) -> bool {
    if host_lower == domain_lower {
        return true;
    }
    host_lower.len() > domain_lower.len()
        && host_lower.ends_with(domain_lower)
        && host_lower.as_bytes()[host_lower.len() - domain_lower.len() - 1] == b'.'
}

struct CompiledNetworkSet {
    /// Pure `||domain^` rules keyed by lowercase domain string.
    domain_map: HashMap<String, Vec<NetworkRule>>,
    /// `||domain/path` rules keyed by lowercase domain string.
    domain_path_map: HashMap<String, Vec<NetworkRule>>,
    /// General and left-anchored rules with >=3-char literal hint indexed via Aho-Corasick.
    indexed_rules: Vec<NetworkRule>,
    ac_matcher: Option<AhoCorasick>,
    ac_pattern_to_rule: Vec<usize>,
    /// Short/wildcard rules without a >=3-char literal hint.
    fallback_rules: Vec<NetworkRule>,
}

impl CompiledNetworkSet {
    fn compile(rules: Vec<NetworkRule>) -> Self {
        let mut domain_map: HashMap<String, Vec<NetworkRule>> = HashMap::new();
        let mut domain_path_map: HashMap<String, Vec<NetworkRule>> = HashMap::new();
        let mut indexed_rules = Vec::new();
        let mut ac_literals = Vec::new();
        let mut ac_pattern_to_rule = Vec::new();
        let mut fallback_rules = Vec::new();

        for rule in rules {
            match &rule.pattern {
                PatternKind::PureDomain(dom) => {
                    domain_map.entry(dom.clone()).or_default().push(rule);
                }
                PatternKind::DomainWithPath { domain, .. } => {
                    domain_path_map.entry(domain.clone()).or_default().push(rule);
                }
                PatternKind::LeftAnchored(_) | PatternKind::General(_) => {
                    if rule.literal_hint.len() >= 3 {
                        let rule_idx = indexed_rules.len();
                        ac_literals.push(rule.literal_hint.clone());
                        ac_pattern_to_rule.push(rule_idx);
                        indexed_rules.push(rule);
                    } else {
                        fallback_rules.push(rule);
                    }
                }
            }
        }

        let ac_matcher = if !ac_literals.is_empty() {
            AhoCorasickBuilder::new()
                .ascii_case_insensitive(false)
                .match_kind(MatchKind::Standard)
                .build(&ac_literals)
                .ok()
        } else {
            None
        };

        Self {
            domain_map,
            domain_path_map,
            indexed_rules,
            ac_matcher,
            ac_pattern_to_rule,
            fallback_rules,
        }
    }

    fn rule_matches(
        rule: &NetworkRule,
        parsed: &ParsedUrl<'_>,
        source_host_lower: &str,
        is_third_party: bool,
        res_mask: ResourceMask,
        block_youtube_ads: bool,
    ) -> bool {
        if rule.is_youtube_rule && !block_youtube_ads && !rule.is_exception {
            return false;
        }
        if !rule.resource_mask.contains(res_mask) {
            return false;
        }
        match rule.third_party {
            ThirdPartyFilter::Any => {}
            ThirdPartyFilter::ThirdPartyOnly => {
                if !is_third_party {
                    return false;
                }
            }
            ThirdPartyFilter::FirstPartyOnly => {
                if is_third_party {
                    return false;
                }
            }
        }
        if !rule.excluded_domains.is_empty()
            && !source_host_lower.is_empty()
            && rule
                .excluded_domains
                .iter()
                .any(|d| host_matches_domain(source_host_lower, d))
        {
            return false;
        }
        if !rule.included_domains.is_empty() {
            if source_host_lower.is_empty()
                || !rule
                    .included_domains
                    .iter()
                    .any(|d| host_matches_domain(source_host_lower, d))
            {
                return false;
            }
        }

        match &rule.pattern {
            PatternKind::PureDomain(dom) => host_matches_domain(&parsed.host_lower, dom),
            PatternKind::DomainWithPath { domain, rest_pattern } => {
                if !host_matches_domain(&parsed.host_lower, domain) {
                    return false;
                }
                if rest_pattern.is_empty() {
                    return true;
                }
                let after_lower = parsed.after_host.to_ascii_lowercase();
                let anchored = rest_pattern.starts_with('/') || rest_pattern.starts_with('?');
                match_abp_pattern(rest_pattern, &after_lower, anchored)
            }
            PatternKind::LeftAnchored(pat) => match_abp_pattern(pat, &parsed.full_lower, true),
            PatternKind::General(pat) => match_abp_pattern(pat, &parsed.full_lower, false),
        }
    }

    fn find_match(
        &self,
        parsed: &ParsedUrl<'_>,
        source_host_lower: &str,
        is_third_party: bool,
        res_mask: ResourceMask,
        block_youtube_ads: bool,
    ) -> Option<&NetworkRule> {
        // Walk host domain labels from full host up to TLD+1 / root labels.
        let h = parsed.host_lower.as_str();
        let mut offset = 0usize;
        loop {
            let suffix = &h[offset..];
            if let Some(rules) = self.domain_map.get(suffix) {
                for r in rules {
                    if Self::rule_matches(
                        r,
                        parsed,
                        source_host_lower,
                        is_third_party,
                        res_mask,
                        block_youtube_ads,
                    ) {
                        return Some(r);
                    }
                }
            }
            if let Some(rules) = self.domain_path_map.get(suffix) {
                for r in rules {
                    if Self::rule_matches(
                        r,
                        parsed,
                        source_host_lower,
                        is_third_party,
                        res_mask,
                        block_youtube_ads,
                    ) {
                        return Some(r);
                    }
                }
            }
            match memchr::memchr(b'.', suffix.as_bytes()) {
                Some(dot) => offset += dot + 1,
                None => break,
            }
        }

        if let Some(ref ac) = self.ac_matcher {
            for m in ac.find_overlapping_iter(&parsed.full_lower) {
                let rule_idx = self.ac_pattern_to_rule[m.pattern().as_usize()];
                let r = &self.indexed_rules[rule_idx];
                if Self::rule_matches(
                    r,
                    parsed,
                    source_host_lower,
                    is_third_party,
                    res_mask,
                    block_youtube_ads,
                ) {
                    return Some(r);
                }
            }
        }

        for r in &self.fallback_rules {
            if Self::rule_matches(
                r,
                parsed,
                source_host_lower,
                is_third_party,
                res_mask,
                block_youtube_ads,
            ) {
                return Some(r);
            }
        }

        None
    }
}

pub struct ShieldsEngine {
    important_blocks: CompiledNetworkSet,
    exceptions: CompiledNetworkSet,
    normal_blocks: CompiledNetworkSet,
    cosmetic_rules: Vec<CosmeticRule>,
    query_stripper: QueryStripper,
    disabled_sites: HashSet<String>,
    requests_checked: AtomicU64,
    requests_blocked: AtomicU64,
    youtube_ads_blocked: AtomicU64,
    query_params_stripped: AtomicU64,
}

impl ShieldsEngine {
    pub fn from_rules(extra_rules: Option<&str>, include_defaults: bool) -> Self {
        let mut important_blocks = Vec::new();
        let mut exceptions = Vec::new();
        let mut normal_blocks = Vec::new();
        let mut cosmetic_rules = Vec::new();
        let mut removeparam_rules: Vec<RemoveParamRule> = Vec::new();

        let mut ingest = |text: &str, is_youtube: bool| {
            for line in text.lines() {
                let Some(parsed) = parse_line(line, is_youtube) else {
                    continue;
                };
                match parsed {
                    ParsedRule::Network(r) => {
                        if r.is_exception {
                            exceptions.push(r);
                        } else if r.is_important {
                            important_blocks.push(r);
                        } else {
                            normal_blocks.push(r);
                        }
                    }
                    ParsedRule::Cosmetic(c) => cosmetic_rules.push(c),
                    ParsedRule::RemoveParam(rp) => removeparam_rules.push(rp),
                }
            }
        };

        if include_defaults {
            ingest(DEFAULT_YOUTUBE_RULES, true);
            ingest(DEFAULT_GENERAL_RULES, false);
        }
        if let Some(custom) = extra_rules {
            ingest(custom, false);
        }

        Self {
            important_blocks: CompiledNetworkSet::compile(important_blocks),
            exceptions: CompiledNetworkSet::compile(exceptions),
            normal_blocks: CompiledNetworkSet::compile(normal_blocks),
            cosmetic_rules,
            query_stripper: QueryStripper::new(removeparam_rules),
            disabled_sites: HashSet::new(),
            requests_checked: AtomicU64::new(0),
            requests_blocked: AtomicU64::new(0),
            youtube_ads_blocked: AtomicU64::new(0),
            query_params_stripped: AtomicU64::new(0),
        }
    }

    pub fn set_site_disabled(&mut self, host: &str, disabled: bool) {
        let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if h.is_empty() {
            return;
        }
        if disabled {
            self.disabled_sites.insert(h);
        } else {
            self.disabled_sites.remove(&h);
        }
    }

    pub fn is_site_disabled(&self, host: &str) -> bool {
        let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if h.is_empty() {
            return false;
        }
        self.disabled_sites
            .iter()
            .any(|d| host_matches_domain(&h, d))
    }

    pub fn evaluate_request(
        &self,
        url: &str,
        source_url: &str,
        is_third_party: bool,
        res_mask: ResourceMask,
        block_youtube_ads: bool,
    ) -> BlockVerdict {
        self.requests_checked.fetch_add(1, Ordering::Relaxed);

        let Some(parsed) = parse_http_url(url) else {
            return BlockVerdict::Allow;
        };
        if !parsed.is_http_or_https || is_local_or_loopback_host(&parsed.host_lower) {
            return BlockVerdict::Allow;
        }

        let source_host_lower = parse_http_url(source_url)
            .map(|p| p.host_lower)
            .unwrap_or_else(|| source_url.trim().trim_end_matches('.').to_ascii_lowercase());

        if !source_host_lower.is_empty() && self.is_site_disabled(&source_host_lower) {
            return BlockVerdict::Allow;
        }
        if self.is_site_disabled(&parsed.host_lower) {
            return BlockVerdict::Allow;
        }

        // 1. Check `$important` exceptions first (safeguards e.g. googlevideo.com/videoplayback).
        if let Some(exc) = self.exceptions.find_match(
            &parsed,
            &source_host_lower,
            is_third_party,
            res_mask,
            block_youtube_ads,
        ) {
            if exc.is_important {
                return BlockVerdict::Allow;
            }
            // Non-important exception only yields to `$important` block rules.
            if let Some(imp) = self.important_blocks.find_match(
                &parsed,
                &source_host_lower,
                is_third_party,
                res_mask,
                block_youtube_ads,
            ) {
                self.requests_blocked.fetch_add(1, Ordering::Relaxed);
                if imp.is_youtube_rule {
                    self.youtube_ads_blocked.fetch_add(1, Ordering::Relaxed);
                }
                return BlockVerdict::Block {
                    is_youtube_ad: imp.is_youtube_rule,
                };
            }
            return BlockVerdict::Allow;
        }

        // 2. Check `$important` blocks.
        if let Some(imp) = self.important_blocks.find_match(
            &parsed,
            &source_host_lower,
            is_third_party,
            res_mask,
            block_youtube_ads,
        ) {
            self.requests_blocked.fetch_add(1, Ordering::Relaxed);
            if imp.is_youtube_rule {
                self.youtube_ads_blocked.fetch_add(1, Ordering::Relaxed);
            }
            return BlockVerdict::Block {
                is_youtube_ad: imp.is_youtube_rule,
            };
        }

        // 3. Check standard block rules.
        if let Some(blk) = self.normal_blocks.find_match(
            &parsed,
            &source_host_lower,
            is_third_party,
            res_mask,
            block_youtube_ads,
        ) {
            self.requests_blocked.fetch_add(1, Ordering::Relaxed);
            if blk.is_youtube_rule {
                self.youtube_ads_blocked.fetch_add(1, Ordering::Relaxed);
            }
            return BlockVerdict::Block {
                is_youtube_ad: blk.is_youtube_rule,
            };
        }

        BlockVerdict::Allow
    }

    pub fn strip_tracking_params(&self, url: &str) -> (Option<String>, u32) {
        let Some(parsed) = parse_http_url(url) else {
            return (None, 0);
        };
        if is_local_or_loopback_host(&parsed.host_lower) || self.is_site_disabled(&parsed.host_lower)
        {
            return (None, 0);
        }
        let (stripped, count) = self.query_stripper.strip_url(url, &parsed.host_lower);
        if count > 0 {
            self.query_params_stripped
                .fetch_add(count as u64, Ordering::Relaxed);
        }
        (stripped, count)
    }

    pub fn cosmetic_css_for_host(&self, host: &str) -> String {
        let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if h.is_empty() || self.is_site_disabled(&h) {
            return String::new();
        }
        let mut excepted: HashSet<&str> = HashSet::new();
        for rule in &self.cosmetic_rules {
            if !rule.is_exception {
                continue;
            }
            if rule.excluded_domains.iter().any(|d| host_matches_domain(&h, d)) {
                continue;
            }
            if rule.included_domains.is_empty()
                || rule.included_domains.iter().any(|d| host_matches_domain(&h, d))
            {
                excepted.insert(rule.selector.as_str());
            }
        }

        let mut selectors: Vec<&str> = Vec::new();
        for rule in &self.cosmetic_rules {
            if rule.is_exception || excepted.contains(rule.selector.as_str()) {
                continue;
            }
            if rule.excluded_domains.iter().any(|d| host_matches_domain(&h, d)) {
                continue;
            }
            if rule.included_domains.is_empty()
                || rule.included_domains.iter().any(|d| host_matches_domain(&h, d))
            {
                selectors.push(rule.selector.as_str());
            }
        }
        if selectors.is_empty() {
            return String::new();
        }
        let mut css = selectors.join(",\n");
        css.push_str(" {\n  display: none !important;\n}\n");
        css
    }

    pub fn stats(&self) -> (u64, u64, u64, u64) {
        (
            self.requests_checked.load(Ordering::Relaxed),
            self.requests_blocked.load(Ordering::Relaxed),
            self.youtube_ads_blocked.load(Ordering::Relaxed),
            self.query_params_stripped.load(Ordering::Relaxed),
        )
    }
}

static GLOBAL_ENGINE: OnceLock<RwLock<ShieldsEngine>> = OnceLock::new();

pub fn global_engine() -> &'static RwLock<ShieldsEngine> {
    GLOBAL_ENGINE.get_or_init(|| RwLock::new(ShieldsEngine::from_rules(None, true)))
}
