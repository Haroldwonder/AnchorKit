//! `anchorkit query` — fetch an attestation from the deployed contract.

use crate::output::{print_ascii_table, validate_output_format};
use crate::settings::resolve_network;
use crate::soroban_rpc::{get_attestation_rpc, health_config, AttestationData};
use crate::exit_code;

pub fn run_query(transaction_id: &str, output: &str, network_flag: Option<&str>) {
    validate_output_format(output);

    // Issue #1397: use the effective network so the right RPC endpoint is used.
    let network = resolve_network(network_flag);

    // The contract's `get_attestation(id: u64)` takes the numeric attestation
    // ID returned by `submit_attestation`.
    let attestation_id: u64 = match transaction_id.trim().parse() {
        Ok(id) => id,
        Err(_) => fail(exit_code::USAGE, &format!(
            "Invalid attestation ID '{}': expected the numeric ID returned by submit_attestation",
            transaction_id
        )),
    };

    // Validate config early (contract ID + RPC URL) — matches health command behavior
    let (_contract_id, rpc_url) = health_config(&network).unwrap_or_else(|e| fail(exit_code::CONFIG, &e));

    // Issue #1492: always query the chain; never print placeholder values.
    let attestation = match get_attestation_rpc(attestation_id, &rpc_url) {
        Ok(a) => a,
        Err(e) => fail(
            exit_code::exit_code_for_rpc_error(&e),
            &format!("Failed to query attestation {}: {}", attestation_id, e),
        ),
    };

    let status = attestation_status(&attestation);
    let expires_at = attestation
        .expires_at
        .map(|t| t.to_string())
        .unwrap_or_else(|| "never".to_string());
    let record = [
        ("Attestation ID", attestation.id.to_string()),
        ("Status",         status.to_string()),
        ("Subject",        attestation.subject.clone()),
        ("Issuer",         attestation.issuer.clone()),
        ("Payload Hash",   attestation.payload_hash.clone()),
        ("Signature",      attestation.signature.clone()),
        ("Timestamp",      attestation.timestamp.to_string()),
        ("Expires At",     expires_at),
        ("Issuer Revoked", attestation.issuer_revoked.to_string()),
    ];

    match output {
        "json" => {
            let obj = serde_json::json!({
                "id": attestation.id,
                "status": status,
                "subject": attestation.subject,
                "issuer": attestation.issuer,
                "payload_hash": attestation.payload_hash,
                "signature": attestation.signature,
                "timestamp": attestation.timestamp,
                "expires_at": attestation.expires_at,
                "issuer_revoked": attestation.issuer_revoked,
                "network": network,
            });
            println!("{}", serde_json::to_string_pretty(&obj).unwrap());
        }
        "table" => {
            println!("🔍 Attestation {} ({})\n", attestation.id, network);
            let headers = &["Field", "Value"];
            let rows: Vec<Vec<String>> = record
                .iter()
                .map(|(k, v)| vec![k.to_string(), v.clone()])
                .collect();
            print_ascii_table(headers, &rows);
        }
        _ => {
            // "text" (default)
            println!("🔍 Attestation {} ({})\n", attestation.id, network);
            for (k, v) in &record {
                println!("  {:<16} {}", format!("{}:", k), v);
            }
        }
    }
}

/// `revoked` when the issuer's authority was withdrawn, `expired` once
/// `expires_at` has passed, `valid` otherwise.
fn attestation_status(attestation: &AttestationData) -> &'static str {
    if attestation.issuer_revoked {
        return "revoked";
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match attestation.expires_at {
        Some(expires_at) if expires_at <= now => "expired",
        _ => "valid",
    }
}

fn fail(code: i32, message: &str) -> ! {
    eprintln!("❌ {}", message);
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soroban_rpc::AttestationData;

    fn sample_attestation() -> AttestationData {
        AttestationData {
            id: 42,
            subject: "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF".to_string(),
            issuer: "GCJOHNSTONEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPL".to_string(),
            payload_hash: "a123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
            signature: "b123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
            timestamp: 1_700_000_000,
            expires_at: Some(1_800_000_000),
            issuer_revoked: false,
        }
    }

    fn revoked_attestation() -> AttestationData {
        let mut a = sample_attestation();
        a.issuer_revoked = true;
        a
    }

    fn expired_attestation() -> AttestationData {
        let mut a = sample_attestation();
        a.expires_at = Some(100); // way in the past
        a
    }

    #[test]
    fn attestation_status_revoked() {
        let att = revoked_attestation();
        assert_eq!(attestation_status(&att), "revoked");
    }

    #[test]
    fn attestation_status_expired() {
        let att = expired_attestation();
        assert_eq!(attestation_status(&att), "expired");
    }

    #[test]
    fn attestation_status_valid() {
        let att = sample_attestation();
        assert_eq!(attestation_status(&att), "valid");
    }

    #[test]
    fn attestation_status_valid_no_expiry() {
        let mut att = sample_attestation();
        att.expires_at = None;
        assert_eq!(attestation_status(&att), "valid");
    }

    #[test]
    fn transaction_id_parse_valid() {
        assert_eq!("123".parse::<u64>().unwrap(), 123);
        assert_eq!("0".parse::<u64>().unwrap(), 0);
        assert_eq!("18446744073709551615".parse::<u64>().unwrap(), u64::MAX);
    }

    #[test]
    fn transaction_id_parse_invalid() {
        assert!("abc".parse::<u64>().is_err());
        assert!("".parse::<u64>().is_err());
        assert!("-1".parse::<u64>().is_err());
        assert!("1.5".parse::<u64>().is_err());
    }

    #[test]
    fn query_output_json_contains_all_fields() {
        let att = sample_attestation();
        let network = "testnet";
        let obj = serde_json::json!({
            "id": att.id,
            "status": attestation_status(&att),
            "subject": att.subject,
            "issuer": att.issuer,
            "payload_hash": att.payload_hash,
            "signature": att.signature,
            "timestamp": att.timestamp,
            "expires_at": att.expires_at,
            "issuer_revoked": att.issuer_revoked,
            "network": network,
        });
        let json_str = serde_json::to_string_pretty(&obj).unwrap();
        assert!(json_str.contains("\"id\": 42"));
        assert!(json_str.contains("\"status\": \"valid\""));
        assert!(json_str.contains("\"subject\": \"GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF\""));
        assert!(json_str.contains("\"network\": \"testnet\""));
    }

    #[test]
    fn query_output_table_has_headers_and_rows() {
        let att = sample_attestation();
        let status = attestation_status(&att);
        let expires_at = att.expires_at.map(|t| t.to_string()).unwrap_or_else(|| "never".to_string());
        let record = [
            ("Attestation ID", att.id.to_string()),
            ("Status",         status.to_string()),
            ("Subject",        att.subject.clone()),
            ("Issuer",         att.issuer.clone()),
            ("Payload Hash",   att.payload_hash.clone()),
            ("Signature",      att.signature.clone()),
            ("Timestamp",      att.timestamp.to_string()),
            ("Expires At",     expires_at),
            ("Issuer Revoked", att.issuer_revoked.to_string()),
        ];
        let headers = &["Field", "Value"];
        let rows: Vec<Vec<String>> = record.iter().map(|(k, v)| vec![k.to_string(), v.clone()]).collect();
        let out = crate::output::format_ascii_table(headers, &rows);
        assert!(out.contains("Attestation ID"));
        assert!(out.contains("Status"));
        assert!(out.contains("Subject"));
        assert!(out.contains("Payload Hash"));
        assert!(out.contains("42"));
        assert!(out.contains("valid"));
        assert!(out.contains("GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"));
    }
}
