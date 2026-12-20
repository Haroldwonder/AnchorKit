//! `anchorkit query` — fetch an attestation from the deployed contract.

use crate::output::{print_ascii_table, validate_output_format};
use crate::settings::resolve_network;
use crate::soroban_rpc::{get_attestation_rpc, get_rpc_url_for_network, AttestationData};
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

    let rpc_url = get_rpc_url_for_network(&network).unwrap_or_else(|e| fail(exit_code::CONFIG, &e));

    // Issue #1492: always query the chain; never print placeholder values.
    let attestation = match get_attestation_rpc(attestation_id, &rpc_url) {
        Ok(a) => a,
        Err(e) => fail(
            exit_code::exit_code_for_rpc_error(&e),
            &format!("Failed to query attestation {}: {}", attestation_id, e),
        ),
    };

    let status = attestation_status(&attestation);
    let record = attestation_record(&attestation, status);

    match output {
        "json" => {
            let obj = attestation_json(&attestation, status, &network);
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

/// Labelled fields shown in the `text` and `table` output formats.
fn attestation_record(attestation: &AttestationData, status: &str) -> [(&'static str, String); 9] {
    let expires_at = attestation
        .expires_at
        .map(|t| t.to_string())
        .unwrap_or_else(|| "never".to_string());
    [
        ("Attestation ID", attestation.id.to_string()),
        ("Status",         status.to_string()),
        ("Subject",        attestation.subject.clone()),
        ("Issuer",         attestation.issuer.clone()),
        ("Payload Hash",   attestation.payload_hash.clone()),
        ("Signature",      attestation.signature.clone()),
        ("Timestamp",      attestation.timestamp.to_string()),
        ("Expires At",     expires_at),
        ("Issuer Revoked", attestation.issuer_revoked.to_string()),
    ]
}

/// The object printed for `--output json`.
fn attestation_json(attestation: &AttestationData, status: &str, network: &str) -> serde_json::Value {
    serde_json::json!({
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
    })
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

    fn sample() -> AttestationData {
        AttestationData {
            id: 7,
            issuer: "GISSUER".to_string(),
            subject: "GSUBJECT".to_string(),
            timestamp: 1_700_000_000,
            payload_hash: "ab12".to_string(),
            signature: "cd34".to_string(),
            issuer_revoked: false,
            expires_at: None,
        }
    }

    #[test]
    fn status_valid_without_expiry() {
        assert_eq!(attestation_status(&sample()), "valid");
    }

    #[test]
    fn status_revoked_takes_precedence_over_expiry() {
        let mut a = sample();
        a.issuer_revoked = true;
        a.expires_at = Some(1);
        assert_eq!(attestation_status(&a), "revoked");
    }

    #[test]
    fn status_expired_when_expiry_in_past() {
        let mut a = sample();
        a.expires_at = Some(1);
        assert_eq!(attestation_status(&a), "expired");
    }

    #[test]
    fn status_valid_when_expiry_in_future() {
        let mut a = sample();
        a.expires_at = Some(u64::MAX);
        assert_eq!(attestation_status(&a), "valid");
    }

    #[test]
    fn json_output_contains_id_and_subject() {
        let v = attestation_json(&sample(), "valid", "testnet");
        assert_eq!(v["id"], 7);
        assert_eq!(v["subject"], "GSUBJECT");
        assert_eq!(v["status"], "valid");
        assert_eq!(v["network"], "testnet");
        assert!(v["expires_at"].is_null());
    }

    #[test]
    fn plain_record_lists_id_subject_and_never_expiry() {
        let rows = attestation_record(&sample(), "valid");
        assert!(rows.iter().any(|(k, v)| *k == "Attestation ID" && v == "7"));
        assert!(rows.iter().any(|(k, v)| *k == "Subject" && v == "GSUBJECT"));
        assert!(rows.iter().any(|(k, v)| *k == "Expires At" && v == "never"));
    }
}
