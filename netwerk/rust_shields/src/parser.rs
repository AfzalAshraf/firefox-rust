/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceMask(pub u32);

impl ResourceMask {
    pub const OTHER: Self = Self(1 << 0);
    pub const SCRIPT: Self = Self(1 << 1);
    pub const IMAGE: Self = Self(1 << 2);
    pub const STYLESHEET: Self = Self(1 << 3);
    pub const XHR: Self = Self(1 << 4);
    pub const SUBDOCUMENT: Self = Self(1 << 5);
    pub const DOCUMENT: Self = Self(1 << 6);
    pub const MEDIA: Self = Self(1 << 7);
    pub const FONT: Self = Self(1 << 8);
    pub const PING: Self = Self(1 << 9);
    pub const WEBSOCKET: Self = Self(1 << 10);
    pub const ALL: Self = Self((1 << 11) - 1);

    #[inline]
    pub fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThirdPartyFilter {
    Any,
    ThirdPartyOnly,
    FirstPartyOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternKind {
    /// `||host.tld^` (domain anchor with no extra path after `^`, matches `host.tld` and subdomains)
    PureDomain(String),
    /// `||host.tld/path...` (domain anchor with trailing path/pattern)
    DomainWithPath {
        domain: String,
        rest_pattern: String,
    },
    /// `|prefix...`
    LeftAnchored(String),
    /// General substring/wildcard pattern
    General(String),
}

#[derive(Clone, Debug)]
pub struct NetworkRule {
    pub is_exception: bool,
    pub is_important: bool,
    pub is_youtube_rule: bool,
    pub pattern: PatternKind,
    pub literal_hint: String,
    pub third_party: ThirdPartyFilter,
    pub resource_mask: ResourceMask,
    pub included_domains: Vec<String>,
    pub excluded_domains: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CosmeticRule {
    pub is_exception: bool,
    pub selector: String,
    pub included_domains: Vec<String>,
    pub excluded_domains: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct RemoveParamRule {
    pub param: String,
    pub included_domains: Vec<String>,
    pub excluded_domains: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum ParsedRule {
    Network(NetworkRule),
    Cosmetic(CosmeticRule),
    RemoveParam(RemoveParamRule),
}

fn is_separator_or_end(byte: Option<u8>) -> bool {
    match byte {
        None => true,
        Some(b) => !matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'%'),
    }
}

/// Extract the longest alphanumeric/dot/slash literal token suitable for Aho-Corasick pre-filtering.
fn extract_literal_hint(pattern: &str) -> String {
    let mut best = "";
    let mut cur_start: Option<usize> = None;
    for (idx, b) in pattern.bytes().enumerate() {
        if b == b'*' || b == b'^' {
            if let Some(start) = cur_start.take() {
                let cand = &pattern[start..idx];
                if cand.len() > best.len() {
                    best = cand;
                }
            }
        } else if cur_start.is_none() {
            cur_start = Some(idx);
        }
    }
    if let Some(start) = cur_start {
        let cand = &pattern[start..];
        if cand.len() > best.len() {
            best = cand;
        }
    }
    best.to_ascii_lowercase()
}

fn parse_domain_list(spec: &str, included: &mut Vec<String>, excluded: &mut Vec<String>) {
    for raw in spec.split('|') {
        let d = raw.trim().to_ascii_lowercase();
        if d.is_empty() {
            continue;
        }
        if let Some(exc) = d.strip_prefix('~') {
            if !exc.is_empty() {
                excluded.push(exc.to_string());
            }
        } else {
            included.push(d);
        }
    }
}

fn parse_resource_option(opt: &str) -> Option<(bool, ResourceMask)> {
    let (negated, name) = if let Some(rest) = opt.strip_prefix('~') {
        (true, rest)
    } else {
        (false, opt)
    };
    let mask = match name {
        "script" => ResourceMask::SCRIPT,
        "image" => ResourceMask::IMAGE,
        "stylesheet" | "css" => ResourceMask::STYLESHEET,
        "xmlhttprequest" | "xhr" => ResourceMask::XHR,
        "subdocument" | "frame" => ResourceMask::SUBDOCUMENT,
        "document" | "doc" => ResourceMask::DOCUMENT,
        "media" => ResourceMask::MEDIA,
        "font" => ResourceMask::FONT,
        "ping" | "beacon" => ResourceMask::PING,
        "websocket" => ResourceMask::WEBSOCKET,
        "other" => ResourceMask::OTHER,
        _ => return None,
    };
    Some((negated, mask))
}

/// Find the unescaped `$` separating pattern and options in a network rule.
fn split_options(rule: &str) -> (&str, Option<&str>) {
    // Only split at the last `$` if what follows looks like valid option syntax (no `/`).
    if let Some(pos) = rule.rfind('$') {
        let opts = &rule[pos + 1..];
        if !opts.is_empty() && !opts.contains('/') {
            return (&rule[..pos], Some(opts));
        }
    }
    (rule, None)
}

pub fn parse_line(raw_line: &str, is_youtube_rule: bool) -> Option<ParsedRule> {
    let line = raw_line.trim();
    if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
        return None;
    }

    // Cosmetic exception: `domains#@#selector`
    if let Some(pos) = line.find("#@#") {
        let domains = line[..pos].trim();
        let selector = line[pos + 3..].trim();
        if selector.is_empty() {
            return None;
        }
        let mut inc = Vec::new();
        let mut exc = Vec::new();
        if !domains.is_empty() {
            for d in domains.split(',') {
                let dt = d.trim().to_ascii_lowercase();
                if let Some(e) = dt.strip_prefix('~') {
                    if !e.is_empty() {
                        exc.push(e.to_string());
                    }
                } else if !dt.is_empty() {
                    inc.push(dt);
                }
            }
        }
        return Some(ParsedRule::Cosmetic(CosmeticRule {
            is_exception: true,
            selector: selector.to_string(),
            included_domains: inc,
            excluded_domains: exc,
        }));
    }

    // Cosmetic hide: `[domains]##selector`
    if let Some(pos) = line.find("##") {
        // Ignore scriptlets (`##+js(...)`) or procedural rules (`:has-text`) for CSS injection safety.
        let selector = line[pos + 2..].trim();
        if selector.is_empty() || selector.starts_with("+js(") || selector.contains(":has-text(") {
            return None;
        }
        let domains = line[..pos].trim();
        let mut inc = Vec::new();
        let mut exc = Vec::new();
        if !domains.is_empty() {
            for d in domains.split(',') {
                let dt = d.trim().to_ascii_lowercase();
                if let Some(e) = dt.strip_prefix('~') {
                    if !e.is_empty() {
                        exc.push(e.to_string());
                    }
                } else if !dt.is_empty() {
                    inc.push(dt);
                }
            }
        }
        return Some(ParsedRule::Cosmetic(CosmeticRule {
            is_exception: false,
            selector: selector.to_string(),
            included_domains: inc,
            excluded_domains: exc,
        }));
    }

    // Network rule (possibly `@@` exception)
    let (is_exception, body) = if let Some(rest) = line.strip_prefix("@@") {
        (true, rest)
    } else {
        (false, line)
    };

    let (pat_raw, opts_opt) = split_options(body);
    let mut third_party = ThirdPartyFilter::Any;
    let mut is_important = false;
    let mut positive_mask = 0u32;
    let mut negative_mask = 0u32;
    let mut included_domains = Vec::new();
    let mut excluded_domains = Vec::new();
    let mut remove_param: Option<String> = None;

    if let Some(opts_str) = opts_opt {
        for raw_opt in opts_str.split(',') {
            let opt = raw_opt.trim();
            if opt.is_empty() {
                continue;
            }
            let lower = opt.to_ascii_lowercase();
            if lower == "third-party" || lower == "3p" {
                third_party = ThirdPartyFilter::ThirdPartyOnly;
            } else if lower == "~third-party" || lower == "first-party" || lower == "1p" {
                third_party = ThirdPartyFilter::FirstPartyOnly;
            } else if lower == "important" {
                is_important = true;
            } else if let Some(doms) = lower.strip_prefix("domain=") {
                parse_domain_list(doms, &mut included_domains, &mut excluded_domains);
            } else if let Some(param) = opt.strip_prefix("removeparam=").or_else(|| opt.strip_prefix("REMOVEPARAM=")) {
                let trimmed = param.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('/') {
                    remove_param = Some(trimmed.to_string());
                }
            } else if let Some((neg, mask)) = parse_resource_option(&lower) {
                if neg {
                    negative_mask |= mask.0;
                } else {
                    positive_mask |= mask.0;
                }
            }
        }
    }

    if let Some(param) = remove_param {
        return Some(ParsedRule::RemoveParam(RemoveParamRule {
            param,
            included_domains,
            excluded_domains,
        }));
    }

    let resource_mask = if positive_mask != 0 {
        ResourceMask(positive_mask & !negative_mask)
    } else {
        ResourceMask(ResourceMask::ALL.0 & !negative_mask)
    };
    if resource_mask.0 == 0 {
        return None;
    }

    let pat_lower = pat_raw.trim().to_ascii_lowercase();
    if pat_lower.is_empty() {
        return None;
    }

    let (pattern, literal_hint) = if let Some(anchored) = pat_lower.strip_prefix("||") {
        // Check if this is a pure domain rule (`||example.com^` or `||example.com`)
        let clean = anchored.strip_suffix('^').unwrap_or(anchored);
        if !clean.is_empty()
            && !clean.contains('/')
            && !clean.contains('*')
            && !clean.contains('^')
            && !clean.contains('?')
            && !clean.contains(':')
        {
            (PatternKind::PureDomain(clean.to_string()), clean.to_string())
        } else {
            // Split host portion from path/pattern portion at first `/`, `?`, `^`, or `*`.
            let split_at = anchored
                .find(['/', '?', '^', '*'])
                .unwrap_or(anchored.len());
            let dom = &anchored[..split_at];
            let rest = &anchored[split_at..];
            if !dom.is_empty() && !dom.contains('*') && !dom.contains('^') {
                // Consume leading `^` on rest if rule was `||domain.tld^path`
                let rest_pattern = rest.strip_prefix('^').unwrap_or(rest).to_string();
                let hint = if rest_pattern.len() > dom.len() {
                    extract_literal_hint(&rest_pattern)
                } else {
                    dom.to_string()
                };
                (
                    PatternKind::DomainWithPath {
                        domain: dom.to_string(),
                        rest_pattern,
                    },
                    hint,
                )
            } else {
                let hint = extract_literal_hint(anchored);
                (PatternKind::General(anchored.to_string()), hint)
            }
        }
    } else if let Some(left) = pat_lower.strip_prefix('|') {
        let hint = extract_literal_hint(left);
        (PatternKind::LeftAnchored(left.to_string()), hint)
    } else {
        let hint = extract_literal_hint(&pat_lower);
        (PatternKind::General(pat_lower), hint)
    };

    Some(ParsedRule::Network(NetworkRule {
        is_exception,
        is_important,
        is_youtube_rule,
        pattern,
        literal_hint,
        third_party,
        resource_mask,
        included_domains,
        excluded_domains,
    }))
}

/// Match an ABP wildcard/separator pattern (`*` and `^`) against `text` at any position.
pub fn match_abp_pattern(pattern: &str, text: &str, anchored_start: bool) -> bool {
    let pat = pattern.trim_end_matches('*');
    if pat.is_empty() {
        return true;
    }
    if anchored_start {
        return match_abp_here(pat, text);
    }
    if !pat.contains('*') && !pat.contains('^') {
        return memchr::memmem::find(text.as_bytes(), pat.as_bytes()).is_some();
    }
    let first_seg = pat.split(['*', '^']).next().unwrap_or("");
    if first_seg.is_empty() {
        for (idx, _) in text.char_indices() {
            if match_abp_here(pat, &text[idx..]) {
                return true;
            }
        }
        return match_abp_here(pat, "");
    }
    let mut start = 0usize;
    let hay = text.as_bytes();
    let needle = first_seg.as_bytes();
    while start <= hay.len() {
        let Some(rel) = memchr::memmem::find(&hay[start..], needle) else {
            break;
        };
        let pos = start + rel;
        if match_abp_here(pat, &text[pos..]) {
            return true;
        }
        start = pos + 1;
    }
    false
}

fn match_abp_here(pattern: &str, text: &str) -> bool {
    let p = pattern.as_bytes();
    let t = text.as_bytes();
    let mut pi = 0usize;
    let mut ti = 0usize;
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while pi < p.len() {
        match p[pi] {
            b'*' => {
                while pi < p.len() && p[pi] == b'*' {
                    pi += 1;
                }
                if pi == p.len() {
                    return true;
                }
                star_pi = Some(pi);
                star_ti = ti;
            }
            b'^' => {
                if is_separator_or_end(t.get(ti).copied()) {
                    if ti < t.len() {
                        ti += 1;
                    }
                    pi += 1;
                } else if let Some(sp) = star_pi {
                    star_ti += 1;
                    if star_ti > t.len() {
                        return false;
                    }
                    ti = star_ti;
                    pi = sp;
                } else {
                    return false;
                }
            }
            c => {
                if ti < t.len() && t[ti].eq_ignore_ascii_case(&c) {
                    pi += 1;
                    ti += 1;
                } else if let Some(sp) = star_pi {
                    star_ti += 1;
                    if star_ti > t.len() {
                        return false;
                    }
                    ti = star_ti;
                    pi = sp;
                } else {
                    return false;
                }
            }
        }
    }
    true
}
