//! End-to-end tests for `anchorkit export-audit` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn valid_contract_id() -> &'static str {
    // Valid contract ID format: 'C' + 55 base32 chars (A-Z, 2-7)
    "CBM3NN2TFW5PZ5BHFGCBZOLAH7DBC4TSATLN6KRHVDBTXGLDV3D4ZFJG"
}

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn export_audit_missing_contract_id() {
    let mut cmd = binary();
    cmd.arg("export-audit")
        .arg("--output")
        .arg("/tmp/test.json")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG
        .stderr(predicate::str::contains("configured"));
}

#[test]
fn export_audit_invalid_format() {
    let mut cmd = binary();
    cmd.arg("export-audit")
        .arg("--format")
        .arg("xml")
        .arg("--output")
        .arg("/tmp/test.xml")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("unsupported format 'xml'"));
}

#[test]
fn export_audit_json_format() {
    let mut cmd = binary();
    cmd.arg("export-audit")
        .arg("--format")
        .arg("json")
        .arg("--output")
        .arg("/tmp/test.json")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG - no contract ID
        .stderr(predicate::str::contains("configured"));
}

#[test]
fn export_audit_csv_format() {
    let mut cmd = binary();
    cmd.arg("export-audit")
        .arg("--format")
        .arg("csv")
        .arg("--output")
        .arg("/tmp/test.csv")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG - no contract ID
        .stderr(predicate::str::contains("configured"));
}

#[test]
fn export_audit_missing_output() {
    let mut cmd = binary();
    cmd.arg("export-audit")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE - clap will error on missing required arg
        .stderr(predicate::str::contains("required"));
}

#[test]
fn export_audit_invalid_parent_directory() {
    let mut cmd = binary();
    cmd.arg("export-audit")
        .arg("--output")
        .arg("/nonexistent/dir/test.json")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("parent directory"));
}