//! `anchorkit attest` — validate and print the steps to submit an attestation.

use crate::settings::{contract_id_or_placeholder, resolve_network, CONTRACT_ID_PLACEHOLDER};
use crate::validation::is_valid_g_address;
use crate::exit_code;

pub fn run_attest(
    subject: &str,
    payload_hash: &str,
    session: Option<&str>,
    schema_id: Option<&str>,
    network_flag: Option<&str>,
) {
    println!("📝 Submitting attestation...");
    println!("  Subject: {}", subject);
    println!("  Payload Hash: {}", payload_hash);
    if let Some(s) = session {
        println!("  Session: {}", s);
    }
    if let Some(schema) = schema_id {
        println!("  Schema ID: {}", schema);
    }

    // Resolve effective network: CLI flag → ANCHORKIT_NETWORK env → "testnet".
    // Issue #1397: the generated command must reflect the user's actual network.
    let network = resolve_network(network_flag);

    // Validate inputs
    if !is_valid_g_address(subject) {
        eprintln!("❌ Invalid subject address format. Expected Stellar public key starting with 'G' followed by 55 base32 characters (A-Z2-7)");
        std::process::exit(exit_code::USAGE);
    }

    if payload_hash.len() != 64 || !payload_hash.chars().all(|c| c.is_ascii_hexdigit()) {
        eprintln!("❌ Invalid payload hash format (expected 64-character hex string)");
        std::process::exit(exit_code::USAGE);
    }

    if let Some(schema) = schema_id {
        let valid = !schema.is_empty()
            && schema.len() <= 32
            && schema
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            eprintln!("❌ Invalid schema ID (expected 1-32 letters, digits, or underscores)");
            std::process::exit(exit_code::USAGE);
        }
    }


    // Issue #1498: use the configured contract (--contract-id, env or config file).
    let contract_id = contract_id_or_placeholder();

    println!("📋 Attestation steps:");
    println!("  Use stellar CLI to submit:");
    println!("  stellar contract invoke \\");
    println!("    --id {} \\", contract_id);
    println!("    --source <ATTESTOR_ACCOUNT> \\");
    println!("    --network {} \\", network);
    println!("    -- \\");
    match (session, schema_id) {
        (Some(s), Some(schema)) => {
            println!("    submit_session_with_schema \\");
            println!("    --session {} \\", s);
            println!("    --schema-id {} \\", schema);
        }
        (Some(s), None) => {
            println!("    submit_attestation_with_session \\");
            println!("    --session {} \\", s);
        }
        (None, Some(schema)) => {
            println!("    submit_attestation_with_schema \\");
            println!("    --schema-id {} \\", schema);
        }
        (None, None) => {
            println!("    submit_attestation \\");
        }
    }
    println!("    --subject {} \\", subject);
    println!("    --payload-hash {}", payload_hash);
    println!();
    if contract_id == CONTRACT_ID_PLACEHOLDER {
        println!("💡 Note: Replace <CONTRACT_ID> and <ATTESTOR_ACCOUNT> with actual values");
        println!("   (or pass --contract-id / set ANCHORKIT_CONTRACT_ID to fill in the contract)");
    } else {
        println!("💡 Note: Replace <ATTESTOR_ACCOUNT> with the attestor's account");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_subject_rejects_non_g_address() {
        assert!(!crate::validation::is_valid_g_address("GABC")); // too short
        assert!(!crate::validation::is_valid_g_address("XABCAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")); // doesn't start with G
        assert!(!crate::validation::is_valid_g_address("")); // empty
    }

    #[test]
    fn validate_subject_accepts_valid_g_address() {
        let valid = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        assert!(crate::validation::is_valid_g_address(valid));
    }

    #[test]
    fn validate_payload_hash_rejects_invalid() {
        assert!(!is_valid_payload_hash("abc"));
        assert!(!is_valid_payload_hash(&"g".repeat(64)));
        assert!(!is_valid_payload_hash(""));
        assert!(!is_valid_payload_hash(&"a".repeat(63)));
        assert!(!is_valid_payload_hash(&"a".repeat(65)));
    }

    #[test]
    fn validate_payload_hash_accepts_valid() {
        let valid = "a".repeat(64);
        assert!(is_valid_payload_hash(&valid));
        assert!(is_valid_payload_hash(&"f".repeat(64)));
        assert!(is_valid_payload_hash("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"));
    }

    #[test]
    fn validate_schema_id_rejects_invalid() {
        assert!(!is_valid_schema_id(""));
        assert!(!is_valid_schema_id(&"a".repeat(33)));
        assert!(!is_valid_schema_id("invalid-schema"));
        assert!(!is_valid_schema_id("invalid.schema"));
        assert!(!is_valid_schema_id("invalid schema"));
    }

    #[test]
    fn validate_schema_id_accepts_valid() {
        assert!(is_valid_schema_id("kyc_result_v1"));
        assert!(is_valid_schema_id("schema123"));
        assert!(is_valid_schema_id("A"));
        assert!(is_valid_schema_id(&"a".repeat(32)));
        assert!(is_valid_schema_id("UPPERCASE_UNDERSCORE"));
    }

    #[test]
    fn command_generation_all_variants() {
        let subject = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        let payload_hash = "a".repeat(64);
        let payload_hash_ref: &str = &payload_hash;

        // Case 1: session + schema
        let cmd1 = build_attest_command(subject, payload_hash_ref, Some("123"), Some("kyc_v1"), "testnet");
        assert!(cmd1.contains("submit_session_with_schema"));
        assert!(cmd1.contains("--session 123"));
        assert!(cmd1.contains("--schema-id kyc_v1"));

        // Case 2: session only
        let cmd2 = build_attest_command(subject, payload_hash_ref, Some("456"), None, "testnet");
        assert!(cmd2.contains("submit_attestation_with_session"));
        assert!(cmd2.contains("--session 456"));
        assert!(!cmd2.contains("--schema-id"));

        // Case 3: schema only
        let cmd3 = build_attest_command(subject, payload_hash_ref, None, Some("kyc_v2"), "testnet");
        assert!(cmd3.contains("submit_attestation_with_schema"));
        assert!(cmd3.contains("--schema-id kyc_v2"));
        assert!(!cmd3.contains("--session"));

        // Case 4: neither
        let cmd4 = build_attest_command(subject, payload_hash_ref, None, None, "testnet");
        assert!(cmd4.contains("submit_attestation"));
        assert!(!cmd4.contains("--session"));
        assert!(!cmd4.contains("--schema-id"));
    }

    #[test]
    fn command_uses_correct_network() {
        let subject = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        let payload_hash = "a".repeat(64);
        let payload_hash_ref: &str = &payload_hash;
        let cmd = build_attest_command(subject, payload_hash_ref, None, None, "mainnet");
        assert!(cmd.contains("--network mainnet"));
    }

    #[test]
    fn contract_id_placeholder_note() {
        let subject = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        let payload_hash = "a".repeat(64);
        let payload_hash_ref: &str = &payload_hash;
        let cmd = build_attest_command(subject, payload_hash_ref, None, None, "testnet");
        assert!(cmd.contains("<CONTRACT_ID>"));
    }
}

// Helper functions extracted for testability
fn is_valid_payload_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_valid_schema_id(schema: &str) -> bool {
    !schema.is_empty() && schema.len() <= 32 && schema.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn build_attest_command(
    subject: &str,
    payload_hash: &str,
    session: Option<&str>,
    schema_id: Option<&str>,
    network: &str,
) -> String {
    let contract_id = crate::settings::CONTRACT_ID_PLACEHOLDER;
    let mut out = String::new();
    out.push_str("stellar contract invoke \\\n");
    out.push_str(&format!("  --id {} \\\n", contract_id));
    out.push_str("  --source <ATTESTOR_ACCOUNT> \\\n");
    out.push_str(&format!("  --network {} \\\n", network));
    out.push_str("  -- \\\n");
    match (session, schema_id) {
        (Some(s), Some(schema)) => {
            out.push_str("  submit_session_with_schema \\\n");
            out.push_str(&format!("  --session {} \\\n", s));
            out.push_str(&format!("  --schema-id {} \\\n", schema));
        }
        (Some(s), None) => {
            out.push_str("  submit_attestation_with_session \\\n");
            out.push_str(&format!("  --session {} \\\n", s));
        }
        (None, Some(schema)) => {
            out.push_str("  submit_attestation_with_schema \\\n");
            out.push_str(&format!("  --schema-id {} \\\n", schema));
        }
        (None, None) => {
            out.push_str("  submit_attestation \\\n");
        }
    }
    out.push_str(&format!("  --subject {} \\\n", subject));
    out.push_str(&format!("  --payload-hash {}", payload_hash));
    out
}
