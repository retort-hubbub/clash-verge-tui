//! Domain models: the configuration document, proxies, groups and rules.

pub mod config;
pub mod proxy;
pub mod rule;
pub mod rule_matcher;

pub use config::{Config, ConfigStats, LOG_LEVELS, MODES};
pub use proxy::{GroupKind, HealthCheck, Proxy, ProxyGroup, ProxyInventory, ProxyProvider};
pub use rule::Rule;
pub use rule_matcher::{
    OpaqueRule, RuleCandidate, RuleHit, RuleMatchReport, RuleQuery, RuleSetData, evaluate_rules,
};
