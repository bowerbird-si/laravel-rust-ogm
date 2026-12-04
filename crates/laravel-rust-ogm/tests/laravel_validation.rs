//! Integration tests for `OgmRule` with `laravel-rust`.

#![cfg(feature = "laravel")]

use laravel::validation::{Rule, Rules, Validate};
use laravel_rust_ogm::{OgmFormat, OgmRule};
use serde::Serialize;

#[derive(Serialize, Validate)]
struct PaymentAny {
    #[validate(OgmRule::new())]
    reference: String,
}

#[derive(Serialize, Validate)]
struct PaymentStructured {
    #[validate(OgmRule::structured())]
    reference: String,
}

#[derive(Serialize, Validate)]
struct PaymentPlain {
    #[validate(OgmRule::plain())]
    reference: String,
}

#[tokio::test]
async fn ogm_rule_any_accepts_common_forms_and_rejects_invalid() {
    for valid in [
        "+++090/9337/55493+++",
        "***090/9337/55493***",
        "090/9337/55493",
        "090933755493",
    ] {
        let input = PaymentAny {
            reference: valid.to_owned(),
        };
        assert!(input.validate().await.is_ok(), "expected valid for {valid:?}");
    }

    for invalid in ["not-an-ogm", "+++090/9337/55494+++", "+++090/9337/55493***"] {
        let input = PaymentAny {
            reference: invalid.to_owned(),
        };
        let err = input.validate().await.unwrap_err();
        assert!(
            err.to_string()
                .contains("The reference field must be a valid Belgian OGM payment reference."),
            "unexpected message for {invalid:?}: {err}"
        );
    }
}

#[tokio::test]
async fn ogm_rule_structured_and_plain_modes() {
    let ok_structured = PaymentStructured {
        reference: "+++090/9337/55493+++".to_owned(),
    };
    assert!(ok_structured.validate().await.is_ok());

    let bad_structured = PaymentStructured {
        reference: "090933755493".to_owned(),
    };
    assert!(bad_structured.validate().await.is_err());

    let ok_plain = PaymentPlain {
        reference: "090933755493".to_owned(),
    };
    assert!(ok_plain.validate().await.is_ok());

    let bad_plain = PaymentPlain {
        reference: "+++090/9337/55493+++".to_owned(),
    };
    assert!(bad_plain.validate().await.is_err());
}

#[tokio::test]
async fn ogm_rule_missing_blank_and_non_string_fields() {
    let optional_rules = Rules::new().field(
        "reference",
        [Rule::custom(OgmRule::new().with_format(OgmFormat::Any))],
    );
    let required_rules = Rules::new().field(
        "reference",
        [
            Rule::required(),
            Rule::custom(OgmRule::new().with_format(OgmFormat::Any)),
        ],
    );

    let missing = serde_json::Map::new();
    assert!(optional_rules.validate(&missing).await.is_ok());
    assert!(required_rules.validate(&missing).await.is_err());

    let mut empty = serde_json::Map::new();
    empty.insert("reference".to_owned(), serde_json::json!(""));
    assert!(optional_rules.validate(&empty).await.is_ok());
    assert!(required_rules.validate(&empty).await.is_err());

    let mut non_string = serde_json::Map::new();
    non_string.insert("reference".to_owned(), serde_json::json!(90933755493_u64));
    assert!(optional_rules.validate(&non_string).await.is_err());

    let mut valid = serde_json::Map::new();
    valid.insert("reference".to_owned(), serde_json::json!("+++090/9337/55493+++"));
    assert!(required_rules.validate(&valid).await.is_ok());
}
