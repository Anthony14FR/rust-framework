use std::cell::Cell;
use std::sync::LazyLock;

use email_address::EmailAddress;
use regex::Regex;
use url::{SyntaxViolation, Url};

// Zero-width joiners are allowed only between non-ASCII characters, where emoji sequences and
// some scripts need them. IDNA also checks where they may appear in a domain.
static NON_PRINTING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"[\p{Cc}\p{Cf}\p{Co}--\x{200C}\x{200D}]",
        r"|(?:^|[\x00-\x7F])[\x{200C}\x{200D}]",
        r"|[\x{200C}\x{200D}](?:[\x00-\x7F]|$)",
    ))
    .expect("valid non-printing pattern")
});

pub fn valid_email(value: &str) -> bool {
    if NON_PRINTING.is_match(value) {
        return false;
    }
    let Some((local, domain)) = value.rsplit_once('@') else {
        return false;
    };
    let quoted = local.starts_with('"') && local.ends_with('"');
    if local.len() > 64 || (!quoted && local.chars().any(|c| c.is_whitespace() || matches!(c, '(' | ')'))) {
        return false;
    }
    let Ok(domain) = idna::domain_to_ascii_strict(domain) else {
        return false;
    };
    if local.len() + 1 + domain.len() > 254 || domain.ends_with('.') {
        return false;
    }

    let local: String = local.chars().map(|c| if c.is_ascii() { c } else { 'a' }).collect();
    EmailAddress::is_valid_local_part(&local)
}

pub(super) fn valid_url(value: &str, schemes: &[impl AsRef<str>]) -> bool {
    if NON_PRINTING.is_match(value) || value.chars().any(|c| c.is_whitespace() || c == '\\') {
        return false;
    }
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    if !schemes
        .iter()
        .any(|allowed| scheme.eq_ignore_ascii_case(allowed.as_ref()))
        || rest.split(['/', '?', '#']).next().is_none_or(str::is_empty)
    {
        return false;
    }

    let violation = Cell::new(false);
    let on_violation = |kind| {
        if kind != SyntaxViolation::EmbeddedCredentials {
            violation.set(true);
        }
    };
    Url::options()
        .syntax_violation_callback(Some(&on_violation))
        .parse(value)
        .is_ok_and(|url| url.has_host() && !violation.get())
}
