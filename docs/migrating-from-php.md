# Migrating from PHP

This page maps each ruudvdd/ogm call to its Rust equivalent and lists where the Rust behaviour differs on purpose.

## Calls

| PHP | Rust |
| --- | --- |
| `(new Generator)->generate()` | `Ogm::generate().digits()` |
| `(new Generator)->generate(true)` | `Ogm::generate().to_string()` |
| `(new Generator)->generate(false, '2026')` | `Ogm::generate_with_prefix("2026")?.digits()` |
| `(new Generator)->generate(true, '0909337554')` | `Ogm::from_base("0909337554")?.to_string()` |
| `TooMuchDigits` exception | `Err(OgmError::PrefixTooLong { .. })` |
| `(new Validator)->isValid($ogm)` | `is_valid_structured(ogm)` or `Ogm::from_structured(ogm)` |
| `(new Validator)->digitsAreValid($number)` | `digits_are_valid(number)` or `Ogm::from_digits(number)` |
| none | `Ogm::parse(input)` / `is_valid(input)`: any of the four forms, whitespace trimmed |
| `bin/ogm generate [-c] [PREFIX]` | no CLI; call `Ogm::generate_with_prefix` |
| `bin/ogm validate [-c] OGM` | no CLI; call `is_valid` or `Ogm::parse` |

Rust returns an `Ogm` value instead of a string. Keep it as the type in your own code and format it
when you display or store it.

## Differences

Each one is a `diverged` row in the package's `parity.toml`.

- **`***XXX/XXXX/XXXXX***` is valid.** PHP's `isValid` rejects it because of a `str_replace` bug, although
  its docs list both delimiters. Rust accepts both.
- **No trailing newline in strict mode.** PHP's regex `$` matches before a final `\n`, so PHP accepts
  `"+++090/9337/55493+++\n"`. `from_structured` rejects it; `Ogm::parse` trims it.
- **Only ASCII digits.** PHP's `digitsAreValid` casts with `(int)`, so `abcdefghij97` passes. Rust
  returns `OgmError::InvalidCharacters`.
- **Prefix type.** PHP takes a string, int or `null` and fails at run time for anything else. Rust takes
  `&str`, and a non-digit character returns `OgmError::InvalidPrefix`. Use `Ogm::generate()` for no prefix.
- **No CLI.** The crate is a library only.
