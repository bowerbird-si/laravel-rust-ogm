# Troubleshooting

Look up every `OgmError` variant, the mod-97 check digit rules, how whitespace and delimiters are handled, and fixes for common validation problems.

## Error reference

`OgmError` is `#[non_exhaustive]`: add a wildcard arm when you `match` on it.

| Variant | Message | Raised by | Fix |
| --- | --- | --- | --- |
| `InvalidLength { expected, actual }` | `invalid OGM length: expected 12 bytes, got 11` | `from_digits` (expects 12 bytes), `from_base` (expects 10) | Pass exactly 12 digits to `from_digits` and exactly 10 to `from_base` |
| `InvalidFormat` | `invalid OGM format` | `parse` when the trimmed input is not 20, 14 or 12 bytes long; `from_structured` and the slash form for wrong delimiters or misplaced slashes | Use one of the four shapes below |
| `InvalidCharacters` | `OGM must contain only ASCII digits` | Any constructor when a digit position holds another character | Strip letters, spaces and other separators before parsing |
| `InvalidChecksum { expected, actual }` | `invalid OGM checksum: expected 93, got 94` | Every parser, after the shape is right | Re-check the reference for a typo; `expected` is the check that the first ten digits require |
| `PrefixTooLong { max, actual }` | `OGM prefix cannot exceed 10 digits, got 11` | `generate_with_prefix` with more than 10 bytes | Use a prefix of 10 digits or fewer |
| `InvalidPrefix` | `OGM prefix must contain only ASCII digits` | `generate_with_prefix` with any non-digit, including spaces and a minus sign | Pass digits only |

## The four accepted shapes

| Shape | Length in bytes | Accepted by |
| --- | --- | --- |
| `+++XXX/XXXX/XXXXX+++` | 20 | `parse`, `from_structured`, `OgmRule::new()`, `OgmRule::structured()` |
| `***XXX/XXXX/XXXXX***` | 20 | `parse`, `from_structured`, `OgmRule::new()`, `OgmRule::structured()` |
| `XXX/XXXX/XXXXX` | 14 | `parse`, `OgmRule::new()` |
| `XXXXXXXXXXXX` | 12 | `parse`, `from_digits`, `OgmRule::new()`, `OgmRule::plain()` |

`parse` picks the parser from the trimmed length. Any other length returns `InvalidFormat`, not `InvalidLength`: `+++090/9337/5549+++` (19 bytes) fails with `InvalidFormat`. Only `from_digits` and `from_base` report `InvalidLength`.

## Check digits: remainder 0 is `97`, never `00`

The last two digits are the first ten digits modulo 97. When the remainder is 0 the check is written `97`, so `00` is never a valid check:

```rust
use laravel_rust_ogm::{Ogm, OgmError};

assert_eq!(Ogm::from_base("0000000097")?.digits(), "000000009797");
assert_eq!(Ogm::from_digits("000000000097")?.checksum(), 97);
assert_eq!(
    Ogm::from_digits("000000000000").unwrap_err(),
    OgmError::InvalidChecksum { expected: 97, actual: 0 }
);
```

If another system computes the check digits, make sure it also uses 97 for a zero remainder. `checksum()` returns a value from 1 to 97 and `OgmError::InvalidChecksum` shows `expected` as the check the base requires.

## Whitespace and delimiters

- `Ogm::parse`, `FromStr`, `is_valid`, `OgmFormat::Any` and the serde `Deserialize` impl trim leading and trailing ASCII space, tab, line feed, form feed and carriage return.
- A vertical tab and Unicode whitespace such as a non-breaking space are not trimmed and make the input fail with `InvalidFormat` or `InvalidCharacters`.
- `from_structured`, `from_digits`, `is_valid_structured`, `digits_are_valid` and the `Structured` and `Plain` rule modes trim nothing, so a trailing newline fails. Trim first, or use `parse`.
- Both delimiters at the start and end must match: `+++090/9337/55493***` is `InvalidFormat`.
- Spaces, dots or hyphens inside the reference (`090 9337 55493`, `090-9337-55493`) are rejected. Normalize them before you call `parse`.
- Digits must be ASCII. Fullwidth and other Unicode digits fail.

## Common problems

### A valid reference is rejected after a round trip through a number

An OGM can start with zeros. Reading `090933755493` as an integer or float drops the leading zero and the 12 digits become 11. Keep references as `String`, text or `Ogm` values and format invoice numbers with `{:010}` before `Ogm::from_base`.

### `OgmRule` lets a blank field through

Following Laravel's convention, a missing field and a blank string pass the rule. Add `Rule::required()` before the rule with the `Rules` builder, or use a `required` check in your own form code, when the reference is mandatory.

### `OgmRule` rejects a JSON number

Non-string values fail with "The reference field must be a valid Belgian OGM payment reference." Send the reference as a JSON string.

### `OgmRule` does not exist

The rule needs the `laravel` feature, which is on by default. If you set `default-features = false`, re-enable it with `features = ["laravel"]`. The same applies to `serde` for `Serialize` and `Deserialize`.

### Two generated references collide

`generate_with_prefix` draws the digits after the prefix at random, so a prefix shorter than 10 digits does not guarantee uniqueness, and a long prefix leaves few possible references. Keep a unique index on the stored digits and generate again on a collision, or build references from invoice numbers with `from_base`.

### The result differs from PHP for a short prefix

The random digits are the port's own: PHP's seeded `mt_rand` sequence is not reproduced. With a 10-digit prefix the reference matches PHP exactly. See [Migrating from PHP](migrating-from-php.md).
