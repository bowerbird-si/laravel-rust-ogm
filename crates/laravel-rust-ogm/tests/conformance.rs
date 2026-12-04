//! Conformance tests against PHP fixtures generated from `ruudvdd/ogm@0.2.0`.

#![allow(clippy::expect_used)]

use std::collections::HashMap;
use std::path::PathBuf;

use laravel_rust_ogm::{Ogm, OgmError, digits_are_valid, is_valid_structured};
use serde_json::Value;

fn conformance_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("conformance")
}

fn load_json(path: &PathBuf) -> Value {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {path:?}: {e}"))
}

fn fixture_map(group: &str) -> HashMap<String, Value> {
    let fixture = load_json(&conformance_dir().join("fixtures").join(format!("{group}.json")));
    fixture["cases"]
        .as_array()
        .expect("fixture cases array")
        .iter()
        .map(|entry| {
            (
                entry["id"].as_str().expect("case id").to_owned(),
                entry["out"].clone(),
            )
        })
        .collect()
}

/// Checks a rendered reference without the crate's own validator: the canonical shape when
/// `formatted`, the prefix, and the mod-97 check computed independently.
fn assert_canonical(id: &str, origin: &str, value: &str, prefix: Option<&str>, formatted: bool) {
    let digits = if formatted {
        let bytes = value.as_bytes();
        assert_eq!(bytes.len(), 20, "case {id} ({origin}): {value:?}");
        assert!(
            value.starts_with("+++") && value.ends_with("+++") && bytes[6] == b'/' && bytes[11] == b'/',
            "case {id} ({origin}): {value:?} is not +++XXX/XXXX/XXXXX+++"
        );
        format!("{}{}{}", &value[3..6], &value[7..11], &value[12..17])
    } else {
        value.to_owned()
    };
    assert_eq!(digits.len(), 12, "case {id} ({origin}): {value:?}");
    assert!(
        digits.bytes().all(|b| b.is_ascii_digit()),
        "case {id} ({origin}): {value:?}"
    );
    if let Some(p) = prefix {
        assert!(
            digits.starts_with(p),
            "case {id} ({origin}): {value:?} does not start with {p:?}"
        );
    }
    let base: u64 = digits[..10].parse().expect("10-digit base");
    let expected_check = match base % 97 {
        0 => 97,
        r => r,
    };
    let actual_check: u64 = digits[10..12].parse().expect("2-digit check");
    assert_eq!(actual_check, expected_check, "case {id} ({origin}): {value:?}");
}

#[test]
fn conformance_validate_matches_php_and_documents_divergences() {
    let cases_doc = load_json(&conformance_dir().join("cases").join("validate.json"));
    let fixtures = fixture_map("validate");

    for case in cases_doc["cases"].as_array().expect("validate cases") {
        let id = case["id"].as_str().expect("id");
        let func = case["fn"].as_str().expect("fn");
        let input = case["input"].as_str().expect("input");
        let php_valid = fixtures
            .get(id)
            .unwrap_or_else(|| panic!("missing fixture for case {id}"))["valid"]
            .as_bool()
            .unwrap_or_else(|| panic!("missing valid bool for case {id}"));

        let rust_valid = match func {
            "isValid" => is_valid_structured(input),
            "digitsAreValid" => digits_are_valid(input),
            other => panic!("unknown fn {other} in case {id}"),
        };

        match id {
            // PHP bug: Validator::structureIsValid rejects ***...*** despite docs.
            "structured-valid-asterisks-php-bug" => {
                assert!(!php_valid, "case {id}: PHP oracle should return false");
                assert!(rust_valid, "case {id}: Rust port fixes ***...***");
            }
            // PHP PCRE quirk: `$` matches before a single trailing LF without `/D`.
            "structured-trailing-lf-php-quirk" => {
                assert!(php_valid, "case {id}: PHP oracle accepts trailing LF");
                assert!(!rust_valid, "case {id}: strict Rust parser rejects trailing LF");
            }
            // PHP weak point: `(int)` cast coerces non-digit strings.
            "digits-coercion-alpha-php-bug"
            | "digits-coercion-trailing-x-php-bug"
            | "digits-coercion-hex-php-bug"
            | "digits-coercion-spaces-php-bug" => {
                assert!(php_valid, "case {id}: PHP oracle coerces non-digits");
                assert!(!rust_valid, "case {id}: Rust requires 12 ASCII digits");
            }
            _ => {
                assert_eq!(
                    rust_valid, php_valid,
                    "case {id}: rust={rust_valid} php={php_valid} input={input:?}"
                );
            }
        }
    }
}

#[test]
fn conformance_generate_matches_php_and_documents_divergences() {
    let cases_doc = load_json(&conformance_dir().join("cases").join("generate.json"));
    let fixtures = fixture_map("generate");

    for case in cases_doc["cases"].as_array().expect("generate cases") {
        let id = case["id"].as_str().expect("id");
        let formatted = case["formatted"].as_bool().expect("formatted");
        let php_out = fixtures
            .get(id)
            .unwrap_or_else(|| panic!("missing fixture for case {id}"));

        match id {
            "generate-error-too-many-digits" => {
                assert_eq!(
                    php_out["error"].as_str(),
                    Some("Ruudvdd\\OGM\\Exception\\TooMuchDigits"),
                    "case {id}"
                );
                let prefix = case["prefix"].as_str().expect("prefix");
                assert_eq!(
                    Ogm::generate_with_prefix(prefix),
                    Err(OgmError::PrefixTooLong { max: 10, actual: 11 }),
                    "case {id}"
                );
            }
            "generate-error-wrong-type-array" => {
                // PHP throws InvalidArgumentException at runtime; Rust enforces `&str` at compile time.
                assert_eq!(
                    php_out["error"].as_str(),
                    Some("InvalidArgumentException"),
                    "case {id}"
                );
            }
            "generate-prefix-trailing-non-digit-php-quirk" => {
                assert_eq!(php_out["value"].as_str(), Some("123456789x39"), "case {id}");
                assert!(
                    php_out["warnings"].as_array().is_some_and(|w| !w.is_empty()),
                    "case {id}"
                );
                let prefix = case["prefix"].as_str().expect("prefix");
                assert_eq!(
                    Ogm::generate_with_prefix(prefix),
                    Err(OgmError::InvalidPrefix),
                    "case {id}"
                );
            }
            "generate-prefix-leading-non-digit-php-quirk" => {
                assert_eq!(php_out["error"].as_str(), Some("TypeError"), "case {id}");
                let prefix = case["prefix"].as_str().expect("prefix");
                assert_eq!(
                    Ogm::generate_with_prefix(prefix),
                    Err(OgmError::InvalidPrefix),
                    "case {id}"
                );
            }
            "generate-error-too-long-non-digit-prefix" => {
                assert_eq!(
                    php_out["error"].as_str(),
                    Some("Ruudvdd\\OGM\\Exception\\TooMuchDigits"),
                    "case {id}"
                );
                let prefix = case["prefix"].as_str().expect("prefix");
                assert_eq!(
                    Ogm::generate_with_prefix(prefix),
                    Err(OgmError::InvalidPrefix),
                    "case {id}"
                );
            }
            "generate-prefix-spaces-php-quirk" => {
                assert_eq!(php_out["value"].as_str(), Some(" 12345678939"), "case {id}");
                let prefix = case["prefix"].as_str().expect("prefix");
                assert_eq!(
                    Ogm::generate_with_prefix(prefix),
                    Err(OgmError::InvalidPrefix),
                    "case {id}"
                );
            }
            "generate-prefix-negative-int-php-quirk" => {
                assert_eq!(php_out["value"].as_str(), Some("-123456789-39"), "case {id}");
                let prefix = case["prefix"].as_i64().expect("int prefix").to_string();
                assert_eq!(
                    Ogm::generate_with_prefix(&prefix),
                    Err(OgmError::InvalidPrefix),
                    "case {id}"
                );
            }
            "generate-error-too-long-negative-int" => {
                assert_eq!(
                    php_out["error"].as_str(),
                    Some("Ruudvdd\\OGM\\Exception\\TooMuchDigits"),
                    "case {id}"
                );
                let prefix = case["prefix"].as_i64().expect("int prefix").to_string();
                assert_eq!(
                    Ogm::generate_with_prefix(&prefix),
                    Err(OgmError::InvalidPrefix),
                    "case {id}"
                );
            }
            "generate-plain-positive-int-prefix" => {
                // PHP concatenates an int prefix as decimal digits; the port takes those digits as a &str.
                let php_val = php_out["value"].as_str().expect("php value");
                let prefix = case["prefix"].as_i64().expect("int prefix").to_string();
                assert_canonical(id, "php", php_val, Some(&prefix), formatted);
                let ogm = Ogm::generate_with_prefix(&prefix)
                    .unwrap_or_else(|e| panic!("case {id}: unexpected error {e}"));
                assert_canonical(id, "rust", ogm.digits(), Some(&prefix), formatted);
            }
            _ => {
                // Only a null or string prefix reaches this arm; any other JSON type needs its own
                // branch above, so a case can never pass vacuously.
                let prefix = match case.get("prefix") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(serde_json::Value::String(p)) => Some(p.as_str()),
                    other => panic!("case {id}: prefix {other:?} needs its own branch"),
                };

                // PHP's output is an oracle for every case, random fill included: shape, prefix
                // and check digits must hold for it too. (PHP seeds mt_rand with the case's seed;
                // the port does not reproduce that sequence, so the random digits differ.)
                let php_val = php_out["value"]
                    .as_str()
                    .unwrap_or_else(|| panic!("case {id}: PHP returned {php_out}"));
                assert_canonical(id, "php", php_val, prefix, formatted);

                let ogm = match prefix {
                    None => Ogm::generate(),
                    Some(p) => Ogm::generate_with_prefix(p)
                        .unwrap_or_else(|e| panic!("case {id}: unexpected error {e}")),
                };
                let rendered = if formatted {
                    ogm.to_plus_format()
                } else {
                    ogm.digits().to_owned()
                };
                assert_canonical(id, "rust", &rendered, prefix, formatted);

                // Exact match against PHP for deterministic 10-digit prefixes (both generate_with_prefix and from_base).
                if let Some(p) = prefix.filter(|p| p.len() == 10) {
                    assert_eq!(rendered, php_val, "case {id}");
                    let from_base = Ogm::from_base(p).expect("from_base");
                    let from_base_rendered = if formatted {
                        from_base.to_plus_format()
                    } else {
                        from_base.digits().to_owned()
                    };
                    assert_eq!(from_base_rendered, php_val, "case {id} (from_base)");
                }
            }
        }
    }
}

#[test]
fn generate_with_prefix_varies_between_calls() {
    // Eight calls that all returned the same random digits would pass a prefix check, so the
    // public generator must vary: the free digits of 8 prefixed references are not all equal.
    let mut seen = std::collections::HashSet::new();
    for _ in 0..8 {
        let ogm = Ogm::generate_with_prefix("0012").expect("valid prefix");
        seen.insert(ogm.digits()[4..].to_owned());
    }
    assert!(seen.len() > 1, "the random digits repeat: {seen:?}");
}
