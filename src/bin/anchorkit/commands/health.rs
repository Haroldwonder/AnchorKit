//! `anchorkit health` — show live attestor health read from contract storage.

use crate::exit_code;
use crate::output::{format_ascii_table, validate_output_format};
use crate::settings::{contract_id_or_placeholder, resolve_network};
use crate::soroban_rpc::{get_health_rpc, health_config, HealthData};
use std::time::Duration;

/// Health state classification for exit code mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HealthState {
    Healthy,
    Degraded,
    Unreachable,
}

impl HealthState {
    fn from_record(record: &HealthData) -> Self {
        if record.availability_percent == 0 {
            HealthState::Unreachable
        } else if record.availability_percent < 90 || record.latency_ms > 5000 {
            HealthState::Degraded
        } else {
            HealthState::Healthy
        }
    }

    fn aggregate(states: &[HealthState]) -> Self {
        if states.iter().any(|s| *s == HealthState::Unreachable) {
            HealthState::Unreachable
        } else if states.iter().any(|s| *s == HealthState::Degraded) {
            HealthState::Degraded
        } else {
            HealthState::Healthy
        }
    }

    fn exit_code(&self) -> i32 {
        match self {
            HealthState::Healthy => 0,
            HealthState::Degraded => exit_code::CONTRACT,
            HealthState::Unreachable => exit_code::NETWORK,
        }
    }
}

pub fn run_health(
    attestor: Option<&str>,
    watch: bool,
    interval: u64,
    output: &str,
    network_flag: Option<&str>,
    timeout: u64,
) {
    validate_output_format(output);

    // Validate timeout upfront (both watch and non-watch modes)
    if timeout == 0 {
        eprintln!("❌ Invalid timeout '0'. --timeout must be greater than 0 seconds");
        std::process::exit(exit_code::USAGE);
    }

    // Issue #1493: respect the configured network and fail clearly when the
    // contract / RPC endpoint are not configured instead of printing samples.
    let network = resolve_network(network_flag);
    if let Err(e) = health_config(&network) {
        eprintln!("❌ Health check not configured: {}", e);
        std::process::exit(exit_code::CONFIG);
    }

    if watch {
        if interval == 0 {
            eprintln!("❌ Invalid interval '0'. --interval must be greater than 0 seconds");
            std::process::exit(exit_code::USAGE);
        }
        eprintln!("👀 Watch mode enabled (interval: {}s, timeout: {}s) — press Ctrl+C to stop", interval, timeout);
        loop {
            if let Err(e) = render_health(attestor, output, &network, timeout) {
                eprintln!("❌ {}", e);
            }
            std::thread::sleep(Duration::from_secs(interval));
        }
    }

    let health_state = match render_health(attestor, output, &network, timeout) {
        Ok(state) => state,
        Err(e) => {
            eprintln!("❌ {}", e);
            // Classify RPC/network errors correctly (NETWORK/CONTRACT/USAGE/CONFIG)
            std::process::exit(exit_code::exit_code_for_rpc_error(&e));
        }
    };

    // Exit with health-based code (non-watch mode only)
    std::process::exit(health_state.exit_code());
}

/// Formats and prints health records. Extracted for testability.
fn format_health(records: &[HealthData], attestor: Option<&str>, output: &str, network: &str) -> String {
    let mut out = String::new();
    match output {
        "json" => {
            let json_records: Vec<serde_json::Value> = records
                .iter()
                .map(|r| serde_json::json!({
                    "anchor":               r.anchor,
                    "latency_ms":           r.latency_ms,
                    "failure_count":        r.failure_count,
                    "availability_percent": r.availability_percent,
                }))
                .collect();
            out.push_str(&serde_json::to_string_pretty(&json_records).unwrap());
        }
        "table" => {
            out.push_str(&format!("🏥 Health status ({})\n\n", network));
            let headers = &["Anchor", "Latency (ms)", "Failures", "Availability (%)"];
            let rows: Vec<Vec<String>> = records
                .iter()
                .map(|r| vec![
                    r.anchor.clone(),
                    r.latency_ms.to_string(),
                    r.failure_count.to_string(),
                    r.availability_percent.to_string(),
                ])
                .collect();
            if records.is_empty() {
                out.push_str("  No health status recorded for any attestor\n");
            } else {
                out.push_str(&format_ascii_table(headers, &rows));
            }
            if let Some(addr) = attestor {
                out.push_str(&format!(
                    "\n💡 Health score:\n   stellar contract invoke --id {} --source <ACCOUNT> \
                     --network {} -- get_anchor_health_score --anchor {}",
                    contract_id_or_placeholder(), network, addr
                ));
            }
        }
        _ => {
            // "text" (default)
            if let Some(addr) = attestor {
                out.push_str(&format!("🏥 Health for attestor: {} ({})\n", addr, network));
            } else {
                out.push_str(&format!("🏥 Health for all attestors ({}):\n", network));
            }
            if records.is_empty() {
                out.push_str("  No health status recorded for any attestor\n");
            }
            for r in records {
                out.push_str(&format!(
                    "  anchor={} latency={}ms failures={} availability={}%\n",
                    r.anchor, r.latency_ms, r.failure_count, r.availability_percent
                ));
            }
            if let Some(addr) = attestor {
                out.push_str(&format!(
                    "\n📋 Health score:\n  stellar contract invoke \\\n    --id {} \\\n    --source <ACCOUNT> \\\n    --network {} \\\n    -- \\\n    get_anchor_health_score \\\n    --anchor {}\n",
                    contract_id_or_placeholder(), network, addr
                ));
            }
        }
    }
    out
}

fn render_health(
    attestor: Option<&str>,
    output: &str,
    network: &str,
    timeout_secs: u64,
) -> Result<HealthState, String> {
    // Live health records read from the contract's HealthStatus storage
    // (the data returned by `get_health_status`).
    let records = get_health_rpc(attestor, network, Some(timeout_secs))?;

    // Compute aggregate health state for exit code
    let states: Vec<HealthState> = records.iter().map(HealthState::from_record).collect();
    let aggregate = HealthState::aggregate(&states);

    let formatted = format_health(&records, attestor, output, network);
    println!("{}", formatted);
    Ok(aggregate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soroban_rpc::HealthData;

    fn sample_records() -> Vec<HealthData> {
        vec![
            HealthData {
                anchor: "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF".to_string(),
                latency_ms: 150,
                failure_count: 0,
                availability_percent: 100,
            },
            HealthData {
                anchor: "GCJOHNSTONEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPL".to_string(),
                latency_ms: 2500,
                failure_count: 15,
                availability_percent: 60,
            },
        ]
    }

    #[test]
    fn format_health_text_shows_all_records() {
        let records = sample_records();
        let out = format_health(&records, None, "text", "testnet");
        assert!(out.contains("Health for all attestors (testnet)"));
        assert!(out.contains("latency=150ms"));
        assert!(out.contains("failures=0"));
        assert!(out.contains("availability=100%"));
        assert!(out.contains("latency=2500ms"));
        assert!(out.contains("failures=15"));
        assert!(out.contains("availability=60%"));
    }

    #[test]
    fn format_health_text_shows_specific_attestor() {
        let records = sample_records();
        let addr = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        let out = format_health(&records, Some(addr), "text", "testnet");
        assert!(out.contains(&format!("Health for attestor: {} (testnet)", addr)));
        assert!(out.contains("Health score:"));
        assert!(out.contains("get_anchor_health_score"));
        assert!(out.contains(addr));
    }

    #[test]
    fn format_health_text_empty_records() {
        let records = vec![];
        let out = format_health(&records, None, "text", "testnet");
        assert!(out.contains("No health status recorded for any attestor"));
    }

    #[test]
    fn format_health_json_output() {
        let records = sample_records();
        let out = format_health(&records, None, "json", "testnet");
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(json.is_array());
        let arr = json.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["anchor"], "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF");
        assert_eq!(arr[0]["latency_ms"], 150);
        assert_eq!(arr[0]["failure_count"], 0);
        assert_eq!(arr[0]["availability_percent"], 100);
    }

    #[test]
    fn format_health_json_empty() {
        let records = vec![];
        let out = format_health(&records, None, "json", "testnet");
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(json.as_array().unwrap().is_empty());
    }

    #[test]
    fn format_health_table_output() {
        let records = sample_records();
        let out = format_health(&records, None, "table", "testnet");
        assert!(out.contains("Health status (testnet)"));
        // Verify table structure: separators, headers, and data presence
        assert!(out.contains("+")); // at least one separator line
        assert!(out.contains("| Anchor")); // header row
        assert!(out.contains("| Latency (ms)"));
        assert!(out.contains("| Failures"));
        assert!(out.contains("| Availability (%)"));
        // Data rows present
        assert!(out.contains("GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"));
        assert!(out.contains("150"));
        assert!(out.contains("GCJOHNSTONEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPL"));
        assert!(out.contains("2500"));
        // Footer separator
        assert!(out.lines().last().unwrap().starts_with("+")); // ends with separator
    }

    #[test]
    fn format_health_table_with_specific_attestor() {
        let records = sample_records();
        let addr = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        let out = format_health(&records, Some(addr), "table", "testnet");
        assert!(out.contains("Health score:"));
        assert!(out.contains(addr));
        // Verify specific attestor table structure
        assert!(out.contains("+")); // separator
        assert!(out.contains("| Anchor"));
        assert!(out.contains("| Latency (ms)"));
        assert!(out.contains("| Failures"));
        assert!(out.contains("| Availability (%)"));
        assert!(out.contains(addr));
        assert!(out.contains("150"));
        assert!(out.contains("0"));
        assert!(out.contains("100"));
    }

    #[test]
    fn format_health_table_empty() {
        let records = vec![];
        let out = format_health(&records, None, "table", "testnet");
        assert!(out.contains("No health status recorded for any attestor"));
    }

    #[test]
    fn format_health_various_health_states() {
        // healthy: high availability, low latency, no failures
        let healthy = HealthData {
            anchor: "GHEALTHYEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMP".to_string(),
            latency_ms: 50,
            failure_count: 0,
            availability_percent: 100,
        };
        // degraded: some failures, lower availability
        let degraded = HealthData {
            anchor: "GDEGRADEDEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPL".to_string(),
            latency_ms: 1000,
            failure_count: 10,
            availability_percent: 75,
        };
        // unreachable: zero availability
        let unreachable = HealthData {
            anchor: "GUNREACHABLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMP".to_string(),
            latency_ms: 0,
            failure_count: 100,
            availability_percent: 0,
        };
        let records = vec![healthy, degraded, unreachable];
        let out = format_health(&records, None, "text", "testnet");
        assert!(out.contains("availability=100%"));
        assert!(out.contains("availability=75%"));
        assert!(out.contains("availability=0%"));
        assert!(out.contains("latency=50ms"));
        assert!(out.contains("latency=1000ms"));
    }

    #[test]
    fn health_state_classification() {
        let healthy = HealthData {
            anchor: "GHEALTHYEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMP".to_string(),
            latency_ms: 50,
            failure_count: 0,
            availability_percent: 100,
        };
        let degraded_avail = HealthData {
            anchor: "GDEGRADED1EXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPL".to_string(),
            latency_ms: 50,
            failure_count: 0,
            availability_percent: 80, // < 90
        };
        let degraded_latency = HealthData {
            anchor: "GDEGRADED2EXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPL".to_string(),
            latency_ms: 6000, // > 5000
            failure_count: 0,
            availability_percent: 100,
        };
        let unreachable = HealthData {
            anchor: "GUNREACHABEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMP".to_string(),
            latency_ms: 0,
            failure_count: 100,
            availability_percent: 0,
        };

        assert_eq!(HealthState::from_record(&healthy), HealthState::Healthy);
        assert_eq!(HealthState::from_record(&degraded_avail), HealthState::Degraded);
        assert_eq!(HealthState::from_record(&degraded_latency), HealthState::Degraded);
        assert_eq!(HealthState::from_record(&unreachable), HealthState::Unreachable);
    }

    #[test]
    fn health_state_classification_boundaries() {
        let mk = |avail: u32, latency: u64| HealthData {
            anchor: "GBOUNDARYEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMPLEEXAMP".to_string(),
            latency_ms: latency,
            failure_count: 0,
            availability_percent: avail,
        };
        // Exactly at the thresholds → Healthy
        assert_eq!(HealthState::from_record(&mk(90, 5000)), HealthState::Healthy);
        assert_eq!(HealthState::from_record(&mk(100, 0)), HealthState::Healthy);
        // Just below availability threshold → Degraded
        assert_eq!(HealthState::from_record(&mk(89, 100)), HealthState::Degraded);
        // Just above latency threshold → Degraded
        assert_eq!(HealthState::from_record(&mk(100, 5001)), HealthState::Degraded);
        // Zero availability wins over everything → Unreachable
        assert_eq!(HealthState::from_record(&mk(0, 0)), HealthState::Unreachable);
    }

    #[test]
    fn health_state_aggregate() {
        assert_eq!(
            HealthState::aggregate(&[HealthState::Healthy, HealthState::Healthy]),
            HealthState::Healthy
        );
        assert_eq!(
            HealthState::aggregate(&[HealthState::Healthy, HealthState::Degraded]),
            HealthState::Degraded
        );
        assert_eq!(
            HealthState::aggregate(&[HealthState::Healthy, HealthState::Unreachable]),
            HealthState::Unreachable
        );
        assert_eq!(
            HealthState::aggregate(&[HealthState::Degraded, HealthState::Unreachable]),
            HealthState::Unreachable
        );
        assert_eq!(HealthState::aggregate(&[]), HealthState::Healthy);
    }

    #[test]
    fn health_state_exit_codes() {
        assert_eq!(HealthState::Healthy.exit_code(), 0);
        assert_eq!(HealthState::Degraded.exit_code(), exit_code::CONTRACT);
        assert_eq!(HealthState::Unreachable.exit_code(), exit_code::NETWORK);
    }

    #[test]
    fn empty_records_aggregate_to_healthy() {
        // Empty records vector → aggregate Healthy (exit 0)
        // This is the current design: no data = no known issues = healthy.
        // Output will show "No health status recorded for any attestor".
        let states: Vec<HealthState> = vec![].iter().map(HealthState::from_record).collect();
        let aggregate = HealthState::aggregate(&states);
        assert_eq!(aggregate, HealthState::Healthy);
        assert_eq!(aggregate.exit_code(), 0);
    }
}
