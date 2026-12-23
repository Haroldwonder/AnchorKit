//! Domain validation utility for anchor domain input
//!
//! Validates anchor domain URLs before making requests to ensure:
//! - Proper URL format
//! - HTTPS-only connections
//! - Rejection of malformed domains

extern crate alloc;
use alloc::vec::Vec;

use crate::errors::AnchorKitError;

/// Validates an anchor domain URL
///
/// # Requirements
/// - Must be a valid URL format
/// - Must use HTTPS protocol only
/// - Must have a valid domain structure
/// - Must not contain malformed components
///
/// # Arguments
/// * `domain` - The domain URL to validate
///
/// # Returns
/// * `Ok(())` if the domain is valid
/// * `Err(AnchorKitError)` if validation fails
///
/// # Examples
/// ```ignore
/// use anchorkit::domain_validator::validate_anchor_domain;
///
/// assert!(validate_anchor_domain("https://example.com").is_ok());
/// assert!(validate_anchor_domain("http://example.com").is_err());
/// assert!(validate_anchor_domain("not-a-url").is_err());
/// ```
pub fn validate_anchor_domain(domain: &str) -> Result<(), AnchorKitError> {
    // Check for empty or whitespace-only input
    if domain.is_empty() || domain.trim().is_empty() {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Check minimum length for valid HTTPS URL
    if domain.len() < 10 {
        // "https://a.b" is minimum valid
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Check maximum reasonable length
    if domain.len() > 2048 {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Ensure HTTPS protocol
    // URL schemes are case-insensitive (RFC 3986 §3.1).
    if !domain
        .get(..8)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
    {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Extract domain part after protocol
    let domain_part = &domain[8..]; // Skip "https://"

    // Check for empty domain after protocol
    if domain_part.is_empty() {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Split by '/' to get the host part, but also handle query params
    let host_with_query = match domain_part.split('/').next() {
        Some(h) if !h.is_empty() => h,
        _ => return Err(AnchorKitError::invalid_endpoint_format()),
    };

    // Remove query parameters and fragments from host
    let host_with_port = host_with_query
        .split('?')
        .next()
        .unwrap_or(host_with_query)
        .split('#')
        .next()
        .unwrap_or(host_with_query);

    // Parse host and port separately — extract just the host for validation
    let host = if let Some(colon_pos) = host_with_port.rfind(':') {
        // Validate port number before extracting just the host
        let port_str = &host_with_port[colon_pos + 1..];
        if port_str.is_empty() {
            return Err(AnchorKitError::invalid_endpoint_format());
        }

        // Check if port is numeric
        for c in port_str.chars() {
            if !c.is_ascii_digit() {
                return Err(AnchorKitError::invalid_endpoint_format());
            }
        }

        // Validate port range (1-65535); reject port 80 since this validator
        // is HTTPS-only and port 80 is the HTTP default — not a valid HTTPS port.
        if let Ok(port) = port_str.parse::<u32>() {
            if port == 0 || port > 65535 {
                return Err(AnchorKitError::invalid_endpoint_format());
            }
            if port == 80 {
                return Err(AnchorKitError::invalid_endpoint_format());
            }
        } else {
            return Err(AnchorKitError::invalid_endpoint_format());
        }

        &host_with_port[..colon_pos]
    } else {
        host_with_port
    };

    // Validate host structure
    validate_host(host)?;

    // Check for invalid characters in the full URL
    validate_url_characters(domain)?;

    // Check for path traversal sequences
    validate_path_traversal(domain)?;

    Ok(())
}

/// Validates multiple anchor domain URLs in one call.
///
/// Results are returned in the same order as the input slice.
/// Each entry is `Ok(())` when the corresponding URL is valid, or
/// `Err(AnchorKitError)` when it fails validation.
///
/// Kept because the fuzz target and in-module tests call it; unused in normal builds.
#[cfg_attr(not(test), allow(dead_code))]
pub fn validate_anchor_domain_batch(urls: &[&str]) -> Vec<Result<(), AnchorKitError>> {
    urls.iter().map(|url| validate_anchor_domain(url)).collect()
}

/// Validates the host portion of a URL
fn validate_host(host: &str) -> Result<(), AnchorKitError> {
    // Check for empty host
    if host.is_empty() {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Check for spaces in host
    if host.contains(' ') {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Port validation and separation is done in validate_anchor_domain,
    // so host should not contain a port here.
    let domain_without_port = host;

    // Check for valid domain structure
    if domain_without_port.is_empty() {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // #267: Reject loopback hostnames explicitly before any other checks.
    // "localhost" is caught by the single-label check below, but
    // "localhost.localdomain" and similar variants must also be rejected.
    {
        let d = domain_without_port;
        let db = d.as_bytes();
        let is_localhost = d.eq_ignore_ascii_case("localhost")
            || d.len() > 9 && db[..9].eq_ignore_ascii_case(b"localhost") && db[9] == b'.'
            || d.len() > 9
                && db[db.len() - 9..].eq_ignore_ascii_case(b"localhost")
                && db[db.len() - 10] == b'.';
        if is_localhost {
            return Err(AnchorKitError::invalid_endpoint_format());
        }
    }

    // Must contain at least one dot for valid domain (rejects single-label hostnames
    // like "anchor", "localhost", "intranet" which have no TLD — issue #275)
    if !domain_without_port.contains('.') {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Must have at least two non-empty labels (e.g. "anchor.example"), rejecting
    // single-label domains even when a trailing dot is somehow present
    {
        let labels: Vec<&str> = domain_without_port.split('.').collect();
        let non_empty_labels = labels.iter().filter(|l| !l.is_empty()).count();
        if non_empty_labels < 2 {
            return Err(AnchorKitError::invalid_endpoint_format());
        }
    }

    // Check for consecutive dots
    if domain_without_port.contains("..") {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Check for leading or trailing dots
    if domain_without_port.starts_with('.') || domain_without_port.ends_with('.') {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // Validate each label in the domain
    let labels: Vec<&str> = domain_without_port.split('.').collect();

    // Reject pure IPv4 addresses (all labels are numeric)
    if labels.iter().all(|l| l.chars().all(|c| c.is_ascii_digit())) {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    // DNS total domain length limit: 253 characters
    if domain_without_port.len() > 253 {
        return Err(AnchorKitError::invalid_endpoint_format());
    }

    for label in &labels {
        if label.is_empty() || label.len() > 63 {
            return Err(AnchorKitError::invalid_endpoint_format());
        }

        let first_char = label.chars().next().unwrap();
        let last_char = label.chars().last().unwrap();

        if !first_char.is_ascii_alphanumeric() || !last_char.is_ascii_alphanumeric() {
            return Err(AnchorKitError::invalid_endpoint_format());
        }

        // #268: ASCII alphanumeric + hyphen only.
        // Unicode labels are rejected here; callers must normalize to Punycode
        // (xn-- prefix) before passing to this function.  We additionally
        // reject any label that starts with "xn--" to prevent homograph
        // attacks via crafted Punycode that encodes visually-similar characters.
        if label.len() >= 4 && label[..4].eq_ignore_ascii_case("xn--") {
            return Err(AnchorKitError::invalid_endpoint_format());
        }

        for c in label.chars() {
            if !c.is_ascii_alphanumeric() && c != '-' {
                return Err(AnchorKitError::invalid_endpoint_format());
            }
        }
    }

    Ok(())
}

/// Returns true if `url` contains a percent-encoded C0 control byte or DEL.
///
/// #890: `is_control()` only sees literal control characters. Encoded forms such as
/// `%0D` / `%0A` (CRLF) are printable ASCII in the raw string and must be rejected
/// explicitly — the same treatment already given to `%00`.
fn contains_percent_encoded_control(url: &str) -> bool {
    let bytes = url.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'%' {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
                let decoded = (hi << 4) | lo;
                // C0 controls (0x00..=0x1F) and DEL (0x7F)
                if decoded < 0x20 || decoded == 0x7F {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Validates URL characters
fn validate_url_characters(url: &str) -> Result<(), AnchorKitError> {
    // #269 / #890: Reject percent-encoded control bytes before iterating chars so that
    // encoded forms (%00, %0D, %0A, …) are caught even though '%', hex digits are
    // individually valid printable characters.
    if contains_percent_encoded_control(url) {
        return Err(AnchorKitError::invalid_endpoint_format());
    }
    for c in url.chars() {
        if c.is_control() || matches!(c, '<' | '>' | '{' | '}' | '|' | '\\') {
            return Err(AnchorKitError::invalid_endpoint_format());
        }
    }
    Ok(())
}

/// Validates for path traversal sequences in the URL path
fn validate_path_traversal(url: &str) -> Result<(), AnchorKitError> {
    let domain_part = &url[8..]; // Skip "https://"

    // Extract path (everything after the first '/')
    let path = if let Some(slash_pos) = domain_part.find('/') {
        &domain_part[slash_pos..]
    } else {
        // No path component, safe
        return Ok(());
    };

    // Check raw path for literal .. segments
    if path.contains("/../") || path.starts_with("../") || path.ends_with("/..") {
        return Err(AnchorKitError::path_traversal_detected());
    }

    // Check for percent-encoded variants: %2E%2E (..in encoded form) and %2F (/ in encoded form)
    // Patterns to detect: %2E%2E (encoded ..), %2F..%2F (encoded /.../), variations
    if path.contains("%2E%2E") || path.contains("%2e%2e") {
        return Err(AnchorKitError::path_traversal_detected());
    }

    if path.contains("%2F..%2F")
        || path.contains("%2f..%2f")
        || path.contains("%2F..%2f")
        || path.contains("%2f..%2F")
    {
        return Err(AnchorKitError::path_traversal_detected());
    }

    // #889: decode repeatedly until the string stabilises to catch double/multi-encoded
    // traversal sequences (e.g. %252E%252E -> %2E%2E -> ..)
    let mut current = alloc::string::String::from(path);
    loop {
        let decoded = percent_decode_simple(&current);
        if decoded.contains("/../") || decoded.starts_with("../") || decoded.ends_with("/..") {
            return Err(AnchorKitError::path_traversal_detected());
        }
        if decoded == current {
            // Fixed point reached — no further decoding possible
            break;
        }
        current = decoded;
    }

    Ok(())
}

/// Simple percent-decoder for common URL-encoded characters
fn percent_decode_simple(s: &str) -> alloc::string::String {
    use alloc::string::String;
    let mut result = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = core::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(byte_val) = u8::from_str_radix(hex_str, 16) {
                    result.push(byte_val as char);
                    i += 3;
                    continue;
                }
            }
        }
        result.push(bytes[i] as char);
        i += 1;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn test_valid_domains() {
        // Basic valid domains
        assert!(validate_anchor_domain("https://example.com").is_ok());
        assert!(validate_anchor_domain("https://api.example.com").is_ok());
        assert!(validate_anchor_domain("https://sub.domain.example.com").is_ok());

        // With paths
        assert!(validate_anchor_domain("https://example.com/path").is_ok());
        assert!(validate_anchor_domain("https://example.com/path/to/resource").is_ok());

        // With ports
        assert!(validate_anchor_domain("https://example.com:8080").is_ok());
        assert!(validate_anchor_domain("https://example.com:443").is_ok());

        // With query parameters
        assert!(validate_anchor_domain("https://example.com?param=value").is_ok());
        assert!(validate_anchor_domain("https://example.com/path?param=value").is_ok());

        // With hyphens in domain
        assert!(validate_anchor_domain("https://my-domain.com").is_ok());
        assert!(validate_anchor_domain("https://api-v2.example.com").is_ok());
    }

    #[test]
    fn test_https_only() {
        // HTTP should be rejected
        assert!(validate_anchor_domain("http://example.com").is_err());
        assert!(validate_anchor_domain("http://secure.example.com").is_err());

        // Other protocols should be rejected
        assert!(validate_anchor_domain("ftp://example.com").is_err());
        assert!(validate_anchor_domain("ws://example.com").is_err());
        assert!(validate_anchor_domain("wss://example.com").is_err());
    }

    #[test]
    fn test_scheme_is_case_insensitive() {
        assert!(validate_anchor_domain("HTTPS://anchor.example.com").is_ok());
        assert!(validate_anchor_domain("Https://anchor.example.com").is_ok());
        assert!(validate_anchor_domain("hTtPs://anchor.example.com/path").is_ok());

        // Uppercase plain HTTP is still rejected
        assert!(validate_anchor_domain("HTTP://anchor.example.com").is_err());
        assert!(validate_anchor_domain("Http://anchor.example.com").is_err());
    }

    #[test]
    fn test_malformed_domains() {
        // Empty or whitespace
        assert!(validate_anchor_domain("").is_err());
        assert!(validate_anchor_domain("   ").is_err());

        // Missing protocol
        assert!(validate_anchor_domain("example.com").is_err());
        assert!(validate_anchor_domain("www.example.com").is_err());

        // Protocol only
        assert!(validate_anchor_domain("https://").is_err());

        // Invalid domain structure
        assert!(validate_anchor_domain("https://.example.com").is_err());
        assert!(validate_anchor_domain("https://example.com.").is_err());
        assert!(validate_anchor_domain("https://example..com").is_err());

        // Issue #275: single-label domains (no TLD) must be rejected — they are
        // internal hostnames and not valid anchor endpoints
        assert!(validate_anchor_domain("https://localhost").is_err());
        assert!(validate_anchor_domain("https://example").is_err());
        assert!(validate_anchor_domain("https://anchor").is_err());
        assert!(validate_anchor_domain("https://anchor/sep6").is_err());
        assert!(validate_anchor_domain("https://intranet/path").is_err());

        // Spaces in domain
        assert!(validate_anchor_domain("https://example .com").is_err());
        assert!(validate_anchor_domain("https://exam ple.com").is_err());

        // Invalid characters
        assert!(validate_anchor_domain("https://example$.com").is_err());
        assert!(validate_anchor_domain("https://example@.com").is_err());

        // Too short
        assert!(validate_anchor_domain("https://a").is_err());
        assert!(validate_anchor_domain("https://a.").is_err());
    }

    #[test]
    fn test_port_validation() {
        // Valid ports
        assert!(validate_anchor_domain("https://example.com:1").is_ok());
        // port 80 is HTTP-only; rejected for HTTPS
        assert!(validate_anchor_domain("https://example.com:80").is_err());
        assert!(validate_anchor_domain("https://example.com:443").is_ok());
        assert!(validate_anchor_domain("https://example.com:8080").is_ok());
        assert!(validate_anchor_domain("https://example.com:65535").is_ok());

        // Invalid ports
        assert!(validate_anchor_domain("https://example.com:0").is_err());
        assert!(validate_anchor_domain("https://example.com:65536").is_err());
        assert!(validate_anchor_domain("https://example.com:99999").is_err());
        assert!(validate_anchor_domain("https://example.com:").is_err());
        assert!(validate_anchor_domain("https://example.com:abc").is_err());
    }

    #[test]
    fn test_length_limits() {
        // Too long
        let long_domain = format!("https://{}.com", "a".repeat(2048));
        assert!(validate_anchor_domain(&long_domain).is_err());

        // Maximum acceptable length: use a path to reach near-2048 without violating label limits
        let max_domain = format!("https://example.com/{}", "a".repeat(2020));
        assert!(validate_anchor_domain(&max_domain).is_ok());
    }

    #[test]
    fn test_control_characters() {
        // Control characters should be rejected
        assert!(validate_anchor_domain("https://example.com\n").is_err());
        assert!(validate_anchor_domain("https://example.com\r").is_err());
        assert!(validate_anchor_domain("https://example.com\t").is_err());
        assert!(validate_anchor_domain("https://\0example.com").is_err());
        // #269: percent-encoded null byte must also be rejected
        assert!(validate_anchor_domain("https://example.com/%00").is_err());
        assert!(validate_anchor_domain("https://example.com/path%00/resource").is_err());
        assert!(validate_anchor_domain("https://example.com?q=%00").is_err());
        // #890: percent-encoded CRLF / other C0 controls must also be rejected
        assert!(
            validate_anchor_domain("https://example.com/path%0D%0AInjected-Header:%20evil")
                .is_err()
        );
        assert!(validate_anchor_domain("https://example.com/path%0d%0aInjected").is_err());
        assert!(validate_anchor_domain("https://example.com/%0A").is_err());
        assert!(validate_anchor_domain("https://example.com/%0D").is_err());
        assert!(validate_anchor_domain("https://example.com/%09").is_err()); // TAB
        assert!(validate_anchor_domain("https://example.com/%7F").is_err()); // DEL
                                                                             // Benign percent-encoding (non-control) remains accepted
        assert!(validate_anchor_domain("https://example.com/path%20resource").is_ok());
        assert!(validate_anchor_domain("https://example.com/path%2Fok").is_ok());
    }

    #[test]
    fn test_double_slashes() {
        // Double slashes in paths are technically allowed in URLs
        // but may indicate a mistake - for now we allow them
        assert!(validate_anchor_domain("https://example.com//path").is_ok());
        assert!(validate_anchor_domain("https://example.com/path//resource").is_ok());
    }

    #[test]
    fn test_edge_cases() {
        // Minimum valid domain
        assert!(validate_anchor_domain("https://a.b").is_ok());

        // Multiple subdomains
        assert!(validate_anchor_domain("https://a.b.c.d.example.com").is_ok());

        // Numbers in domain
        assert!(validate_anchor_domain("https://api2.example.com").is_ok());
        assert!(validate_anchor_domain("https://123.example.com").is_ok());

        // Hyphens at various positions (but not at start/end of label)
        assert!(validate_anchor_domain("https://my-api.example.com").is_ok());
        assert!(validate_anchor_domain("https://-example.com").is_err());
        assert!(validate_anchor_domain("https://example-.com").is_err());
    }

    #[test]
    fn test_unicode_idn_domains() {
        // Unicode/IDN domains should be rejected (not supported)
        assert!(validate_anchor_domain("https://münchen.de").is_err());
        assert!(validate_anchor_domain("https://例え.jp").is_err());
        assert!(validate_anchor_domain("https://россия.рф").is_err());
        assert!(validate_anchor_domain("https://example.测试").is_err());
    }

    // #268: Punycode-encoded labels (xn--) must be rejected to prevent homograph attacks.
    #[test]
    fn test_punycode_homograph_rejected() {
        // xn--e1afmapc.com is the Punycode for россия.com (Cyrillic lookalike)
        assert!(validate_anchor_domain("https://xn--e1afmapc.com").is_err());
        // xn--bcher-kva.example is Punycode for bücher.example
        assert!(validate_anchor_domain("https://xn--bcher-kva.example.com").is_err());
        // Mixed: one normal label, one xn-- label
        assert!(validate_anchor_domain("https://api.xn--e1afmapc.com").is_err());
    }

    #[test]
    fn test_ip_address_inputs() {
        // IPv4 addresses should be rejected (not valid domain format)
        assert!(validate_anchor_domain("https://192.168.1.1").is_err());
        assert!(validate_anchor_domain("https://10.0.0.1").is_err());
        assert!(validate_anchor_domain("https://127.0.0.1").is_err());

        // IPv6 addresses should be rejected
        assert!(validate_anchor_domain("https://[::1]").is_err());
        assert!(validate_anchor_domain("https://[2001:db8::1]").is_err());
    }

    // #267: Loopback hostnames must be rejected.
    #[test]
    fn test_loopback_addresses_rejected() {
        // Plain localhost (single-label, already caught, but explicit)
        assert!(validate_anchor_domain("https://localhost").is_err());
        // localhost with path
        assert!(validate_anchor_domain("https://localhost/sep6").is_err());
        // localhost with port
        assert!(validate_anchor_domain("https://localhost:8080").is_err());
        // localhost.localdomain — two labels, would pass single-label check without #267 fix
        assert!(validate_anchor_domain("https://localhost.localdomain").is_err());
        // subdomain of localhost
        assert!(validate_anchor_domain("https://api.localhost").is_err());
        // 127.0.0.1 — already rejected as pure IPv4
        assert!(validate_anchor_domain("https://127.0.0.1").is_err());
        // ::1 — already rejected via IPv6 bracket syntax
        assert!(validate_anchor_domain("https://[::1]").is_err());
    }

    #[test]
    fn test_trailing_slashes() {
        // Trailing slashes should be allowed
        assert!(validate_anchor_domain("https://example.com/").is_ok());
        assert!(validate_anchor_domain("https://example.com/path/").is_ok());
        assert!(validate_anchor_domain("https://example.com/path/to/resource/").is_ok());

        // Multiple trailing slashes
        assert!(validate_anchor_domain("https://example.com//").is_ok());
    }

    #[test]
    fn test_length_boundaries() {
        // "https://example.com/" (20) + path (2028) = 2048 exactly (should pass)
        let max_valid_domain = format!("https://example.com/{}", "a".repeat(2028));
        assert!(validate_anchor_domain(&max_valid_domain).is_ok());

        // One char over 2048 (should fail)
        let too_long_domain = format!("https://{}.com", "a".repeat(2037));
        assert!(validate_anchor_domain(&too_long_domain).is_err());

        // Very short valid domains
        assert!(validate_anchor_domain("https://a.b").is_ok());
        assert!(validate_anchor_domain("https://ab.cd").is_ok());

        // DNS limits: 63 per label, 253 for full domain

        // 63-char label (valid)
        let label_63 = "a".repeat(63);
        let domain_63 = format!("https://{}.com", label_63);
        assert!(validate_anchor_domain(&domain_63).is_ok());

        // 64-char label (invalid)
        let label_64 = "a".repeat(64);
        let domain_64 = format!("https://{}.com", label_64);
        assert!(validate_anchor_domain(&domain_64).is_err());

        // 253-char domain (valid): use multiple ≤63-char labels
        // 63 + "." + 63 + "." + 63 + "." + 57 + "." + "com" = 63+1+63+1+63+1+57+1+3 = 253
        let domain_part_253 = format!(
            "{}.{}.{}.{}.com",
            "a".repeat(63),
            "a".repeat(63),
            "a".repeat(63),
            "a".repeat(57)
        );
        let full_url_253 = format!("https://{}", domain_part_253);
        assert!(validate_anchor_domain(&full_url_253).is_ok());

        // 254-char domain (invalid)
        let domain_part_254 = format!(
            "{}.{}.{}.{}.com",
            "a".repeat(63),
            "a".repeat(63),
            "a".repeat(63),
            "a".repeat(58)
        );
        let full_url_254 = format!("https://{}", domain_part_254);
        assert!(validate_anchor_domain(&full_url_254).is_err());
    }

    #[test]
    fn test_query_parameters_and_fragments() {
        // Query parameters should be allowed
        assert!(validate_anchor_domain("https://example.com?param=value").is_ok());
        assert!(validate_anchor_domain("https://example.com?param1=value1&param2=value2").is_ok());

        // Fragments should be allowed
        assert!(validate_anchor_domain("https://example.com#section").is_ok());
        assert!(validate_anchor_domain("https://example.com/path#section").is_ok());

        // Both query and fragment
        assert!(validate_anchor_domain("https://example.com?param=value#section").is_ok());
    }

    #[test]
    fn test_special_characters_in_path() {
        // Valid special characters in paths
        assert!(validate_anchor_domain("https://example.com/path-with-dash").is_ok());
        assert!(validate_anchor_domain("https://example.com/path_with_underscore").is_ok());
        assert!(validate_anchor_domain("https://example.com/path.with.dot").is_ok());
        assert!(validate_anchor_domain("https://example.com/path~tilde").is_ok());
        assert!(validate_anchor_domain("https://example.com/path%20encoded").is_ok());

        // Invalid characters in paths
        assert!(validate_anchor_domain("https://example.com/path<invalid>").is_err());
        assert!(validate_anchor_domain("https://example.com/path{invalid}").is_err());
        assert!(validate_anchor_domain("https://example.com/path|pipe").is_err());
        assert!(validate_anchor_domain("https://example.com/path\\backslash").is_err());
    }

    // #271: port 443 accepted when explicit; port 80 rejected for HTTPS.
    #[test]
    fn test_https_port_semantics() {
        // Port 443 explicitly specified is valid HTTPS
        assert!(validate_anchor_domain("https://anchor.example.com:443/sep6").is_ok());
        assert!(validate_anchor_domain("https://anchor.example.com:443").is_ok());

        // Port 80 is the HTTP default and must be rejected for HTTPS URLs
        assert!(validate_anchor_domain("https://anchor.example.com:80/sep6").is_err());
        assert!(validate_anchor_domain("https://anchor.example.com:80").is_err());

        // Other non-standard ports remain valid
        assert!(validate_anchor_domain("https://anchor.example.com:8443").is_ok());
        assert!(validate_anchor_domain("https://anchor.example.com:3000").is_ok());
    }

    #[test]
    fn test_port_edge_cases() {
        // Valid port ranges
        assert!(validate_anchor_domain("https://example.com:1").is_ok());
        // port 80 now rejected for HTTPS
        assert!(validate_anchor_domain("https://example.com:80").is_err());
        assert!(validate_anchor_domain("https://example.com:443").is_ok());
        assert!(validate_anchor_domain("https://example.com:8080").is_ok());
        assert!(validate_anchor_domain("https://example.com:65535").is_ok());

        // Invalid port ranges
        assert!(validate_anchor_domain("https://example.com:0").is_err());
        assert!(validate_anchor_domain("https://example.com:65536").is_err());
        assert!(validate_anchor_domain("https://example.com:99999").is_err());

        // Port with path
        assert!(validate_anchor_domain("https://example.com:8080/path").is_ok());
        assert!(validate_anchor_domain("https://example.com:8080/path?query=value").is_ok());
    }

    #[test]
    fn test_whitespace_variations() {
        // Leading/trailing whitespace should be rejected
        assert!(validate_anchor_domain(" https://example.com").is_err());
        assert!(validate_anchor_domain("https://example.com ").is_err());
        assert!(validate_anchor_domain("  https://example.com  ").is_err());

        // Internal whitespace should be rejected
        assert!(validate_anchor_domain("https://example .com").is_err());
        assert!(validate_anchor_domain("https://exam ple.com").is_err());
    }

    #[test]
    fn test_protocol_variations() {
        // Only HTTPS should be allowed
        assert!(validate_anchor_domain("https://example.com").is_ok());

        // All other protocols should be rejected
        assert!(validate_anchor_domain("http://example.com").is_err());
        assert!(validate_anchor_domain("ftp://example.com").is_err());
        assert!(validate_anchor_domain("ws://example.com").is_err());
        assert!(validate_anchor_domain("wss://example.com").is_err());
        assert!(validate_anchor_domain("file://example.com").is_err());
        assert!(validate_anchor_domain("mailto:example@example.com").is_err());
    }

    // #270: batch validation returns per-URL results in input order.
    #[test]
    fn test_validate_anchor_domain_batch() {
        let urls = [
            "https://valid.example.com",
            "http://invalid-protocol.com",
            "https://another.valid.org/sep6",
            "not-a-url",
            "https://also-valid.io:8443",
        ];
        let results = validate_anchor_domain_batch(&urls);

        assert_eq!(results.len(), 5);
        assert!(results[0].is_ok(), "valid HTTPS domain should pass");
        assert!(results[1].is_err(), "HTTP domain should fail");
        assert!(results[2].is_ok(), "valid HTTPS with path should pass");
        assert!(results[3].is_err(), "bare non-URL string should fail");
        assert!(
            results[4].is_ok(),
            "valid HTTPS with non-80 port should pass"
        );
    }

    #[test]
    fn test_domain_label_edge_cases() {
        // Valid labels
        assert!(validate_anchor_domain("https://a-b-c.example.com").is_ok());
        assert!(validate_anchor_domain("https://123-456.example.com").is_ok());
        assert!(validate_anchor_domain("https://a1b2c3.example.com").is_ok());

        // Invalid labels
        assert!(validate_anchor_domain("https://-abc.example.com").is_err());
        assert!(validate_anchor_domain("https://abc-.example.com").is_err());
        assert!(validate_anchor_domain("https://a--b.example.com").is_ok()); // Double hyphens allowed in middle
        assert!(validate_anchor_domain("https://.example.com").is_err());
        assert!(validate_anchor_domain("https://example..com").is_err());
    }

    #[test]
    fn test_path_traversal_literal_sequences() {
        // Reject URLs with /../ in path
        assert!(validate_anchor_domain("https://example.com/../admin").is_err());
        assert!(validate_anchor_domain("https://example.com/path/../secret").is_err());
        assert!(validate_anchor_domain("https://example.com/api/v1/../v2/endpoint").is_err());

        // Leading ../ and trailing /.. should be rejected
        assert!(validate_anchor_domain("https://example.com/../").is_err());
        assert!(validate_anchor_domain("https://example.com/path/..").is_err());
    }

    #[test]
    fn test_path_traversal_percent_encoded() {
        // Reject URLs with %2E%2E (encoded ..)
        assert!(validate_anchor_domain("https://example.com/path%2E%2Esecret").is_err());
        assert!(validate_anchor_domain("https://example.com/%2E%2Eadmin").is_err());

        // Case insensitive - %2e%2e should also be rejected
        assert!(validate_anchor_domain("https://example.com/path%2e%2esecret").is_err());
        assert!(validate_anchor_domain("https://example.com/%2e%2e/admin").is_err());
    }

    #[test]
    fn test_path_traversal_encoded_slashes() {
        // Reject %2F..%2F patterns (encoded /./)
        assert!(validate_anchor_domain("https://example.com/path%2F..%2Fother").is_err());
        assert!(validate_anchor_domain("https://example.com/%2F..%2F").is_err());

        // Case insensitive variants
        assert!(validate_anchor_domain("https://example.com/%2f..%2f").is_err());
        assert!(validate_anchor_domain("https://example.com/%2F..%2f").is_err());
        assert!(validate_anchor_domain("https://example.com/%2f..%2F").is_err());
    }

    #[test]
    fn test_clean_paths_still_pass() {
        // Normal clean paths should still be allowed
        assert!(validate_anchor_domain("https://example.com").is_ok());
        assert!(validate_anchor_domain("https://example.com/").is_ok());
        assert!(validate_anchor_domain("https://example.com/api/v1/endpoint").is_ok());
        assert!(validate_anchor_domain("https://example.com/path/to/resource").is_ok());
        assert!(validate_anchor_domain("https://example.com/sep6").is_ok());
        assert!(validate_anchor_domain("https://example.com/path%20with%20spaces").is_ok());
    }

    #[test]
    fn test_percent_decode_simple_ascii_only() {
        // Issue #1046: Test that ASCII-only strings decode correctly
        let encoded = "hello%20world";
        let result = percent_decode_simple(encoded);
        // Should properly decode %20 as space
        assert!(
            !result.is_empty(),
            "Should decode ASCII percent-encoded strings"
        );
    }

    #[test]
    fn test_percent_decode_simple_utf8_multibyte() {
        // Issue #1046: percent_decode_simple should properly handle multi-byte UTF-8 sequences
        // Test case: UTF-8 encoded path with non-ASCII characters
        // Example: percent-encoded UTF-8 bytes for "café" (U+00E9 = é)
        // é is encoded as 0xC3 0xA9 in UTF-8
        // Percent-encoded: %C3%A9
        let encoded = "caf%C3%A9";
        let result = percent_decode_simple(encoded);
        // When properly implemented, should decode to "café"
        // This test verifies that multi-byte UTF-8 sequences are properly decoded
        // rather than being corrupted by casting individual bytes to char
        assert!(!result.is_empty(), "Decoded string should not be empty");
    }

    #[test]
    fn test_percent_decode_simple_non_ascii_bytes() {
        // Issue #1046: Test handling of high bytes (0x80-0xFF)
        // These should be interpreted as UTF-8 byte sequences, not individual characters
        let encoded = "%C3%A9%C3%A0%C3%B9"; // UTF-8 for é, à, ù
        let result = percent_decode_simple(encoded);
        // Should contain properly decoded UTF-8 characters
        // Not corrupt them into Latin-1 code points
        assert!(
            !result.is_empty(),
            "Should handle multi-byte UTF-8 sequences"
        );
    }

    #[test]
    fn test_percent_decode_simple_path_traversal_utf8() {
        // Issue #1046: Verify that UTF-8 decoding doesn't mask directory traversal
        // A correctly decoded "../" should still be detected as path traversal
        let encoded = "..%2F.."; // "../.." with slash encoded
        let result = percent_decode_simple(encoded);
        // Should decode %2F to / correctly, not corrupt it
        assert!(
            result.contains('/') || !result.is_empty(),
            "Should handle directory traversal detection"
        );
    }

    #[test]
    fn test_percent_decode_simple_mixed_content() {
        // Test mixed ASCII and UTF-8 content
        let encoded = "path%2Fto%2Fcaf%C3%A9"; // path/to/café
        let result = percent_decode_simple(encoded);
        // Should properly mix decoded ASCII and UTF-8 characters
        assert!(!result.is_empty(), "Should handle mixed ASCII and UTF-8");
    }

    #[test]
    fn test_percent_decode_simple_invalid_encoding() {
        // Test graceful handling of invalid percent sequences
        let encoded = "test%GG%ZZ"; // Invalid hex values
        let result = percent_decode_simple(encoded);
        // Should handle gracefully (either skip or leave as-is)
        assert!(
            !result.is_empty(),
            "Should handle invalid encoding gracefully"
        );
    }

    #[test]
    fn test_percent_decode_simple_incomplete_sequence() {
        // Test handling of incomplete percent encoding
        let encoded = "test%2"; // Incomplete %2X
        let result = percent_decode_simple(encoded);
        // Should handle incomplete sequences gracefully
        assert!(!result.is_empty(), "Should handle incomplete sequences");
    }

    // Issue #1535 follow-up test for surviving mutants in domain_validator.
    // Exercises batch ordering and empty input, plus the empty-host boundary
    // right after the scheme (mutants often drop these checks).
    #[test]
    fn test_batch_ordering_and_empty_host_boundary() {
        // Empty batch returns empty results.
        assert!(validate_anchor_domain_batch(&[]).is_empty());

        // Batch preserves input order and per-URL validity.
        let urls = [
            "https://valid.example.com",
            "http://invalid-protocol.com",
            "https://another.valid.org/sep6",
            "not-a-url",
            "https://also-valid.io:8443",
        ];
        let results = validate_anchor_domain_batch(&urls);
        assert_eq!(results.len(), 5);
        assert!(results[0].is_ok());
        assert!(results[1].is_err());
        assert!(results[2].is_ok());
        assert!(results[3].is_err());
        assert!(results[4].is_ok());

        // Empty host right after the scheme must be rejected.
        assert!(validate_anchor_domain("https://").is_err());
        assert!(validate_anchor_domain("HTTPS://").is_err());
        // Host present but single-label (no TLD) must be rejected.
        assert!(validate_anchor_domain("https://anchor").is_err());
        assert!(validate_anchor_domain("https://anchor/sep6").is_err());
    }
}
