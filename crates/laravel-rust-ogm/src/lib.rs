//! Generate, parse, validate, and format Belgian structured payment references (OGM/VCS)
//! for Laravel for Rust.
//!
//! A Rust port of [`ruudvdd/ogm`](https://github.com/ruudvdd/ogm) (`0.2.0`).
//! Community package, not affiliated with Laravel.
//!
//! # Accepted input forms
//!
//! [`Ogm::parse`] trims leading and trailing ASCII whitespace (`str::trim_ascii`: space, horizontal tab,
//! newline, form feed, carriage return; a vertical tab is not trimmed) and accepts:
//! - `+++XXX/XXXX/XXXXX+++` (plus-delimited structured format)
//! - `***XXX/XXXX/XXXXX***` (asterisk-delimited structured format)
//! - `XXX/XXXX/XXXXX` (slash-separated format without outer delimiters)
//! - `XXXXXXXXXXXX` (12 plain ASCII digits)
//!
//! For strict PHP-equivalent entry points, use [`Ogm::from_structured`] / [`is_valid_structured`]
//! (`Validator::isValid` in PHP, with the `***...***` bug fixed) and [`Ogm::from_digits`] /
//! [`digits_are_valid`] (`Validator::digitsAreValid` in PHP, requiring ASCII digits).
//!
//! # Quick start
//!
//! ```
//! use laravel_rust_ogm::Ogm;
//!
//! let ogm = Ogm::parse("+++090/9337/55493+++")?;
//! assert_eq!(ogm.digits(), "090933755493");
//! assert_eq!(ogm.to_string(), "+++090/9337/55493+++");
//!
//! let generated = Ogm::generate_with_prefix("2026")?;
//! assert!(generated.digits().starts_with("2026"));
//! # Ok::<(), laravel_rust_ogm::OgmError>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use core::fmt;
use core::str::FromStr;

use rand::Rng;

#[cfg(feature = "laravel")]
pub mod validation;

#[cfg(feature = "laravel")]
pub use validation::{OgmFormat, OgmRule};

/// Errors returned when parsing or generating a Belgian OGM payment reference.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum OgmError {
    /// The input did not have the expected length in bytes.
    #[error("invalid OGM length: expected {expected} bytes, got {actual}")]
    InvalidLength {
        /// Expected length in bytes (12 for a plain reference, 10 for a base).
        expected: usize,
        /// Actual length in bytes.
        actual: usize,
    },

    /// The structured format was invalid (wrong delimiters, mixed `+++`/`***`, or misplaced slashes).
    #[error("invalid OGM format")]
    InvalidFormat,

    /// The input contained characters other than ASCII digits (`0`–`9`).
    #[error("OGM must contain only ASCII digits")]
    InvalidCharacters,

    /// The mod-97 control digits did not match the first 10 digits.
    #[error("invalid OGM checksum: expected {expected:02}, got {actual:02}")]
    InvalidChecksum {
        /// Expected two-digit mod-97 checksum (`01`–`97`).
        expected: u8,
        /// Checksum present in the input.
        actual: u8,
    },

    /// The prefix passed to generation exceeded 10 digits (`TooMuchDigits` in PHP).
    #[error("OGM prefix cannot exceed {max} digits, got {actual}")]
    PrefixTooLong {
        /// Maximum allowed prefix length (`10`).
        max: usize,
        /// Actual prefix length supplied.
        actual: usize,
    },

    /// The prefix passed to generation contained non-ASCII-digit characters.
    #[error("OGM prefix must contain only ASCII digits")]
    InvalidPrefix,
}

/// A validated 12-digit Belgian structured payment reference (OGM/VCS).
///
/// Always holds 12 ASCII digits whose last two digits equal the mod-97 check of the first ten
/// digits (with remainder `0` represented as `97`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ogm {
    digits: [u8; 12],
}

impl Ogm {
    /// Parses an OGM from any of the common input forms.
    ///
    /// Leading and trailing ASCII whitespace is trimmed. Accepts:
    /// - `+++XXX/XXXX/XXXXX+++`
    /// - `***XXX/XXXX/XXXXX***`
    /// - `XXX/XXXX/XXXXX`
    /// - `XXXXXXXXXXXX`
    ///
    /// PHP has no equivalent that cleans its input; this is the lenient entry point, and
    /// [`Ogm::from_structured`] and [`Ogm::from_digits`] are the strict ones.
    ///
    /// Mixed delimiters (such as `+++090/9337/55493***`) are rejected.
    ///
    /// # Errors
    ///
    /// Returns [`OgmError`] if the format, length, characters, or mod-97 checksum is invalid.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// let ogm = Ogm::parse(" 090/9337/55493 ")?;
    /// assert_eq!(ogm, Ogm::from_digits("090933755493")?);
    /// assert!(Ogm::parse("+++090/9337/55493***").is_err());
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    pub fn parse(input: &str) -> Result<Self, OgmError> {
        let trimmed = input.trim_ascii();
        match trimmed.len() {
            20 => Self::from_structured(trimmed),
            14 => Self::from_slashed(trimmed),
            12 => Self::from_digits(trimmed),
            _ => Err(OgmError::InvalidFormat),
        }
    }

    /// Parses a strictly structured OGM (`+++XXX/XXXX/XXXXX+++` or `***XXX/XXXX/XXXXX***`).
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Validator::isValid`, with the upstream bug fixed so that
    /// `***XXX/XXXX/XXXXX***` is accepted and trailing newlines are rejected.
    ///
    /// # Errors
    ///
    /// Returns [`OgmError::InvalidFormat`] for wrong delimiters or slash positions,
    /// [`OgmError::InvalidCharacters`] for non-ASCII digits, or [`OgmError::InvalidChecksum`]
    /// for a mod-97 mismatch.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::{Ogm, OgmError};
    ///
    /// assert_eq!(Ogm::from_structured("***090/9337/55493***")?, Ogm::from_digits("090933755493")?);
    /// assert_eq!(Ogm::from_structured("+++090/9337/55493+++\n").unwrap_err(), OgmError::InvalidFormat);
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    pub fn from_structured(input: &str) -> Result<Self, OgmError> {
        let bytes = input.as_bytes();
        if bytes.len() != 20 {
            return Err(OgmError::InvalidFormat);
        }

        let has_matching_delimiters = (bytes.starts_with(b"+++") && bytes.ends_with(b"+++"))
            || (bytes.starts_with(b"***") && bytes.ends_with(b"***"));
        if !has_matching_delimiters {
            return Err(OgmError::InvalidFormat);
        }
        let inner = &input[3..17];

        Self::from_slashed(inner)
    }

    /// Parses a strictly plain 12-digit OGM (`XXXXXXXXXXXX`).
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Validator::digitsAreValid`, hardened to reject non-ASCII-digit
    /// strings that PHP's `(int)` cast would coerce.
    ///
    /// # Errors
    ///
    /// Returns [`OgmError::InvalidLength`] if `digits.len() != 12`,
    /// [`OgmError::InvalidCharacters`] if any byte is not an ASCII digit, or
    /// [`OgmError::InvalidChecksum`] if the mod-97 check fails.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::{Ogm, OgmError};
    ///
    /// let ogm = Ogm::from_digits("000000000097")?;
    /// assert_eq!(ogm.checksum(), 97); // a remainder of 0 is written as 97
    /// assert_eq!(Ogm::from_digits("abcdefghij97").unwrap_err(), OgmError::InvalidCharacters);
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    pub fn from_digits(digits: &str) -> Result<Self, OgmError> {
        let bytes = digits.as_bytes();
        if bytes.len() != 12 {
            return Err(OgmError::InvalidLength {
                expected: 12,
                actual: bytes.len(),
            });
        }
        if !bytes.iter().all(u8::is_ascii_digit) {
            return Err(OgmError::InvalidCharacters);
        }

        let mut buf = [0u8; 12];
        buf.copy_from_slice(bytes);

        let base_val = parse_u64_digits(&buf[..10]);
        let expected = compute_checksum(base_val);
        let actual = (buf[10] - b'0') * 10 + (buf[11] - b'0');

        if expected != actual {
            return Err(OgmError::InvalidChecksum { expected, actual });
        }

        Ok(Self { digits: buf })
    }

    /// Constructs a valid OGM deterministically from an exact 10-digit base.
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Generator::generate($formatted, $tenDigitPrefix)`.
    ///
    /// # Errors
    ///
    /// Returns [`OgmError::InvalidLength`] if `base.len() != 10`, then
    /// [`OgmError::InvalidCharacters`] if `base` contains non-ASCII digits.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// let ogm = Ogm::from_base("9999999999")?;
    /// assert_eq!(ogm.to_string(), "+++999/9999/99948+++");
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    pub fn from_base(base: &str) -> Result<Self, OgmError> {
        let bytes = base.as_bytes();
        if bytes.len() != 10 {
            return Err(OgmError::InvalidLength {
                expected: 10,
                actual: bytes.len(),
            });
        }
        if !bytes.iter().all(u8::is_ascii_digit) {
            return Err(OgmError::InvalidCharacters);
        }

        let mut base_digits = [0u8; 10];
        base_digits.copy_from_slice(bytes);
        Ok(Self::with_checksum(base_digits))
    }

    /// Generates a random valid OGM.
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Generator::generate()`. The random digits are the port's own: PHP's
    /// seeded `mt_rand` sequence is not reproduced.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// let ogm = Ogm::generate();
    /// assert_eq!(ogm.digits().len(), 12);
    /// assert_eq!(ogm.to_plus_format().parse::<Ogm>()?, ogm);
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn generate() -> Self {
        let mut rng = rand::rng();
        Self::fill_from_prefix(b"", &mut rng)
    }

    /// Generates a valid OGM starting with `prefix` (0 to 10 ASCII digits).
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Generator::generate($formatted, $prefix)`. The digits after the
    /// prefix are random, and they are the port's own: PHP's seeded `mt_rand` sequence is not reproduced.
    ///
    /// Non-ASCII-digit characters are checked before length, returning
    /// [`OgmError::InvalidPrefix`] if any character is not an ASCII digit and
    /// [`OgmError::PrefixTooLong`] if `prefix.len() > 10`. In PHP a prefix with a
    /// leading space or a negative int is coerced into the reference (` 12345678939`,
    /// `-123456789-39`); Rust rejects both with `InvalidPrefix`.
    ///
    /// # Errors
    ///
    /// Returns [`OgmError::InvalidPrefix`] or [`OgmError::PrefixTooLong`].
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::{Ogm, OgmError};
    ///
    /// let ogm = Ogm::generate_with_prefix("2026")?;
    /// assert!(ogm.digits().starts_with("2026"));
    /// // Nothing is left to chance: the result is PHP's.
    /// assert_eq!(Ogm::generate_with_prefix("0909337554")?.digits(), "090933755493");
    /// assert_eq!(Ogm::generate_with_prefix(" 123").unwrap_err(), OgmError::InvalidPrefix);
    /// assert_eq!(Ogm::generate_with_prefix("12345678901").unwrap_err(), OgmError::PrefixTooLong { max: 10, actual: 11 });
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    pub fn generate_with_prefix(prefix: &str) -> Result<Self, OgmError> {
        let mut rng = rand::rng();
        Self::generate_with_rng(prefix, &mut rng)
    }

    pub(crate) fn generate_with_rng<R: Rng + ?Sized>(prefix: &str, rng: &mut R) -> Result<Self, OgmError> {
        if !prefix.bytes().all(|b| b.is_ascii_digit()) {
            return Err(OgmError::InvalidPrefix);
        }
        if prefix.len() > 10 {
            return Err(OgmError::PrefixTooLong {
                max: 10,
                actual: prefix.len(),
            });
        }
        Ok(Self::fill_from_prefix(prefix.as_bytes(), rng))
    }

    /// Fills the remaining base digits after a validated prefix (`len <= 10`, ASCII digits)
    /// using `rng` and appends the mod-97 checksum.
    fn fill_from_prefix<R: Rng + ?Sized>(prefix: &[u8], rng: &mut R) -> Self {
        let mut base = [0u8; 10];
        base[..prefix.len()].copy_from_slice(prefix);
        for slot in &mut base[prefix.len()..] {
            *slot = b'0' + rng.random_range(0..10u8);
        }
        Self::with_checksum(base)
    }
    /// Completes a 10-digit base with its mod-97 check digits.
    fn with_checksum(base: [u8; 10]) -> Self {
        let mut digits = [0u8; 12];
        digits[..10].copy_from_slice(&base);
        let checksum = compute_checksum(parse_u64_digits(&base));
        digits[10] = b'0' + checksum / 10;
        digits[11] = b'0' + checksum % 10;
        Self { digits }
    }

    /// Returns the 12 plain ASCII digits (`XXXXXXXXXXXX`).
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Generator::generate(false)`.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// let ogm = Ogm::from_base("0909337554")?;
    /// assert_eq!(ogm.digits(), "090933755493");
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn digits(&self) -> &str {
        // Invariant: every constructor only stores ASCII digits, so this cannot fail.
        match core::str::from_utf8(&self.digits) {
            Ok(digits) => digits,
            Err(_) => unreachable!("an Ogm always holds ASCII digits"),
        }
    }

    /// Returns the first 10 base digits without the two-digit checksum.
    ///
    /// Rust-only: PHP has no equivalent. [`Ogm::from_base`] is the inverse.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// let ogm = Ogm::from_digits("090933755493")?;
    /// assert_eq!(ogm.base(), "0909337554");
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn base(&self) -> &str {
        &self.digits()[..10]
    }

    /// Returns the two-digit mod-97 checksum (`1..=97`).
    ///
    /// Rust-only: PHP has no equivalent. A remainder of 0 is written as 97.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// assert_eq!(Ogm::from_digits("090933755493")?.checksum(), 93);
    /// assert_eq!(Ogm::from_base("0000000000")?.checksum(), 97);
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn checksum(&self) -> u8 {
        (self.digits[10] - b'0') * 10 + (self.digits[11] - b'0')
    }

    /// Formats the OGM with plus delimiters: `+++XXX/XXXX/XXXXX+++`.
    ///
    /// PHP equivalent: `Ruudvdd\OGM\Generator::generate(true)`. This is also the `Display` form.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// let ogm = Ogm::from_digits("090933755493")?;
    /// assert_eq!(ogm.to_plus_format(), "+++090/9337/55493+++");
    /// assert_eq!(ogm.to_string(), ogm.to_plus_format());
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn to_plus_format(&self) -> String {
        let d = self.digits();
        format!("+++{}/{}/{}+++", &d[0..3], &d[3..7], &d[7..12])
    }

    /// Formats the OGM with asterisk delimiters: `***XXX/XXXX/XXXXX***`.
    ///
    /// Rust-only: PHP's generator only produces the plus form.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// assert_eq!(Ogm::from_digits("090933755493")?.to_asterisk_format(), "***090/9337/55493***");
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn to_asterisk_format(&self) -> String {
        let d = self.digits();
        format!("***{}/{}/{}***", &d[0..3], &d[3..7], &d[7..12])
    }

    /// Formats the OGM with slashes and no outer delimiters: `XXX/XXXX/XXXXX`.
    ///
    /// Rust-only: PHP has no equivalent.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::Ogm;
    ///
    /// assert_eq!(Ogm::from_digits("090933755493")?.to_slash_format(), "090/9337/55493");
    /// # Ok::<(), laravel_rust_ogm::OgmError>(())
    /// ```
    #[must_use]
    pub fn to_slash_format(&self) -> String {
        let d = self.digits();
        format!("{}/{}/{}", &d[0..3], &d[3..7], &d[7..12])
    }

    fn from_slashed(input: &str) -> Result<Self, OgmError> {
        let bytes = input.as_bytes();
        if bytes.len() != 14 || bytes[3] != b'/' || bytes[8] != b'/' {
            return Err(OgmError::InvalidFormat);
        }

        let mut plain = [0u8; 12];
        plain[0..3].copy_from_slice(&bytes[0..3]);
        plain[3..7].copy_from_slice(&bytes[4..8]);
        plain[7..12].copy_from_slice(&bytes[9..14]);

        if !plain.iter().all(u8::is_ascii_digit) {
            return Err(OgmError::InvalidCharacters);
        }

        let s = core::str::from_utf8(&plain).map_err(|_| OgmError::InvalidCharacters)?;
        Self::from_digits(s)
    }
}

impl fmt::Display for Ogm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let d = self.digits();
        write!(f, "+++{}/{}/{}+++", &d[0..3], &d[3..7], &d[7..12])
    }
}

impl fmt::Debug for Ogm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ogm(\"{self}\")")
    }
}

impl FromStr for Ogm {
    type Err = OgmError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Ogm {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_plus_format())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Ogm {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// Returns `true` if `input` is a valid OGM in any accepted form (see [`Ogm::parse`]).
///
/// Rust-only: PHP has no equivalent that cleans its input. Use
/// [`is_valid_structured`] for PHP's `Validator::isValid` and [`digits_are_valid`]
/// for its `Validator::digitsAreValid`.
///
/// # Example
///
/// ```
/// use laravel_rust_ogm::is_valid;
///
/// assert!(is_valid(" +++090/9337/55493+++ "));
/// assert!(is_valid("090933755493"));
/// assert!(!is_valid("+++090/9337/55493***"));
/// ```
#[must_use]
pub fn is_valid(input: &str) -> bool {
    Ogm::parse(input).is_ok()
}

/// Returns `true` if `input` is a valid strictly structured OGM (`+++XXX/XXXX/XXXXX+++` or
/// `***XXX/XXXX/XXXXX***`).
///
/// PHP equivalent: `Ruudvdd\OGM\Validator::isValid`, with the `***...***` bug fixed.
///
/// # Example
///
/// ```
/// use laravel_rust_ogm::is_valid_structured;
///
/// assert!(is_valid_structured("+++090/9337/55493+++"));
/// assert!(is_valid_structured("***090/9337/55493***"));
/// assert!(!is_valid_structured("090933755493"));
/// ```
#[must_use]
pub fn is_valid_structured(input: &str) -> bool {
    Ogm::from_structured(input).is_ok()
}

/// Returns `true` if `input` is a valid plain 12-digit OGM.
///
/// PHP equivalent: `Ruudvdd\OGM\Validator::digitsAreValid`, requiring ASCII digits.
///
/// # Example
///
/// ```
/// use laravel_rust_ogm::digits_are_valid;
///
/// assert!(digits_are_valid("090933755493"));
/// assert!(!digits_are_valid("abcdefghij97")); // PHP's (int) cast lets this pass
/// ```
#[must_use]
pub fn digits_are_valid(input: &str) -> bool {
    Ogm::from_digits(input).is_ok()
}

fn parse_u64_digits(bytes: &[u8]) -> u64 {
    let mut acc: u64 = 0;
    for &b in bytes {
        acc = acc * 10 + u64::from(b - b'0');
    }
    acc
}

fn compute_checksum(base: u64) -> u8 {
    let rem = (base % 97) as u8;
    if rem == 0 { 97 } else { rem }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    #[test]
    fn invalid_checksum_names_both_check_digits() {
        assert_eq!(
            Ogm::from_digits("090933755494").unwrap_err(),
            OgmError::InvalidChecksum {
                expected: 93,
                actual: 94,
            }
        );
    }

    #[test]
    fn parse_accepts_common_forms() {
        let a = Ogm::parse("+++090/9337/55493+++").unwrap();
        let b = Ogm::parse("***090/9337/55493***").unwrap();
        let c = Ogm::parse("090/9337/55493").unwrap();
        let d = Ogm::parse("090933755493").unwrap();
        let e = Ogm::parse("  +++090/9337/55493+++ \n").unwrap();

        assert_eq!(a, b);
        assert_eq!(b, c);
        assert_eq!(c, d);
        assert_eq!(d, e);
        assert_eq!(a.digits(), "090933755493");
        assert_eq!(a.base(), "0909337554");
        assert_eq!(a.checksum(), 93);
        assert_eq!(a.to_plus_format(), "+++090/9337/55493+++");
        assert_eq!(a.to_asterisk_format(), "***090/9337/55493***");
        assert_eq!(a.to_slash_format(), "090/9337/55493");
    }

    #[test]
    fn generate_with_prefix_error_precedence() {
        assert_eq!(
            Ogm::generate_with_prefix("abcdefghijk"),
            Err(OgmError::InvalidPrefix)
        );
        assert_eq!(
            Ogm::generate_with_prefix("12345678901"),
            Err(OgmError::PrefixTooLong { max: 10, actual: 11 })
        );
    }

    #[test]
    fn generate_with_rng_fills_exact_digits_from_rng() {
        // Known-answer test: StdRng::seed_from_u64(1) draws a deterministic stream, so a broken
        // fill (such as always writing '0') fails immediately.
        let mut rng = StdRng::seed_from_u64(1);
        let ogm = Ogm::generate_with_rng("0012", &mut rng).unwrap();
        let expected_base = {
            let mut r = StdRng::seed_from_u64(1);
            let mut s = String::from("0012");
            for _ in 0..6 {
                s.push(char::from(b'0' + r.random_range(0..10u8)));
            }
            s
        };
        let base_num: u64 = expected_base.parse().unwrap();
        let check = match (base_num % 97) as u8 {
            0 => 97,
            r => r,
        };
        let expected = format!("{expected_base}{check:02}");
        assert_eq!(ogm.digits(), expected);
        assert_ne!(&ogm.digits()[4..10], "000000");
    }

    #[test]
    fn from_base_errors_and_matches_php() {
        assert_eq!(
            Ogm::from_base("123456789x").unwrap_err(),
            OgmError::InvalidCharacters
        );
        assert_eq!(
            Ogm::from_base("123456789").unwrap_err(),
            OgmError::InvalidLength {
                expected: 10,
                actual: 9
            }
        );
        // Length is checked before characters, matching `from_digits`.
        assert_eq!(
            Ogm::from_base("1234567890x").unwrap_err(),
            OgmError::InvalidLength {
                expected: 10,
                actual: 11
            }
        );
        assert_eq!(Ogm::from_base("0909337554").unwrap().digits(), "090933755493");
        assert_eq!(Ogm::from_base("0000000000").unwrap().digits(), "000000000097");
        assert_eq!(Ogm::from_base("0000000001").unwrap().digits(), "000000000101");
        assert_eq!(Ogm::from_base("9999999999").unwrap().digits(), "999999999948");
    }

    #[test]
    fn generate_produces_varied_valid_references() {
        let samples: Vec<Ogm> = (0..16).map(|_| Ogm::generate()).collect();
        let unique: std::collections::HashSet<&str> = samples.iter().map(Ogm::digits).collect();
        assert!(unique.len() > 1, "Ogm::generate() returned identical values");
        for ogm in &samples {
            let base: u64 = ogm.base().parse().unwrap();
            let expected = match (base % 97) as u8 {
                0 => 97,
                r => r,
            };
            assert_eq!(ogm.checksum(), expected);
        }
    }
    #[cfg(feature = "serde")]
    #[test]
    fn serde_round_trip_validates() {
        let ogm = Ogm::parse("090933755493").unwrap();
        let json = serde_json::to_string(&ogm).unwrap();
        assert_eq!(json, "\"+++090/9337/55493+++\"");
        let back: Ogm = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ogm);

        let err = serde_json::from_str::<Ogm>("\"+++090/9337/55494+++\"");
        assert!(err.is_err());
    }
}
