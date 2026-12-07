//! Local configuration for the STDIO transport, read from the environment.
//!
//! Only the validation limits are configurable here: the tool schema lets
//! every call override them per request, and the environment provides the
//! server-wide defaults those overrides fall back to. Unparsable or
//! non-positive values fall back to [`Options::default`] with a warning on
//! stderr — stdout belongs to the MCP protocol alone, and a misconfigured
//! local server should still serve.

use crate::ccmcp_spec::Options;

/// Environment variable for the soft subject limit (warning threshold).
pub const SUBJECT_SOFT_LIMIT: &str = "CCMCP_SUBJECT_SOFT_LIMIT";
/// Environment variable for the hard subject limit (error threshold).
pub const SUBJECT_HARD_LIMIT: &str = "CCMCP_SUBJECT_HARD_LIMIT";

/// The validation options the STDIO server applies to calls that do not
/// supply their own `options`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Limits for calls that omit `options`.
    pub options: Options,
}

impl Config {
    /// Build the configuration from the process environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Build the configuration from any environment-like lookup, so tests
    /// never have to touch the process environment.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let defaults = Options::default();

        Self {
            options: Options {
                subject_soft_limit: limit(SUBJECT_SOFT_LIMIT, defaults.subject_soft_limit, &lookup),
                subject_hard_limit: limit(SUBJECT_HARD_LIMIT, defaults.subject_hard_limit, &lookup),
            },
        }
    }
}

/// Read one limit from the environment, falling back to `fallback`.
fn limit(name: &str, fallback: usize, lookup: &impl Fn(&str) -> Option<String>) -> usize {
    match lookup(name) {
        Some(raw) => match raw.trim().parse::<usize>() {
            Ok(value) if value > 0 => value,
            Ok(_) => {
                eprintln!("{name} must be greater than zero; using {fallback}.");
                fallback
            }
            Err(_) => {
                eprintln!("{name} is not a positive integer; using {fallback}.");
                fallback
            }
        },
        None => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Options, SUBJECT_HARD_LIMIT, SUBJECT_SOFT_LIMIT};

    fn config(soft: Option<&str>, hard: Option<&str>) -> Config {
        Config::from_lookup(|name| match name {
            SUBJECT_SOFT_LIMIT => soft.map(str::to_owned),
            SUBJECT_HARD_LIMIT => hard.map(str::to_owned),
            _ => None,
        })
    }

    #[test]
    fn unset_variables_use_the_core_defaults() {
        assert_eq!(
            config(None, None).options,
            Options {
                subject_soft_limit: 50,
                subject_hard_limit: 72,
            }
        );
    }

    #[test]
    fn positive_integers_become_the_limits() {
        let config = config(Some(" 40 "), Some("90"));

        assert_eq!(config.options.subject_soft_limit, 40);
        assert_eq!(config.options.subject_hard_limit, 90);
    }

    #[test]
    fn garbage_falls_back_to_the_defaults() {
        let config = config(Some("nope"), Some("0"));

        assert_eq!(config.options.subject_soft_limit, 50);
        assert_eq!(config.options.subject_hard_limit, 72);
    }
}
