//! Laravel for Rust validation rule for Belgian OGM payment references.

use laravel::validation::{Field, InputValue, RuleError, ValidationRule};

use crate::{digits_are_valid, is_valid, is_valid_structured};

/// Controls which input forms [`OgmRule`] accepts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum OgmFormat {
    /// Accepts any form supported by [`crate::Ogm::parse`]: `+++XXX/XXXX/XXXXX+++`,
    /// `***XXX/XXXX/XXXXX***`, `XXX/XXXX/XXXXX`, and plain 12-digit strings.
    #[default]
    Any,
    /// Accepts only strictly structured references (`+++XXX/XXXX/XXXXX+++` or
    /// `***XXX/XXXX/XXXXX***`).
    Structured,
    /// Accepts only plain 12-digit strings (`XXXXXXXXXXXX`).
    Plain,
}

/// Laravel for Rust validation rule that checks Belgian OGM payment references.
///
/// Rust-only: the PHP package has no Laravel integration. It defaults to [`OgmFormat::Any`]. Following
/// Laravel's standard validation convention, missing fields and blank strings are skipped unless combined
/// with `required`; non-blank invalid strings and non-string values fail validation.
///
/// # Example
///
/// ```
/// use laravel_rust_ogm::{OgmFormat, OgmRule};
///
/// let any_rule = OgmRule::new();
/// let structured_rule = OgmRule::structured();
/// let plain_rule = OgmRule::plain();
/// assert_eq!(any_rule.format(), OgmFormat::Any);
/// assert_eq!(structured_rule.format(), OgmFormat::Structured);
/// assert_eq!(plain_rule.format(), OgmFormat::Plain);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OgmRule {
    format: OgmFormat,
}

impl OgmRule {
    /// Creates a rule accepting any common OGM form ([`OgmFormat::Any`]).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            format: OgmFormat::Any,
        }
    }

    /// Creates a rule accepting only strictly structured OGMs ([`OgmFormat::Structured`]).
    #[must_use]
    pub const fn structured() -> Self {
        Self {
            format: OgmFormat::Structured,
        }
    }

    /// Creates a rule accepting only plain 12-digit OGMs ([`OgmFormat::Plain`]).
    #[must_use]
    pub const fn plain() -> Self {
        Self {
            format: OgmFormat::Plain,
        }
    }

    /// Configures the accepted [`OgmFormat`].
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::{OgmFormat, OgmRule};
    ///
    /// let rule = OgmRule::new().with_format(OgmFormat::Plain);
    /// assert_eq!(rule.format(), OgmFormat::Plain);
    /// ```
    pub const fn with_format(mut self, format: OgmFormat) -> Self {
        self.format = format;
        self
    }

    /// Returns the configured [`OgmFormat`].
    #[must_use]
    pub const fn format(&self) -> OgmFormat {
        self.format
    }

    /// Checks a string value directly, without a validator, using this rule's format.
    ///
    /// Rust-only: PHP has no equivalent.
    ///
    /// # Example
    ///
    /// ```
    /// use laravel_rust_ogm::OgmRule;
    ///
    /// assert!(OgmRule::new().check("090/9337/55493"));
    /// assert!(!OgmRule::structured().check("090/9337/55493"));
    /// assert!(OgmRule::structured().check("+++090/9337/55493+++"));
    /// assert!(OgmRule::plain().check("090933755493"));
    /// assert!(!OgmRule::plain().check("+++090/9337/55493+++"));
    /// ```
    pub fn check(&self, value: &str) -> bool {
        match self.format {
            OgmFormat::Any => is_valid(value),
            OgmFormat::Structured => is_valid_structured(value),
            OgmFormat::Plain => digits_are_valid(value),
        }
    }
}

impl ValidationRule for OgmRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let valid = field
            .value
            .and_then(InputValue::as_str)
            .is_some_and(|value| self.check(value));

        if valid {
            Ok(())
        } else {
            Err(RuleError::invalid(format!(
                "The {} field must be a valid Belgian OGM payment reference.",
                field.name
            )))
        }
    }
}
