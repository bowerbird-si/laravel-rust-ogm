//! Verified recipes from `docs/cookbook.md`.

use laravel_rust_ogm::{Ogm, OgmError};

#[test]
fn recipe_invoice_reference() -> Result<(), OgmError> {
    let invoice_number = 2026001234_u64;
    let ogm = Ogm::from_base(&format!("{invoice_number:010}"))?;

    assert_eq!(ogm.to_string(), "+++202/6001/23464+++");
    assert_eq!(ogm.digits(), "202600123464");
    assert_eq!(ogm.base(), "2026001234");
    assert_eq!(ogm.checksum(), 64);

    assert_eq!(
        Ogm::from_base("12345").unwrap_err(),
        OgmError::InvalidLength {
            expected: 10,
            actual: 5
        }
    );
    assert_eq!(
        Ogm::from_base("20260012x4").unwrap_err(),
        OgmError::InvalidCharacters
    );
    Ok(())
}

#[test]
fn recipe_prefix_allocation() -> Result<(), OgmError> {
    let ogm = Ogm::generate_with_prefix("2026")?;
    assert!(ogm.digits().starts_with("2026"));
    assert!(Ogm::parse(&ogm.to_string()).is_ok());

    assert_eq!(Ogm::generate_with_prefix("0909337554")?.digits(), "090933755493");
    assert_eq!(
        Ogm::generate_with_prefix("20x6").unwrap_err(),
        OgmError::InvalidPrefix
    );
    assert_eq!(
        Ogm::generate_with_prefix("12345678901").unwrap_err(),
        OgmError::PrefixTooLong { max: 10, actual: 11 }
    );
    // Characters are checked before length.
    assert_eq!(
        Ogm::generate_with_prefix("1234567890x").unwrap_err(),
        OgmError::InvalidPrefix
    );
    Ok(())
}

fn classify(line: &str) -> &'static str {
    match Ogm::parse(line) {
        Ok(_) => "match",
        Err(OgmError::InvalidChecksum { .. }) => "typo: check digits do not match",
        Err(OgmError::InvalidFormat | OgmError::InvalidLength { .. }) => "not an OGM",
        Err(OgmError::InvalidCharacters) => "contains non-digits",
        Err(_) => "rejected",
    }
}

#[test]
fn recipe_bank_statement_matching() -> Result<(), OgmError> {
    assert_eq!(classify("+++090/9337/55493+++"), "match");
    assert_eq!(classify(" 090933755493\n"), "match");
    assert_eq!(
        classify("+++090/9337/55494+++"),
        "typo: check digits do not match"
    );
    assert_eq!(classify("+++09a/9337/55493+++"), "contains non-digits");
    assert_eq!(classify("+++090/9337/55493***"), "not an OGM");
    assert_eq!(classify("hello"), "not an OGM");

    // Values compare equal whatever the input form, so an Ogm works as a map key.
    let mut open = std::collections::HashMap::new();
    open.insert(Ogm::parse("+++090/9337/55493+++")?, "invoice 1");
    assert_eq!(open.get(&Ogm::parse("090933755493")?), Some(&"invoice 1"));
    assert_eq!(Ogm::parse("***090/9337/55493***")?, Ogm::parse("090/9337/55493")?);
    Ok(())
}

#[cfg(feature = "laravel")]
mod laravel_recipes {
    use laravel::validation::{Rule, Rules, Validate};
    use laravel_rust_ogm::OgmRule;
    use serde::Serialize;

    #[derive(Serialize, Validate)]
    struct Payment {
        #[validate(OgmRule::structured())]
        reference: String,
    }

    #[tokio::test]
    async fn recipe_payment_form_validation() {
        let good = Payment {
            reference: "+++090/9337/55493+++".to_owned(),
        };
        assert!(good.validate().await.is_ok());

        let bare_digits = Payment {
            reference: "090933755493".to_owned(),
        };
        assert!(bare_digits.validate().await.is_err());

        let bad = Payment {
            reference: "+++090/9337/55494+++".to_owned(),
        };
        let error = bad.validate().await.unwrap_err();
        assert!(
            error
                .to_string()
                .contains("The reference field must be a valid Belgian OGM payment reference.")
        );

        let rules = Rules::new().field(
            "reference",
            [Rule::required(), Rule::custom(OgmRule::structured())],
        );
        let missing = serde_json::Map::new();
        assert!(rules.validate(&missing).await.is_err());

        assert!(OgmRule::structured().check("***090/9337/55493***"));
        assert!(!OgmRule::structured().check("090933755493"));
    }
}

#[cfg(feature = "serde")]
mod serde_recipes {
    use laravel_rust_ogm::Ogm;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    struct Invoice {
        reference: Ogm,
    }

    #[test]
    fn recipe_store_as_text_send_as_json() -> Result<(), Box<dyn std::error::Error>> {
        let invoice = Invoice {
            reference: Ogm::from_digits("090933755493")?,
        };
        let json = serde_json::to_string(&invoice)?;
        assert_eq!(json, r#"{"reference":"+++090/9337/55493+++"}"#);

        let back: Invoice = serde_json::from_str(r#"{"reference":"090933755493"}"#)?;
        assert_eq!(back.reference.digits(), "090933755493");
        assert!(serde_json::from_str::<Invoice>(r#"{"reference":"090933755494"}"#).is_err());
        Ok(())
    }
}
