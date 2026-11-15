//! Typed representation of the config file.
//!
//! Nothing here reads a file or resolves a path, so the whole model is a pure
//! function and no error can exit the process.

// clippy runs with -D warnings, and `ConfigError::exit_code` is only reached
// through `LoadError`, which carries the status.
#![allow(dead_code)]

use std::collections::HashSet;
use std::fmt;

use regex::Regex;
use serde::{Deserialize, Serialize};

/// `Serialize` exists for the default registry: it renders the same target names
/// the file uses, so the emitted config and this model cannot spell a target
/// differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Trailer,
    Line,
    Subject,
    Author,
    Committer,
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Target::Trailer => "trailer",
            Target::Line => "line",
            Target::Subject => "subject",
            Target::Author => "author",
            Target::Committer => "committer",
        };
        f.write_str(name)
    }
}

#[derive(Debug)]
pub struct Pattern {
    pub id: String,
    pub description: String,
    pub target: Target,
    pub key: Option<String>,
    pub regex: Regex,
}

/// A user file replaces the defaults, it never merges with them.
#[derive(Debug)]
pub struct Config {
    pub version: Option<toml::Value>,
    pub patterns: Vec<Pattern>,
}

impl Config {
    /// Fails on the first violation in file order, so a user who fixes one
    /// problem sees the next on the following run rather than a wall of errors.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let raw: RawConfig = toml::from_str(text)?;

        let capacity = raw.pattern.len();
        let mut patterns = Vec::with_capacity(capacity);
        let mut seen_ids: HashSet<String> = HashSet::with_capacity(capacity);

        for pattern in raw.pattern {
            if !seen_ids.insert(pattern.id.clone()) {
                return Err(ConfigError::DuplicateId { id: pattern.id });
            }

            match pattern.target {
                Target::Trailer if pattern.key.is_none() => {
                    return Err(ConfigError::MissingKey { id: pattern.id });
                }
                target if target != Target::Trailer && pattern.key.is_some() => {
                    return Err(ConfigError::UnexpectedKey {
                        id: pattern.id,
                        target,
                    });
                }
                _ => {}
            }

            let regex = Regex::new(&pattern.regex).map_err(|source| ConfigError::InvalidRegex {
                id: pattern.id.clone(),
                source,
            })?;

            patterns.push(Pattern {
                id: pattern.id,
                description: pattern.description,
                target: pattern.target,
                key: pattern.key,
                regex,
            });
        }

        Ok(Config {
            version: raw.version,
            patterns,
        })
    }

    /// Rendered from the loaded model rather than the file text: hand-edited
    /// spacing, single quotes and comments do not survive, the records do.
    /// `version` is written only when the file carried one, because this reports
    /// what is in effect.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        let pattern: Vec<RenderedPattern<'_>> = self
            .patterns
            .iter()
            .map(|pattern| RenderedPattern {
                id: &pattern.id,
                description: &pattern.description,
                target: pattern.target,
                // A key on any other target would emit a document that
                // `Config::parse` refuses.
                key: pattern.key.as_deref(),
                regex: pattern.regex.as_str(),
            })
            .collect();

        toml::to_string(&RenderedFile {
            version: self.version.as_ref(),
            pattern,
        })
    }
}

#[derive(Serialize)]
struct RenderedFile<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<&'a toml::Value>,
    #[serde(rename = "pattern")]
    pattern: Vec<RenderedPattern<'a>>,
}

#[derive(Serialize)]
struct RenderedPattern<'a> {
    id: &'a str,
    description: &'a str,
    target: Target,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<&'a str>,
    regex: &'a str,
}

/// Every variant exits 2, so the hook and CI can tell a config error from a
/// match.
#[derive(Debug)]
pub enum ConfigError {
    Syntax(toml::de::Error),
    DuplicateId { id: String },
    MissingKey { id: String },
    UnexpectedKey { id: String, target: Target },
    InvalidRegex { id: String, source: regex::Error },
}

impl ConfigError {
    pub fn exit_code(&self) -> u8 {
        2
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Syntax(source) => write!(f, "invalid config: {source}"),
            ConfigError::DuplicateId { id } => {
                write!(f, "pattern \"{id}\": duplicate id")
            }
            ConfigError::MissingKey { id } => write!(
                f,
                "pattern \"{id}\": target \"trailer\" requires a \"key\" field"
            ),
            ConfigError::UnexpectedKey { id, target } => write!(
                f,
                "pattern \"{id}\": target \"{target}\" does not take a \"key\" field"
            ),
            ConfigError::InvalidRegex { id, source } => {
                write!(f, "pattern \"{id}\": invalid \"regex\": {source}")
            }
        }
    }
}

impl From<toml::de::Error> for ConfigError {
    fn from(source: toml::de::Error) -> Self {
        ConfigError::Syntax(source)
    }
}

/// `deny_unknown_fields` means a typo cannot silently disable a rule.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: Option<toml::Value>,
    #[serde(default)]
    pattern: Vec<RawPattern>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPattern {
    id: String,
    description: String,
    target: Target,
    key: Option<String>,
    regex: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
version = 1

[[pattern]]
id = "co-authored-by.claude"
description = "Co-authored-by trailer naming Claude"
target = "trailer"
key = "co-authored-by"
regex = '(?i)(\bclaude\b|@anthropic\.com)'

[[pattern]]
id = "aider.subject"
description = "Aider subject prefix"
target = "subject"
regex = '(?i)^aider\s*:'
"#;

    fn error(text: &str) -> ConfigError {
        match Config::parse(text) {
            Ok(config) => panic!(
                "expected a rejection, loaded {} patterns",
                config.patterns.len()
            ),
            Err(err) => err,
        }
    }

    fn assert_exit_2(err: &ConfigError) {
        assert_eq!(err.exit_code(), 2, "config errors exit 2: {err}");
    }

    #[test]
    fn valid_config_loads() {
        let config = Config::parse(VALID).expect("valid config loads");

        assert_eq!(config.version.and_then(|value| value.as_integer()), Some(1));
        assert_eq!(config.patterns.len(), 2);

        let trailer = &config.patterns[0];
        assert_eq!(trailer.id, "co-authored-by.claude");
        assert_eq!(trailer.description, "Co-authored-by trailer naming Claude");
        assert_eq!(trailer.target, Target::Trailer);
        assert_eq!(trailer.key.as_deref(), Some("co-authored-by"));
        assert!(trailer.regex.is_match("Claude <noreply@anthropic.com>"));

        let subject = &config.patterns[1];
        assert_eq!(subject.target, Target::Subject);
        assert_eq!(subject.key, None);
        assert!(subject.regex.is_match("aider: fix validation"));
    }

    #[test]
    fn every_target_name_deserializes() {
        for (name, expected) in [
            ("trailer", Target::Trailer),
            ("line", Target::Line),
            ("subject", Target::Subject),
            ("author", Target::Author),
            ("committer", Target::Committer),
        ] {
            let key = if expected == Target::Trailer {
                "key = \"assisted-by\"\n"
            } else {
                ""
            };
            let text = format!(
                "[[pattern]]\nid = \"p\"\ndescription = \"d\"\ntarget = \"{name}\"\n{key}regex = \"\\\\S\"\n"
            );
            let config = Config::parse(&text).unwrap_or_else(|err| panic!("{name}: {err}"));
            assert_eq!(config.patterns[0].target, expected, "target {name}");
        }
    }

    #[test]
    fn unknown_field_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "p"
description = "d"
target = "line"
regex = '\S'
enabled = true
"#,
        );
        let message = err.to_string();
        assert!(message.contains("unknown field"), "{message}");
        assert!(message.contains("enabled"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn unknown_top_level_field_is_rejected() {
        let err = error("patterns = []\n");
        let message = err.to_string();
        assert!(message.contains("unknown field"), "{message}");
        assert!(message.contains("patterns"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn unknown_target_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "p"
description = "d"
target = "footer"
regex = '\S'
"#,
        );
        let message = err.to_string();
        assert!(message.contains("unknown variant"), "{message}");
        assert!(message.contains("footer"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "twice"
description = "first"
target = "line"
regex = '\S'

[[pattern]]
id = "twice"
description = "second"
target = "line"
regex = '\S'
"#,
        );
        let message = err.to_string();
        assert!(message.contains("twice"), "{message}");
        assert!(message.contains("duplicate"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn trailer_pattern_without_key_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "co-authored-by.claude"
description = "d"
target = "trailer"
regex = '\S'
"#,
        );
        let message = err.to_string();
        assert!(message.contains("co-authored-by.claude"), "{message}");
        assert!(message.contains("key"), "{message}");
        assert!(message.contains("trailer"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn key_on_a_non_trailer_pattern_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "free-form-footer.url"
description = "d"
target = "line"
key = "co-authored-by"
regex = '\S'
"#,
        );
        let message = err.to_string();
        assert!(message.contains("free-form-footer.url"), "{message}");
        assert!(message.contains("key"), "{message}");
        assert!(message.contains("line"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn invalid_regex_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "broken"
description = "d"
target = "line"
regex = "(unclosed"
"#,
        );
        let message = err.to_string();
        assert!(message.contains("broken"), "{message}");
        assert!(message.contains("regex"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn missing_regex_is_rejected() {
        let err = error(
            r#"
[[pattern]]
id = "no-regex"
description = "d"
target = "line"
"#,
        );
        let message = err.to_string();
        assert!(message.contains("regex"), "{message}");
        assert_exit_2(&err);
    }

    #[test]
    fn unknown_version_value_is_accepted() {
        let config =
            Config::parse("version = \"whatever-v2\"\n").expect("version is informational");
        assert_eq!(
            config.version.as_ref().and_then(toml::Value::as_str),
            Some("whatever-v2")
        );
        assert!(config.patterns.is_empty());
    }

    #[test]
    fn missing_version_is_accepted() {
        let config = Config::parse("").expect("an empty file is valid");
        assert!(config.version.is_none());
        assert!(config.patterns.is_empty());
    }

    #[test]
    fn empty_pattern_list_is_accepted() {
        let config =
            Config::parse("# every pattern commented out\nversion = 1\n").expect("valid config");
        assert!(
            config.patterns.is_empty(),
            "a config with no patterns is valid"
        );
    }

    #[test]
    fn compiled_regex_list_has_one_entry_per_pattern() {
        let text = r#"
[[pattern]]
id = "one"
description = "d"
target = "line"
regex = "^a"

[[pattern]]
id = "two"
description = "d"
target = "subject"
regex = "^b"

[[pattern]]
id = "three"
description = "d"
target = "trailer"
key = "assisted-by"
regex = '\S'
"#;
        let config = Config::parse(text).expect("valid config");

        assert_eq!(config.patterns.len(), 3);
        for (pattern, source) in config.patterns.iter().zip(["^a", "^b", r"\S"]) {
            assert_eq!(pattern.regex.as_str(), source, "pattern {}", pattern.id);
        }
    }

    #[test]
    fn every_rejection_exits_2() {
        let rejections = [
            "recurse = true\n",
            "[[pattern]]\nid = \"a\"\ndescription = \"d\"\ntarget = \"line\"\nregex = \"a\"\n\n[[pattern]]\nid = \"a\"\ndescription = \"d\"\ntarget = \"line\"\nregex = \"a\"\n",
            "[[pattern]]\nid = \"a\"\ndescription = \"d\"\ntarget = \"trailer\"\nregex = \"a\"\n",
            "[[pattern]]\nid = \"a\"\ndescription = \"d\"\ntarget = \"subject\"\nkey = \"k\"\nregex = \"a\"\n",
            "[[pattern]]\nid = \"a\"\ndescription = \"d\"\ntarget = \"line\"\nregex = \"(\"\n",
        ];

        for text in rejections {
            let err = error(text);
            assert_eq!(err.exit_code(), 2, "{text}: {err}");
            assert!(
                matches!(
                    err,
                    ConfigError::Syntax(_)
                        | ConfigError::DuplicateId { .. }
                        | ConfigError::MissingKey { .. }
                        | ConfigError::UnexpectedKey { .. }
                        | ConfigError::InvalidRegex { .. }
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn to_toml_round_trips_the_loaded_model() {
        let config = Config::parse(VALID).expect("valid config");
        let text = config.to_toml().expect("the model serializes");
        let reloaded = Config::parse(&text).unwrap_or_else(|err| panic!("{err}\n{text}"));

        assert_eq!(
            reloaded.version.and_then(|value| value.as_integer()),
            Some(1)
        );
        assert_eq!(reloaded.patterns.len(), config.patterns.len());
        for (before, after) in config.patterns.iter().zip(&reloaded.patterns) {
            assert_eq!(after.id, before.id);
            assert_eq!(after.description, before.description, "{}", before.id);
            assert_eq!(after.target, before.target, "{}", before.id);
            assert_eq!(after.key, before.key, "{}", before.id);
            assert_eq!(
                after.regex.as_str(),
                before.regex.as_str(),
                "{}: the regex text is the compiled source",
                before.id
            );
        }
    }

    #[test]
    fn to_toml_writes_the_schema_field_order() {
        let config = Config::parse(VALID).expect("valid config");
        let text = config.to_toml().expect("the model serializes");

        assert!(text.starts_with("version = 1\n"), "{text}");
        let first = text
            .find("[[pattern]]")
            .unwrap_or_else(|| panic!("a pattern table: {text}"));
        let header = &text[first..];
        let id = header.find("id = \"").expect("id is emitted");
        let description = header
            .find("description = ")
            .expect("description is emitted");
        let target = header.find("target = ").expect("target is emitted");
        let key = header.find("key = ").expect("key is emitted");
        let regex = header.find("regex = ").expect("regex is emitted");
        assert!(
            id < description && description < target && target < key && key < regex,
            "the schema order is id, description, target, key, regex:\n{header}"
        );
    }

    #[test]
    fn to_toml_omits_a_version_the_file_did_not_carry() {
        let config = Config::parse(
            "[[pattern]]\nid = \"p\"\ndescription = \"d\"\ntarget = \"line\"\nregex = \"x\"\n",
        )
        .expect("valid config");
        let text = config.to_toml().expect("the model serializes");

        assert!(!text.contains("version"), "{text}");
        assert!(Config::parse(&text).is_ok(), "{text}");
    }

    #[test]
    fn to_toml_keeps_an_unusual_version_value() {
        let config = Config::parse("version = [1, 2]\n").expect("version accepts any TOML value");
        let text = config.to_toml().expect("the model serializes");
        let reloaded = Config::parse(&text).unwrap_or_else(|err| panic!("{err}\n{text}"));

        assert_eq!(reloaded.version, config.version, "{text}");
    }

    #[test]
    fn to_toml_of_an_empty_pattern_list_is_a_loadable_document() {
        let config = Config::parse("version = 1\n").expect("valid config");
        let text = config.to_toml().expect("the model serializes");

        assert!(!text.contains("[[pattern]]"), "{text}");
        let reloaded = Config::parse(&text).unwrap_or_else(|err| panic!("{err}\n{text}"));
        assert!(reloaded.patterns.is_empty());
    }

    #[test]
    fn first_violation_in_file_order_is_reported() {
        let err = error(
            r#"
[[pattern]]
id = "later"
description = "d"
target = "trailer"
regex = '\S'

[[pattern]]
id = "first"
description = "d"
target = "line"
key = "nope"
regex = '\S'
"#,
        );
        assert!(
            err.to_string().contains("later"),
            "the earlier pattern is reported first: {err}"
        );
    }
}
