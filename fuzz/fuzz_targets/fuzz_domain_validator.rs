#![no_main]

use arbitrary::Unstructured;
use libfuzzer_sys::fuzz_target;

fn arbitrary_domain_string(u: &mut Unstructured) -> arbitrary::Result<String> {
    // Generate a valid UTF-8 string that could be a domain
    let count = u.int_in_range(1..=5)?;
    let labels: Vec<String> = u
        .arbitrary_iter()?
        .take(count)
        .collect::<arbitrary::Result<_>>()?;

    let domains: Vec<String> = labels
        .into_iter()
        .map(|label| {
            // Ensure each label is valid: alphanumeric and hyphens, no leading/trailing hyphen
            label
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '-')
                .collect::<String>()
        })
        .filter(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'))
        .collect();

    if domains.is_empty() {
        Ok("example.com".to_string())
    } else {
        Ok(domains.join("."))
    }
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    let domain = arbitrary_domain_string(&mut u).unwrap_or_else(|_| "example.com".to_string());

    // Must not panic regardless of input
    let _ = anchorkit::validate_anchor_domain(&domain);

    // Batch variant must also be panic-free and return one result per input
    let inputs: Vec<&str> = domain.lines().collect();
    let results = anchorkit::validate_anchor_domain_batch(&inputs);
    assert_eq!(results.len(), inputs.len());
});
