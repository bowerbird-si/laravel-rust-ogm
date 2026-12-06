# Cookbook

Tested Rust recipes for invoice references, bank statement matching, Laravel form validation and storing references as text or JSON.

Runnable versions of these recipes are compiled and checked in `crates/laravel-rust-ogm/tests/cookbook.rs`.

## Build the reference for an invoice

An OGM is a 10-digit base plus two check digits. Zero-pad your invoice number to 10 digits and call `Ogm::from_base`, which adds the check digits and uses no randomness, so the same invoice always gets the same reference:

```rust
use laravel_rust_ogm::Ogm;

let invoice_number = 2026001234_u64;
let ogm = Ogm::from_base(&format!("{invoice_number:010}"))?;

assert_eq!(ogm.to_string(), "+++202/6001/23464+++"); // print this on the invoice
assert_eq!(ogm.digits(), "202600123464"); // store this
assert_eq!(ogm.base(), "2026001234");
assert_eq!(ogm.checksum(), 64);
```

`from_base` returns `OgmError::InvalidLength` when the base is not exactly 10 bytes and `OgmError::InvalidCharacters` when it holds anything but ASCII digits. Keep invoice numbers as `u64` formatted with `{:010}` and references as `String` or `Ogm`, never as floats, so leading zeros survive.

## Allocate a random reference with a prefix

`Ogm::generate_with_prefix` keeps your prefix and fills the rest of the base with random digits. A 10-digit prefix leaves nothing random, so the result is deterministic:

```rust
use laravel_rust_ogm::{Ogm, OgmError};

let ogm = Ogm::generate_with_prefix("2026")?;
assert!(ogm.digits().starts_with("2026"));
assert!(Ogm::parse(&ogm.to_string()).is_ok()); // always passes the mod-97 check

assert_eq!(
    Ogm::generate_with_prefix("0909337554")?.digits(),
    "090933755493"
);
assert_eq!(
    Ogm::generate_with_prefix("20x6").unwrap_err(),
    OgmError::InvalidPrefix
);
assert_eq!(
    Ogm::generate_with_prefix("12345678901").unwrap_err(),
    OgmError::PrefixTooLong { max: 10, actual: 11 }
);
```

A prefix shorter than 10 digits does not guarantee a unique reference. Put a unique index on the stored digits and generate again when an insert collides. The prefix is checked for ASCII digits before its length is checked.

## Match references on a bank statement

Statement lines carry references in different shapes. `Ogm::parse` accepts all four common forms and trims ASCII whitespace, and the error tells you why a line failed. `OgmError` is `#[non_exhaustive]`, so a `match` needs a final wildcard arm:

```rust
use laravel_rust_ogm::{Ogm, OgmError};

fn classify(line: &str) -> &'static str {
    match Ogm::parse(line) {
        Ok(_) => "match",
        Err(OgmError::InvalidChecksum { .. }) => "typo: check digits do not match",
        Err(OgmError::InvalidFormat | OgmError::InvalidLength { .. }) => "not an OGM",
        Err(OgmError::InvalidCharacters) => "contains non-digits",
        Err(_) => "rejected",
    }
}

assert_eq!(classify("+++090/9337/55493+++"), "match");
assert_eq!(classify(" 090933755493\n"), "match");
assert_eq!(classify("+++090/9337/55494+++"), "typo: check digits do not match");
assert_eq!(classify("+++09a/9337/55493+++"), "contains non-digits");
assert_eq!(classify("+++090/9337/55493***"), "not an OGM");
assert_eq!(classify("hello"), "not an OGM");
```

Compare references by value: `Ogm` is `Copy`, `Eq`, `Ord` and `Hash`, so `parse(a)? == parse(b)?` ignores formatting differences and you can use an `Ogm` as a `HashMap` key to look up the open invoice.

## Validate a payment form in Laravel for Rust

Put `OgmRule` on a field of a `Validate` struct. `OgmRule::structured()` accepts only `+++…+++` and `***…***`, which is what customers copy from an invoice:

```rust
use laravel::validation::{Rule, Rules, Validate};
use laravel_rust_ogm::OgmRule;
use serde::Serialize;

#[derive(Serialize, Validate)]
struct Payment {
    #[validate(OgmRule::structured())]
    reference: String,
}

let bad = Payment { reference: "+++090/9337/55494+++".to_owned() };
let error = bad.validate().await.unwrap_err();
assert!(error.to_string().contains(
    "The reference field must be a valid Belgian OGM payment reference."
));

// A missing field or blank string passes unless the field is also required;
// pass `rules` to Laravel's validator when validating a dynamic payload:
let rules = Rules::new().field(
    "reference",
    [Rule::required(), Rule::custom(OgmRule::structured())],
);
```

The rule needs the default `laravel` feature. `rule.check("...")` tests a string without the validator. After validation succeeds, call `Ogm::parse` again to get the typed value for storage.

## Store as text, send as JSON

Store `digits()` as fixed-width text, for example `CHAR(12)`, and print the plus form for people. With the default `serde` feature an `Ogm` serializes as `+++XXX/XXXX/XXXXX+++` and deserializes through `Ogm::parse`, so an invalid reference fails deserialization:

```rust
use laravel_rust_ogm::Ogm;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Invoice {
    reference: Ogm,
}

let invoice = Invoice { reference: Ogm::from_digits("090933755493")? };
let json = serde_json::to_string(&invoice)?;
assert_eq!(json, r#"{"reference":"+++090/9337/55493+++"}"#);

let back: Invoice = serde_json::from_str(r#"{"reference":"090933755493"}"#)?;
assert_eq!(back.reference.digits(), "090933755493");
assert!(serde_json::from_str::<Invoice>(r#"{"reference":"090933755494"}"#).is_err());
```

For query strings and form bodies, send the 12 plain digits. A raw `+` in a URL decodes to a space, so a `+++…+++` value must be percent-encoded as `%2B` or sent as digits.

See [Troubleshooting](troubleshooting.md) for every error variant and the check digit rules.
