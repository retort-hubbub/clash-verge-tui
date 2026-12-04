//! Pure offline + live-snapshot rule evaluation engine for Mihomo routing rules.
//!
//! Used by both `cvt rules test` and the TUI Rules screen (`[t] Test`) to explain
//! which rule matches a target domain/URL/IP and trace the resulting outbound chain.

use std::collections::BTreeMap;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use super::rule::{Rule, split_top_level};

const MAX_NESTING_DEPTH: usize = 16;
const MAX_SHADOWED_MATCHES: usize = 20;

/// Parsed target query parameters used to test rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleQuery {
    /// Original user-supplied target string.
    pub raw_target: String,
    /// Normalized target hostname/domain (lowercase, no trailing dot), if any.
    pub domain: Option<String>,
    /// Literal target IP address when the target itself was an IP.
    pub ip: Option<IpAddr>,
    /// DNS-resolved IPs for [`Self::domain`], skipped by `no-resolve` rules.
    pub resolved_ips: Vec<IpAddr>,
    /// Destination port extracted from URL/`host:port` or supplied via CLI flag.
    pub dst_port: Option<u16>,
    /// Source IP address supplied for `SRC-IP-CIDR` testing.
    pub src_ip: Option<IpAddr>,
    /// Source port supplied for `SRC-PORT` testing.
    pub src_port: Option<u16>,
    /// Process name or path supplied for `PROCESS-NAME` / `PROCESS-PATH` testing.
    pub process: Option<String>,
    /// Transport network (`"tcp"` or `"udp"`), if supplied.
    pub network: Option<String>,
}

impl RuleQuery {
    /// Parse a target domain, URL, `host:port`, IPv4, or IPv6 address into a [`RuleQuery`].
    ///
    /// # Errors
    ///
    /// Returns a descriptive message when the input is empty or cannot be parsed as a
    /// valid domain, URL, host, or IP address.
    pub fn parse_target(target: &str) -> Result<Self, String> {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err("rule test target cannot be empty".to_owned());
        }

        let (scheme, remainder) = match trimmed.split_once("://") {
            Some((s, rest)) => (Some(s.to_ascii_lowercase()), rest),
            None => (None, trimmed),
        };

        let authority_raw = remainder
            .split(['/', '?', '#'])
            .next()
            .unwrap_or(remainder)
            .trim();
        let authority = authority_raw
            .rsplit_once('@')
            .map_or(authority_raw, |(_, host)| host);

        if authority.is_empty() {
            return Err(format!("target `{trimmed}` contains no host or IP"));
        }

        let default_port = match scheme.as_deref() {
            Some("https" | "wss") => Some(443),
            Some("http" | "ws") => Some(80),
            _ => None,
        };

        let (host_part, port) = split_host_port(authority)?;
        let dst_port = port.or(default_port);

        if let Ok(ip) = host_part.parse::<IpAddr>() {
            return Ok(Self {
                raw_target: trimmed.to_owned(),
                domain: None,
                ip: Some(ip),
                resolved_ips: Vec::new(),
                dst_port,
                src_ip: None,
                src_port: None,
                process: None,
                network: None,
            });
        }

        let domain = normalize_domain(host_part);
        if domain.is_empty() || domain.contains(char::is_whitespace) {
            return Err(format!("invalid domain or IP target `{trimmed}`"));
        }

        Ok(Self {
            raw_target: trimmed.to_owned(),
            domain: Some(domain),
            ip: None,
            resolved_ips: Vec::new(),
            dst_port,
            src_ip: None,
            src_port: None,
            process: None,
            network: None,
        })
    }
}

/// One candidate rule in priority order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleCandidate {
    /// Zero-based position in the effective rule list.
    pub index: usize,
    /// Full rule text as configured or reported by Mihomo.
    pub raw: String,
    /// Rule type (for example `DOMAIN-SUFFIX`, `RULE-SET`, `MATCH`).
    pub kind: String,
    /// Rule match expression / payload.
    pub payload: String,
    /// Target policy or proxy group name.
    pub policy: String,
    /// Whether the rule is currently disabled in Mihomo.
    pub disabled: bool,
    /// Origin of this rule snapshot (`"live"` or `"config"`).
    pub source: String,
}

impl RuleCandidate {
    /// Construct a [`RuleCandidate`] from a parsed config [`Rule`].
    #[must_use]
    pub fn from_rule(index: usize, rule: &Rule, source: &str, disabled: bool) -> Self {
        Self {
            index,
            raw: rule.to_string(),
            kind: rule.kind.clone(),
            payload: rule.payload.clone().unwrap_or_default(),
            policy: rule.policy.clone(),
            disabled,
            source: source.to_owned(),
        }
    }
}

/// Resolved or opaque contents of a named `RULE-SET` provider.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RuleSetData {
    /// Provider behavior (`"domain"`, `"ipcidr"`, or `"classical"`).
    pub behavior: String,
    /// Text entries loaded from the provider's file or payload.
    pub entries: Vec<String>,
    /// `true` when the provider is binary (`.mrs`) or could not be read locally.
    pub opaque: bool,
}

/// A rule that matched the query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleHit {
    /// Zero-based rule index.
    pub index: usize,
    /// Full rule text.
    pub raw: String,
    /// Rule type.
    pub kind: String,
    /// Rule payload.
    pub payload: String,
    /// Target policy/outbound group.
    pub policy: String,
    /// Whether the rule is disabled.
    pub disabled: bool,
    /// Human-readable explanation of why this rule matched.
    pub reason: String,
}

/// An earlier rule whose outcome depends on data unavailable locally (e.g. GeoIP/GeoSite/`.mrs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpaqueRule {
    /// Zero-based rule index.
    pub index: usize,
    /// Full rule text.
    pub raw: String,
    /// Rule type.
    pub kind: String,
    /// Rule payload.
    pub payload: String,
    /// Target policy/outbound group.
    pub policy: String,
    /// Why local evaluation cannot prove whether this rule matches.
    pub reason: String,
}

/// Complete explanation produced by [`evaluate_rules`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleMatchReport {
    /// Evaluated target query.
    pub query: RuleQuery,
    /// First active (enabled) deterministic match, if any.
    pub matched: Option<RuleHit>,
    /// Resolved outbound selection chain starting at `matched.policy`.
    pub outbound_chain: Vec<String>,
    /// Active rules after `matched` that would also match this target.
    pub shadowed_matches: Vec<RuleHit>,
    /// Disabled rules that match this target.
    pub disabled_matches: Vec<RuleHit>,
    /// Earlier `GEOIP` / `GEOSITE` / binary `RULE-SET` rules before the first active match.
    pub opaque_before_match: Vec<OpaqueRule>,
    /// Total number of rules scanned.
    pub total_rules: usize,
    /// DNS IPs used during evaluation.
    pub dns_resolved: Vec<IpAddr>,
    /// Supplementary evaluation notes (for example offline fallback notices).
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    Matched(String),
    NoMatch,
    Opaque(String),
}

/// Evaluate `query` against `rules` in priority order using `rule_sets`.
#[must_use]
pub fn evaluate_rules(
    query: &RuleQuery,
    rules: &[RuleCandidate],
    rule_sets: &BTreeMap<String, RuleSetData>,
) -> RuleMatchReport {
    let mut matched: Option<RuleHit> = None;
    let mut shadowed_matches = Vec::new();
    let mut disabled_matches = Vec::new();
    let mut opaque_before_match = Vec::new();

    for rule in rules {
        let no_resolve = candidate_has_no_resolve(rule);
        match eval_expr(query, &rule.kind, &rule.payload, no_resolve, rule_sets, 0) {
            Outcome::Matched(reason) => {
                let hit = RuleHit {
                    index: rule.index,
                    raw: rule.raw.clone(),
                    kind: rule.kind.clone(),
                    payload: rule.payload.clone(),
                    policy: rule.policy.clone(),
                    disabled: rule.disabled,
                    reason,
                };
                if rule.disabled {
                    disabled_matches.push(hit);
                } else if matched.is_none() {
                    matched = Some(hit);
                } else if shadowed_matches.len() < MAX_SHADOWED_MATCHES {
                    shadowed_matches.push(hit);
                }
            }
            Outcome::Opaque(reason) => {
                if !rule.disabled && matched.is_none() {
                    opaque_before_match.push(OpaqueRule {
                        index: rule.index,
                        raw: rule.raw.clone(),
                        kind: rule.kind.clone(),
                        payload: rule.payload.clone(),
                        policy: rule.policy.clone(),
                        reason,
                    });
                }
            }
            Outcome::NoMatch => {}
        }
    }

    RuleMatchReport {
        query: query.clone(),
        matched,
        outbound_chain: Vec::new(),
        shadowed_matches,
        disabled_matches,
        opaque_before_match,
        total_rules: rules.len(),
        dns_resolved: query.resolved_ips.clone(),
        notes: Vec::new(),
    }
}

fn split_host_port(authority: &str) -> Result<(&str, Option<u16>), String> {
    if let Some(rest) = authority.strip_prefix('[') {
        let Some((inside, after)) = rest.split_once(']') else {
            return Err(format!("unclosed `[` in `{authority}`"));
        };
        if after.is_empty() {
            return Ok((inside, None));
        }
        let Some(port_str) = after.strip_prefix(':') else {
            return Err(format!(
                "unexpected trailing text `{after}` in `{authority}`"
            ));
        };
        let port = parse_port(port_str)?;
        return Ok((inside, Some(port)));
    }

    if authority.parse::<IpAddr>().is_ok() {
        return Ok((authority, None));
    }

    if let Some((host, port_str)) = authority.rsplit_once(':')
        && !host.contains(':')
        && !port_str.is_empty()
    {
        let port = parse_port(port_str)?;
        return Ok((host, Some(port)));
    }

    Ok((authority, None))
}

fn parse_port(text: &str) -> Result<u16, String> {
    let port: u16 = text
        .parse()
        .map_err(|_| format!("invalid TCP/UDP port `{text}`"))?;
    if port == 0 {
        return Err("port 0 is not valid".to_owned());
    }
    Ok(port)
}

fn normalize_domain(raw: &str) -> String {
    raw.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn candidate_has_no_resolve(rule: &RuleCandidate) -> bool {
    Rule::parse(&rule.raw).is_some_and(|parsed| parsed.no_resolve())
        || rule
            .payload
            .split(',')
            .any(|part| part.trim().eq_ignore_ascii_case("no-resolve"))
}

fn eval_expr(
    query: &RuleQuery,
    kind: &str,
    payload: &str,
    no_resolve: bool,
    rule_sets: &BTreeMap<String, RuleSetData>,
    depth: usize,
) -> Outcome {
    if depth > MAX_NESTING_DEPTH {
        return Outcome::Opaque("maximum nested rule depth exceeded".to_owned());
    }
    let kind_upper = kind.trim().to_ascii_uppercase();
    let payload_trimmed = payload.trim();

    match kind_upper.as_str() {
        "MATCH" => Outcome::Matched("catch-all MATCH rule".to_owned()),
        "DOMAIN" => match &query.domain {
            Some(dom) if *dom == normalize_domain(payload_trimmed) => {
                Outcome::Matched(format!("domain `{dom}` matches `{payload_trimmed}`"))
            }
            _ => Outcome::NoMatch,
        },
        "DOMAIN-SUFFIX" => match &query.domain {
            Some(dom) => {
                let suffix = normalize_domain(payload_trimmed)
                    .trim_start_matches('.')
                    .to_owned();
                if !suffix.is_empty() && (dom == &suffix || dom.ends_with(&format!(".{suffix}"))) {
                    Outcome::Matched(format!("domain `{dom}` matches suffix `{suffix}`"))
                } else {
                    Outcome::NoMatch
                }
            }
            None => Outcome::NoMatch,
        },
        "DOMAIN-KEYWORD" => match &query.domain {
            Some(dom) => {
                let kw = payload_trimmed.to_ascii_lowercase();
                if !kw.is_empty() && dom.contains(&kw) {
                    Outcome::Matched(format!("domain `{dom}` contains `{kw}`"))
                } else {
                    Outcome::NoMatch
                }
            }
            None => Outcome::NoMatch,
        },
        "DOMAIN-WILDCARD" => match &query.domain {
            Some(dom) if match_domain_wildcard(dom, payload_trimmed) => Outcome::Matched(format!(
                "domain `{dom}` matches wildcard `{payload_trimmed}`"
            )),
            _ => Outcome::NoMatch,
        },
        "DOMAIN-REGEX" => match (&query.domain, regex::Regex::new(payload_trimmed)) {
            (Some(dom), Ok(re)) if re.is_match(dom) => {
                Outcome::Matched(format!("domain `{dom}` matches regex `{payload_trimmed}`"))
            }
            _ => Outcome::NoMatch,
        },
        "IP-CIDR" | "IP-CIDR6" => eval_ip_cidr(query, payload_trimmed, no_resolve),
        "IP-SUFFIX" => eval_ip_suffix(query, payload_trimmed, no_resolve),
        "SRC-IP-CIDR" => match query.src_ip {
            Some(src) if ip_in_cidr(src, payload_trimmed) => {
                Outcome::Matched(format!("source IP `{src}` matches `{payload_trimmed}`"))
            }
            _ => Outcome::NoMatch,
        },
        "DST-PORT" => match query.dst_port {
            Some(port) if port_matches(port, payload_trimmed) => Outcome::Matched(format!(
                "destination port {port} matches `{payload_trimmed}`"
            )),
            _ => Outcome::NoMatch,
        },
        "SRC-PORT" => match query.src_port {
            Some(port) if port_matches(port, payload_trimmed) => {
                Outcome::Matched(format!("source port {port} matches `{payload_trimmed}`"))
            }
            _ => Outcome::NoMatch,
        },
        "PROCESS-NAME" => match &query.process {
            Some(proc_val) => {
                let name = proc_val
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(proc_val.as_str());
                if name.eq_ignore_ascii_case(payload_trimmed) {
                    Outcome::Matched(format!("process `{name}` matches `{payload_trimmed}`"))
                } else {
                    Outcome::NoMatch
                }
            }
            None => Outcome::NoMatch,
        },
        "PROCESS-PATH" => match &query.process {
            Some(proc_val) if proc_val.eq_ignore_ascii_case(payload_trimmed) => {
                Outcome::Matched(format!("process path `{proc_val}` matches"))
            }
            _ => Outcome::NoMatch,
        },
        "NETWORK" => match &query.network {
            Some(net) if net.eq_ignore_ascii_case(payload_trimmed) => {
                Outcome::Matched(format!("network `{net}` matches"))
            }
            _ => Outcome::NoMatch,
        },
        "RULE-SET" => eval_rule_set(query, payload_trimmed, no_resolve, rule_sets, depth),
        "AND" => eval_logical_and(query, payload_trimmed, rule_sets, depth + 1),
        "OR" => eval_logical_or(query, payload_trimmed, rule_sets, depth + 1),
        "NOT" => eval_logical_not(query, payload_trimmed, rule_sets, depth + 1),
        "GEOIP" | "SRC-GEOIP" | "GEOSITE" | "ASN" | "IP-ASN" => Outcome::Opaque(format!(
            "`{kind_upper},{payload_trimmed}` depends on Mihomo runtime Geo/ASN database"
        )),
        _ => Outcome::NoMatch,
    }
}

fn eval_ip_cidr(query: &RuleQuery, payload: &str, no_resolve: bool) -> Outcome {
    let cidr = payload.split(',').next().unwrap_or(payload).trim();
    if let Some(ip) = query.ip
        && ip_in_cidr(ip, cidr)
    {
        return Outcome::Matched(format!("IP `{ip}` matches CIDR `{cidr}`"));
    }
    if !no_resolve && query.ip.is_none() {
        for resolved in &query.resolved_ips {
            if ip_in_cidr(*resolved, cidr) {
                return Outcome::Matched(format!("resolved IP `{resolved}` matches CIDR `{cidr}`"));
            }
        }
    }
    Outcome::NoMatch
}

fn eval_ip_suffix(query: &RuleQuery, payload: &str, no_resolve: bool) -> Outcome {
    let spec = payload.split(',').next().unwrap_or(payload).trim();
    if let Some(ip) = query.ip
        && ip_in_suffix(ip, spec)
    {
        return Outcome::Matched(format!("IP `{ip}` matches suffix `{spec}`"));
    }
    if !no_resolve && query.ip.is_none() {
        for resolved in &query.resolved_ips {
            if ip_in_suffix(*resolved, spec) {
                return Outcome::Matched(format!(
                    "resolved IP `{resolved}` matches suffix `{spec}`"
                ));
            }
        }
    }
    Outcome::NoMatch
}

fn eval_rule_set(
    query: &RuleQuery,
    payload: &str,
    no_resolve: bool,
    rule_sets: &BTreeMap<String, RuleSetData>,
    depth: usize,
) -> Outcome {
    let name = payload.split(',').next().unwrap_or(payload).trim();
    let Some(set) = rule_sets.get(name) else {
        return Outcome::Opaque(format!(
            "rule-set `{name}` entries are unavailable for local inspection"
        ));
    };
    if set.opaque {
        return Outcome::Opaque(format!(
            "rule-set `{name}` uses binary `.mrs` or unreadable provider data"
        ));
    }
    match set.behavior.to_ascii_lowercase().as_str() {
        "domain" => {
            let Some(dom) = &query.domain else {
                return Outcome::NoMatch;
            };
            for entry in &set.entries {
                let trimmed = entry.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if match_domain_set_entry(dom, trimmed) {
                    return Outcome::Matched(format!(
                        "domain `{dom}` matched `{trimmed}` in rule-set `{name}`"
                    ));
                }
            }
            Outcome::NoMatch
        }
        "ipcidr" => {
            for entry in &set.entries {
                let trimmed = entry.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Outcome::Matched(_) = eval_ip_cidr(query, trimmed, no_resolve) {
                    return Outcome::Matched(format!(
                        "IP matched `{trimmed}` in rule-set `{name}`"
                    ));
                }
            }
            Outcome::NoMatch
        }
        _ => {
            for entry in &set.entries {
                let parts = split_top_level(entry);
                let Some(sub_kind) = parts.first() else {
                    continue;
                };
                let sub_payload = parts.get(1).map_or("", String::as_str);
                let sub_no_resolve = no_resolve
                    || parts
                        .iter()
                        .skip(2)
                        .any(|p| p.eq_ignore_ascii_case("no-resolve"));
                if let Outcome::Matched(reason) = eval_expr(
                    query,
                    sub_kind,
                    sub_payload,
                    sub_no_resolve,
                    rule_sets,
                    depth + 1,
                ) {
                    return Outcome::Matched(format!(
                        "rule-set `{name}` entry `{entry}`: {reason}"
                    ));
                }
            }
            Outcome::NoMatch
        }
    }
}

fn eval_logical_and(
    query: &RuleQuery,
    payload: &str,
    rule_sets: &BTreeMap<String, RuleSetData>,
    depth: usize,
) -> Outcome {
    let sub_rules = unwrap_sub_rules(payload);
    if sub_rules.is_empty() {
        return Outcome::NoMatch;
    }
    let mut reasons = Vec::new();
    let mut saw_opaque: Option<String> = None;
    for sub in sub_rules {
        let Some((sub_kind, sub_payload, sub_no_resolve)) = parse_logical_clause(&sub) else {
            return Outcome::NoMatch;
        };
        match eval_expr(
            query,
            &sub_kind,
            &sub_payload,
            sub_no_resolve,
            rule_sets,
            depth,
        ) {
            Outcome::Matched(reason) => reasons.push(reason),
            Outcome::NoMatch => return Outcome::NoMatch,
            Outcome::Opaque(reason) => {
                if saw_opaque.is_none() {
                    saw_opaque = Some(reason);
                }
            }
        }
    }
    if let Some(reason) = saw_opaque {
        return Outcome::Opaque(reason);
    }
    Outcome::Matched(format!("AND matched ({})", reasons.join("; ")))
}

fn eval_logical_or(
    query: &RuleQuery,
    payload: &str,
    rule_sets: &BTreeMap<String, RuleSetData>,
    depth: usize,
) -> Outcome {
    let sub_rules = unwrap_sub_rules(payload);
    let mut saw_opaque: Option<String> = None;
    for sub in sub_rules {
        let Some((sub_kind, sub_payload, sub_no_resolve)) = parse_logical_clause(&sub) else {
            continue;
        };
        match eval_expr(
            query,
            &sub_kind,
            &sub_payload,
            sub_no_resolve,
            rule_sets,
            depth,
        ) {
            Outcome::Matched(reason) => return Outcome::Matched(format!("OR matched: {reason}")),
            Outcome::Opaque(reason) => {
                if saw_opaque.is_none() {
                    saw_opaque = Some(reason);
                }
            }
            Outcome::NoMatch => {}
        }
    }
    saw_opaque.map_or(Outcome::NoMatch, Outcome::Opaque)
}

fn eval_logical_not(
    query: &RuleQuery,
    payload: &str,
    rule_sets: &BTreeMap<String, RuleSetData>,
    depth: usize,
) -> Outcome {
    let sub_rules = unwrap_sub_rules(payload);
    let Some(first) = sub_rules.first() else {
        return Outcome::NoMatch;
    };
    let Some((sub_kind, sub_payload, sub_no_resolve)) = parse_logical_clause(first) else {
        return Outcome::NoMatch;
    };
    match eval_expr(
        query,
        &sub_kind,
        &sub_payload,
        sub_no_resolve,
        rule_sets,
        depth,
    ) {
        Outcome::Matched(_) => Outcome::NoMatch,
        Outcome::NoMatch => Outcome::Matched(format!("NOT({first}) matched")),
        Outcome::Opaque(reason) => Outcome::Opaque(reason),
    }
}

fn unwrap_sub_rules(payload: &str) -> Vec<String> {
    let trimmed = payload.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(trimmed);
    split_top_level(inner)
}

fn parse_logical_clause(clause: &str) -> Option<(String, String, bool)> {
    let trimmed = clause.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(trimmed);
    let mut parts = split_top_level(inner);
    if parts.is_empty() {
        return None;
    }
    let kind = parts.remove(0);
    let no_resolve = parts
        .iter()
        .skip(1)
        .any(|p| p.eq_ignore_ascii_case("no-resolve"));
    let payload = if kind.eq_ignore_ascii_case("AND")
        || kind.eq_ignore_ascii_case("OR")
        || kind.eq_ignore_ascii_case("NOT")
    {
        parts.join(",")
    } else {
        parts.first().cloned().unwrap_or_default()
    };
    Some((kind, payload, no_resolve))
}

fn match_domain_set_entry(domain: &str, entry: &str) -> bool {
    let entry_norm = normalize_domain(entry);
    if entry_norm.is_empty() {
        return false;
    }
    if let Some(rest) = entry_norm.strip_prefix("+.") {
        return domain == rest || domain.ends_with(&format!(".{rest}"));
    }
    if let Some(rest) = entry_norm.strip_prefix('.') {
        return domain.ends_with(&format!(".{rest}"));
    }
    if entry_norm.contains('*') || entry_norm.contains('?') {
        return match_domain_wildcard(domain, &entry_norm);
    }
    domain == entry_norm
}

fn match_domain_wildcard(domain: &str, pattern: &str) -> bool {
    let pat = normalize_domain(pattern);
    if pat.is_empty() {
        return false;
    }
    if let Some(rest) = pat.strip_prefix("+.") {
        return domain == rest || domain.ends_with(&format!(".{rest}"));
    }
    let mut regex_src = String::from("^");
    for ch in pat.chars() {
        match ch {
            '*' => regex_src.push_str("[^.]*"),
            '?' => regex_src.push_str("[^.]"),
            other => {
                if "\\.+^$|()[]{}".contains(other) {
                    regex_src.push('\\');
                }
                regex_src.push(other);
            }
        }
    }
    regex_src.push('$');
    regex::Regex::new(&regex_src).is_ok_and(|re| re.is_match(domain))
}

fn ip_in_cidr(ip: IpAddr, cidr: &str) -> bool {
    let Some((net_str, prefix_str)) = cidr.trim().split_once('/') else {
        return false;
    };
    let Ok(prefix) = prefix_str.trim().parse::<u8>() else {
        return false;
    };
    match (ip, net_str.trim().parse::<IpAddr>()) {
        (IpAddr::V4(addr), Ok(IpAddr::V4(net))) if prefix <= 32 => ipv4_prefix_mask(prefix)
            .is_some_and(|mask| (u32::from(addr) & mask) == (u32::from(net) & mask)),
        (IpAddr::V6(addr), Ok(IpAddr::V6(net))) if prefix <= 128 => ipv6_prefix_mask(prefix)
            .is_some_and(|mask| (u128::from(addr) & mask) == (u128::from(net) & mask)),
        _ => false,
    }
}

fn ip_in_suffix(ip: IpAddr, spec: &str) -> bool {
    let Some((target_str, suffix_str)) = spec.trim().split_once('/') else {
        return false;
    };
    let Ok(suffix_bits) = suffix_str.trim().parse::<u8>() else {
        return false;
    };
    match (ip, target_str.trim().parse::<IpAddr>()) {
        (IpAddr::V4(addr), Ok(IpAddr::V4(target))) if suffix_bits <= 32 => {
            let mask = if suffix_bits == 0 {
                0
            } else if suffix_bits == 32 {
                u32::MAX
            } else {
                (1u32 << suffix_bits) - 1
            };
            (u32::from(addr) & mask) == (u32::from(target) & mask)
        }
        (IpAddr::V6(addr), Ok(IpAddr::V6(target))) if suffix_bits <= 128 => {
            let mask = if suffix_bits == 0 {
                0
            } else if suffix_bits == 128 {
                u128::MAX
            } else {
                (1u128 << suffix_bits) - 1
            };
            (u128::from(addr) & mask) == (u128::from(target) & mask)
        }
        _ => false,
    }
}

const fn ipv4_prefix_mask(prefix: u8) -> Option<u32> {
    if prefix > 32 {
        None
    } else if prefix == 0 {
        Some(0)
    } else {
        Some(u32::MAX << (32 - prefix))
    }
}

const fn ipv6_prefix_mask(prefix: u8) -> Option<u128> {
    if prefix > 128 {
        None
    } else if prefix == 0 {
        Some(0)
    } else {
        Some(u128::MAX << (128 - prefix))
    }
}

fn port_matches(port: u16, spec: &str) -> bool {
    spec.split(['/', ','])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .any(|part| {
            if let Some((start_s, end_s)) = part.split_once('-') {
                let Ok(start) = start_s.trim().parse::<u16>() else {
                    return false;
                };
                let Ok(end) = end_s.trim().parse::<u16>() else {
                    return false;
                };
                (start..=end).contains(&port)
            } else {
                part.parse::<u16>().is_ok_and(|single| single == port)
            }
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn rule(index: usize, raw: &str, disabled: bool) -> RuleCandidate {
        let parsed = Rule::parse(raw).unwrap();
        RuleCandidate::from_rule(index, &parsed, "config", disabled)
    }

    #[test]
    fn parses_domains_urls_host_port_and_ipv6_targets() {
        let dom = RuleQuery::parse_target("API.GitHub.COM.").unwrap();
        assert_eq!(dom.domain.as_deref(), Some("api.github.com"));
        assert_eq!(dom.ip, None);
        assert_eq!(dom.dst_port, None);

        let url = RuleQuery::parse_target("https://user@docs.rs:8443/crate?q=1#top").unwrap();
        assert_eq!(url.domain.as_deref(), Some("docs.rs"));
        assert_eq!(url.dst_port, Some(8443));

        let url_default = RuleQuery::parse_target("https://example.org/hello").unwrap();
        assert_eq!(url_default.domain.as_deref(), Some("example.org"));
        assert_eq!(url_default.dst_port, Some(443));

        let v4 = RuleQuery::parse_target("1.1.1.1:853").unwrap();
        assert_eq!(v4.ip, Some(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))));
        assert_eq!(v4.dst_port, Some(853));
        assert_eq!(v4.domain, None);

        let v6 = RuleQuery::parse_target("[2606:4700:4700::1111]:443").unwrap();
        assert_eq!(
            v6.ip,
            Some(IpAddr::V6(Ipv6Addr::new(
                0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111
            )))
        );
        assert_eq!(v6.dst_port, Some(443));

        let v6_bare = RuleQuery::parse_target("2001:db8::1").unwrap();
        assert_eq!(
            v6_bare.ip,
            Some(IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1)))
        );
    }

    #[test]
    fn evaluates_domain_port_ip_cidr_and_no_resolve_rules() {
        let mut query = RuleQuery::parse_target("https://sub.example.com/path").unwrap();
        query.resolved_ips = vec![IpAddr::V4(Ipv4Addr::new(10, 20, 0, 5))];

        let rules = vec![
            rule(0, "IP-CIDR,10.20.0.0/16,DIRECT,no-resolve", false),
            rule(1, "IP-CIDR,10.20.0.0/16,PROXY", false),
            rule(2, "DOMAIN-SUFFIX,example.com,FALLBACK", false),
            rule(3, "MATCH,FINAL", false),
        ];

        let report = evaluate_rules(&query, &rules, &BTreeMap::new());
        // Rule 0 has `no-resolve` so it must NOT match resolved_ips; rule 1 resolves DNS and hits!
        let matched = report.matched.unwrap();
        assert_eq!(matched.index, 1);
        assert_eq!(matched.policy, "PROXY");
        assert_eq!(report.shadowed_matches.len(), 2);
        assert_eq!(report.shadowed_matches[0].index, 2);
        assert_eq!(report.shadowed_matches[1].index, 3);
    }

    #[test]
    fn records_disabled_and_opaque_rules_before_match() {
        let query = RuleQuery::parse_target("api.openai.com:443").unwrap();
        let rules = vec![
            rule(0, "DOMAIN-KEYWORD,openai,DIRECT", true),
            rule(1, "GEOSITE,cn,DIRECT", false),
            rule(2, "GEOIP,CN,DIRECT,no-resolve", false),
            rule(
                3,
                "AND,((DOMAIN-SUFFIX,openai.com),(DST-PORT,443)),AI",
                false,
            ),
            rule(4, "MATCH,PROXY", false),
        ];

        let report = evaluate_rules(&query, &rules, &BTreeMap::new());
        assert_eq!(report.disabled_matches.len(), 1);
        assert_eq!(report.disabled_matches[0].index, 0);
        assert_eq!(report.opaque_before_match.len(), 2);
        assert_eq!(report.opaque_before_match[0].kind, "GEOSITE");
        assert_eq!(report.opaque_before_match[1].kind, "GEOIP");
        let matched = report.matched.unwrap();
        assert_eq!(matched.index, 3);
        assert_eq!(matched.policy, "AI");
    }

    #[test]
    fn evaluates_rule_sets_wildcard_and_logical_operators() {
        let mut query = RuleQuery::parse_target("cdn.media.example.net:8443").unwrap();
        query.process = Some("/usr/bin/curl".to_owned());
        query.network = Some("tcp".to_owned());

        let mut rule_sets = BTreeMap::new();
        rule_sets.insert(
            "media".to_owned(),
            RuleSetData {
                behavior: "domain".to_owned(),
                entries: vec!["+.example.net".to_owned()],
                opaque: false,
            },
        );
        rule_sets.insert(
            "binary-mrs".to_owned(),
            RuleSetData {
                behavior: "domain".to_owned(),
                entries: Vec::new(),
                opaque: true,
            },
        );

        let rules = vec![
            rule(0, "RULE-SET,binary-mrs,REJECT", false),
            rule(1, "NOT,((NETWORK,tcp)),UDP_ONLY", false),
            rule(
                2,
                "OR,((PROCESS-NAME,firefox),(RULE-SET,media)),STREAM",
                false,
            ),
            rule(3, "DOMAIN-WILDCARD,cdn.*.example.net,WILD", false),
        ];

        let report = evaluate_rules(&query, &rules, &rule_sets);
        assert_eq!(report.opaque_before_match.len(), 1);
        let matched = report.matched.unwrap();
        assert_eq!(matched.index, 2);
        assert_eq!(matched.policy, "STREAM");
        assert_eq!(report.shadowed_matches.len(), 1);
        assert_eq!(report.shadowed_matches[0].index, 3);
    }

    #[test]
    fn evaluates_ip_suffix_and_src_cidr() {
        let mut query = RuleQuery::parse_target("192.0.2.88").unwrap();
        query.src_ip = Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)));
        query.src_port = Some(51000);

        let rules = vec![
            rule(
                0,
                "AND,((SRC-IP-CIDR,10.0.0.0/24),(SRC-PORT,50000-52000),(IP-SUFFIX,0.0.0.88/8)),CUSTOM",
                false,
            ),
            rule(1, "MATCH,DIRECT", false),
        ];
        let report = evaluate_rules(&query, &rules, &BTreeMap::new());
        assert_eq!(report.matched.unwrap().policy, "CUSTOM");
    }
}
