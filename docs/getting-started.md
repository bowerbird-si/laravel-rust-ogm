# Getting started

This page shows how to install laravel-rust-ogm, parse and generate OGM references, and validate request input.

## Install

```toml
[dependencies]
laravel-rust-ogm = { git = "https://github.com/bowerbird-si/laravel-rust-ogm" }
```

The default features are `laravel` (the `OgmRule` validation rule) and `serde`. Outside a Laravel for Rust
app, turn them off; `Ogm`, `OgmError` and the `is_valid*` helpers still work:

```toml
[dependencies]
laravel-rust-ogm = { git = "https://github.com/bowerbird-si/laravel-rust-ogm", default-features = false }
```

## Parse

`Ogm::parse` trims leading and trailing ASCII whitespace and accepts four forms:

```rust
use laravel_rust_ogm::Ogm;

for input in [
    "+++090/9337/55493+++",
    "***090/9337/55493***",
    "090/9337/55493",
    "090933755493",
] {
    assert_eq!(Ogm::parse(input)?.digits(), "090933755493");
}
# Ok::<(), laravel_rust_ogm::OgmError>(())
```

Mixed delimiters (`+++…***`) are rejected. `"…".parse::<Ogm>()` and `is_valid` use the same rules.

To accept one form only, use the strict constructors. They trim nothing:

| Call | Accepts |
| --- | --- |
| `Ogm::from_structured`, `is_valid_structured` | `+++XXX/XXXX/XXXXX+++` or `***XXX/XXXX/XXXXX***` |
| `Ogm::from_digits`, `digits_are_valid` | exactly 12 ASCII digits |

Errors are `OgmError` values: `InvalidFormat`, `InvalidLength`, `InvalidCharacters` or
`InvalidChecksum { expected, actual }`.

## Format

```rust
use laravel_rust_ogm::Ogm;

let ogm = Ogm::parse("090933755493")?;
assert_eq!(ogm.to_string(), "+++090/9337/55493+++"); // same as to_plus_format()
assert_eq!(ogm.to_asterisk_format(), "***090/9337/55493***");
assert_eq!(ogm.to_slash_format(), "090/9337/55493");
assert_eq!(ogm.base(), "0909337554");
assert_eq!(ogm.checksum(), 93);
# Ok::<(), laravel_rust_ogm::OgmError>(())
```

With the `serde` feature, an `Ogm` serializes as `+++XXX/XXXX/XXXXX+++` and deserializes through
`Ogm::parse`, so invalid references fail deserialization.

## Generate

```rust
use laravel_rust_ogm::Ogm;

let random = Ogm::generate();
let prefixed = Ogm::generate_with_prefix("2026")?; // 0 to 10 ASCII digits
let fixed = Ogm::from_base("0909337554")?;          // exactly 10 digits, no randomness
assert_eq!(fixed.digits(), "090933755493");
# Ok::<(), laravel_rust_ogm::OgmError>(())
```

`generate_with_prefix` returns `OgmError::InvalidPrefix` for a non-digit character and
`OgmError::PrefixTooLong` for more than 10 digits.

## Validate request input

With the `laravel` feature, `OgmRule` works with the `Validate` derive:

```rust
use laravel::validation::Validate;
use laravel_rust_ogm::OgmRule;
use serde::Serialize;

#[derive(Serialize, Validate)]
struct Payment {
    #[validate(OgmRule::new())]
    reference: String,
}
```

| Constructor | Mode | Accepts |
| --- | --- | --- |
| `OgmRule::new()` | `OgmFormat::Any` | every form `Ogm::parse` accepts |
| `OgmRule::structured()` | `OgmFormat::Structured` | `+++…+++` and `***…***` |
| `OgmRule::plain()` | `OgmFormat::Plain` | 12 digits |

`OgmRule::new().with_format(OgmFormat::Plain)` sets the mode explicitly, and `rule.check(value)` tests a
string without the validator.

The rule follows Laravel's usual behaviour: a missing field or a blank string passes unless the field is
also `required`. Non-blank invalid strings and non-string values fail. With the `Rules` builder:

```rust
use laravel::validation::{Rule, Rules};
use laravel_rust_ogm::OgmRule;

let rules = Rules::new().field("reference", [Rule::required(), Rule::custom(OgmRule::new())]);
```

The error message is "The reference field must be a valid Belgian OGM payment reference."
