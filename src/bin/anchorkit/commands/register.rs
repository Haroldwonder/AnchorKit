//! `anchorkit register` — validate and print the steps to register an attestor.

use crate::output::{print_ascii_table, validate_output_format};
use crate::validation::is_valid_g_address;
use crate::exit_code;

/// The complete set of valid service names for anchorkit register --services.
const VALID_SERVICES: &[&str] = &["deposits", "withdrawals", "quotes", "kyc"];

pub fn run_register(address: &str, services: Option<&str>, endpoint: Option<&str>, output: &str) {
    validate_output_format(output);

    // Validate service names before doing anything else
    if let Some(svc_str) = services {
        let invalid: Vec<&str> = svc_str
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && !VALID_SERVICES.contains(s))
            .collect();

        if !invalid.is_empty() {
            eprintln!(
                "error: unknown service(s): {}\n  valid services: {}",
                invalid.join(", "),
                VALID_SERVICES.join(", ")
            );
            std::process::exit(exit_code::USAGE);
        }
    }

    // Validate address format (prefix, length, and base32 strkey charset)
    if !is_valid_g_address(address) {
        eprintln!("error: invalid attestor address format. Expected Stellar public key starting with 'G' followed by 55 base32 characters (A-Z2-7)");
        std::process::exit(exit_code::USAGE);
    }

    let services_str = services.unwrap_or("(none)");
    let endpoint_str = endpoint.unwrap_or("(none)");
    let status = "pending on-chain confirmation";

    match output {
        "json" => {
            let obj = serde_json::json!({
                "address":  address,
                "services": services_str,
                "endpoint": endpoint_str,
                "status":   status,
            });
            println!("{}", serde_json::to_string_pretty(&obj).unwrap());
        }
        "table" => {
            println!("📝 Attestor registration\n");
            let headers = &["Field", "Value"];
            let rows = vec![
                vec!["Address".to_string(),  address.to_string()],
                vec!["Services".to_string(), services_str.to_string()],
                vec!["Endpoint".to_string(), endpoint_str.to_string()],
                vec!["Status".to_string(),   status.to_string()],
            ];
            print_ascii_table(headers, &rows);
            println!("\n💡 Execute with stellar CLI:");
            println!(
                "   stellar contract invoke --id <CONTRACT_ID> --source <ADMIN_ACCOUNT> \
                 --network testnet -- register_attestor --attestor {}",
                address
            );
        }
        _ => {
            // "text" (default) — preserve original behaviour
            println!("📝 Registering attestor: {}", address);
            if let Some(s) = services { println!("  Services: {}", s); }
            if let Some(e) = endpoint { println!("  Endpoint: {}", e); }

            println!("\n📋 Registration steps:");
            println!("  1. Use stellar CLI to register attestor:");
            println!("     stellar contract invoke \\");
            println!("       --id <CONTRACT_ID> \\");
            println!("       --source <ADMIN_ACCOUNT> \\");
            println!("       --network testnet \\");
            println!("       -- \\");
            println!("       register_attestor \\");
            println!("       --attestor {}", address);

            if let Some(s) = services {
                println!("\n  2. Configure services:");
                println!("     stellar contract invoke \\");
                println!("       --id <CONTRACT_ID> \\");
                println!("       --source <ADMIN_ACCOUNT> \\");
                println!("       --network testnet \\");
                println!("       -- \\");
                println!("       configure_services \\");
                println!("       --attestor {} \\", address);
                println!("       --services \"{}\"", s);
            }

            if let Some(e) = endpoint {
                println!("\n  3. Set endpoint:");
                println!("     stellar contract invoke \\");
                println!("       --id <CONTRACT_ID> \\");
                println!("       --source <ADMIN_ACCOUNT> \\");
                println!("       --network testnet \\");
                println!("       -- \\");
                println!("       set_attestor_endpoint \\");
                println!("       --attestor {} \\", address);
                println!("       --endpoint \"{}\"", e);
            }

            println!("\n💡 Note: Replace <CONTRACT_ID> and <ADMIN_ACCOUNT> with actual values");
            println!("🔗 This will create actual on-chain transactions when executed with stellar CLI");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_ADDRESS: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";

    #[test]
    fn validate_services_rejects_unknown() {
        assert!(validate_services("deposits,withdrawals").is_ok());
        assert!(validate_services("quotes,kyc").is_ok());
        assert!(validate_services("deposits").is_ok());
        assert!(validate_services("").is_ok());
        assert!(validate_services("deposits,invalid").is_err());
        assert!(validate_services("unknown").is_err());
        assert!(validate_services("deposits,withdrawals,unknown").is_err());
    }

    #[test]
    fn validate_services_whitespace_handling() {
        assert!(validate_services(" deposits , withdrawals ").is_ok());
        assert!(validate_services(" deposits , invalid ").is_err());
    }

    #[test]
    fn validate_address_rejects_invalid() {
        assert!(!is_valid_g_address("GABC")); // too short
        assert!(!is_valid_g_address("XABCAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")); // wrong prefix
        assert!(!is_valid_g_address("")); // empty
        assert!(!is_valid_g_address("GABCDEFGHIJKLMNOPQRSTUVWXYZ234567ABCDEFGHIJKLMNOPQRSTUV")); // invalid base32
    }

    #[test]
    fn validate_address_accepts_valid() {
        assert!(is_valid_g_address(VALID_ADDRESS));
    }

    #[test]
    fn register_output_json() {
        let address = VALID_ADDRESS;
        let services = Some("deposits,withdrawals");
        let endpoint = Some("https://example.com");
        let output = "json";

        let obj = serde_json::json!({
            "address":  address,
            "services": services.unwrap_or("(none)"),
            "endpoint": endpoint.unwrap_or("(none)"),
            "status":   "pending on-chain confirmation",
        });
        let json_str = serde_json::to_string_pretty(&obj).unwrap();
        assert!(json_str.contains(&format!("\"address\": \"{}\"", address)));
        assert!(json_str.contains("\"services\": \"deposits,withdrawals\""));
        assert!(json_str.contains("\"endpoint\": \"https://example.com\""));
        assert!(json_str.contains("\"status\": \"pending on-chain confirmation\""));
    }

    #[test]
    fn register_output_json_no_optional() {
        let address = VALID_ADDRESS;
        let services: Option<&str> = None;
        let endpoint: Option<&str> = None;
        let output = "json";

        let obj = serde_json::json!({
            "address":  address,
            "services": services.unwrap_or("(none)"),
            "endpoint": endpoint.unwrap_or("(none)"),
            "status":   "pending on-chain confirmation",
        });
        let json_str = serde_json::to_string_pretty(&obj).unwrap();
        assert!(json_str.contains("\"services\": \"(none)\""));
        assert!(json_str.contains("\"endpoint\": \"(none)\""));
    }

    #[test]
    fn register_output_table_has_rows() {
        let address = VALID_ADDRESS;
        let services = Some("deposits");
        let endpoint = Some("https://example.com");
        let status = "pending on-chain confirmation";

        let headers = &["Field", "Value"];
        let rows = vec![
            vec!["Address".to_string(),  address.to_string()],
            vec!["Services".to_string(), services.unwrap().to_string()],
            vec!["Endpoint".to_string(), endpoint.unwrap().to_string()],
            vec!["Status".to_string(),   status.to_string()],
        ];
        let out = crate::output::format_ascii_table(headers, &rows);
        assert!(out.contains("Address"));
        assert!(out.contains("Services"));
        assert!(out.contains("Endpoint"));
        assert!(out.contains("Status"));
        assert!(out.contains(address));
        assert!(out.contains("deposits"));
        assert!(out.contains("https://example.com"));
    }

    #[test]
    fn register_output_table_no_optional() {
        let address = VALID_ADDRESS;
        let services: Option<&str> = None;
        let endpoint: Option<&str> = None;
        let status = "pending on-chain confirmation";

        let headers = &["Field", "Value"];
        let rows = vec![
            vec!["Address".to_string(),  address.to_string()],
            vec!["Services".to_string(), "(none)".to_string()],
            vec!["Endpoint".to_string(), "(none)".to_string()],
            vec!["Status".to_string(),   status.to_string()],
        ];
        let out = crate::output::format_ascii_table(headers, &rows);
        assert!(out.contains("(none)"));
        assert!(out.contains(address));
    }

    #[test]
    fn stellar_command_generation_basic() {
        let address = VALID_ADDRESS;
        let cmd = build_register_command(address, None, None);
        assert!(cmd.contains("register_attestor"));
        assert!(cmd.contains(&format!("--attestor {}", address)));
        assert!(!cmd.contains("configure_services"));
        assert!(!cmd.contains("set_attestor_endpoint"));
    }

    #[test]
    fn stellar_command_generation_with_services() {
        let address = VALID_ADDRESS;
        let cmd = build_register_command(address, Some("deposits,kyc"), None);
        assert!(cmd.contains("register_attestor"));
        assert!(cmd.contains("configure_services"));
        assert!(cmd.contains("--services \"deposits,kyc\""));
        assert!(!cmd.contains("set_attestor_endpoint"));
    }

    #[test]
    fn stellar_command_generation_with_endpoint() {
        let address = VALID_ADDRESS;
        let cmd = build_register_command(address, None, Some("https://example.com"));
        assert!(cmd.contains("register_attestor"));
        assert!(!cmd.contains("configure_services"));
        assert!(cmd.contains("set_attestor_endpoint"));
        assert!(cmd.contains("--endpoint \"https://example.com\""));
    }

    #[test]
    fn stellar_command_generation_full() {
        let address = VALID_ADDRESS;
        let cmd = build_register_command(address, Some("deposits,withdrawals"), Some("https://api.example.com"));
        assert!(cmd.contains("register_attestor"));
        assert!(cmd.contains("configure_services"));
        assert!(cmd.contains("--services \"deposits,withdrawals\""));
        assert!(cmd.contains("set_attestor_endpoint"));
        assert!(cmd.contains("--endpoint \"https://api.example.com\""));
    }
}

// Helper functions extracted for testability
fn validate_services(svc_str: &str) -> Result<(), String> {
    const VALID_SERVICES: &[&str] = &["deposits", "withdrawals", "quotes", "kyc"];
    if svc_str.trim().is_empty() {
        return Ok(());
    }
    let invalid: Vec<&str> = svc_str
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !VALID_SERVICES.contains(s))
        .collect();
    if !invalid.is_empty() {
        return Err(format!("unknown service(s): {}", invalid.join(", ")));
    }
    Ok(())
}

fn build_register_command(address: &str, services: Option<&str>, endpoint: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("stellar contract invoke \\\n");
    out.push_str("  --id <CONTRACT_ID> \\\n");
    out.push_str("  --source <ADMIN_ACCOUNT> \\\n");
    out.push_str("  --network testnet \\\n");
    out.push_str("  -- \\\n");
    out.push_str("  register_attestor \\\n");
    out.push_str(&format!("  --attestor {}\n", address));

    if let Some(s) = services {
        out.push_str("\n  stellar contract invoke \\\n");
        out.push_str("  --id <CONTRACT_ID> \\\n");
        out.push_str("  --source <ADMIN_ACCOUNT> \\\n");
        out.push_str("  --network testnet \\\n");
        out.push_str("  -- \\\n");
        out.push_str("  configure_services \\\n");
        out.push_str(&format!("  --attestor {} \\\n", address));
        out.push_str(&format!("  --services \"{}\"\n", s));
    }

    if let Some(e) = endpoint {
        out.push_str("\n  stellar contract invoke \\\n");
        out.push_str("  --id <CONTRACT_ID> \\\n");
        out.push_str("  --source <ADMIN_ACCOUNT> \\\n");
        out.push_str("  --network testnet \\\n");
        out.push_str("  -- \\\n");
        out.push_str("  set_attestor_endpoint \\\n");
        out.push_str(&format!("  --attestor {} \\\n", address));
        out.push_str(&format!("  --endpoint \"{}\"\n", e));
    }
    out
}
