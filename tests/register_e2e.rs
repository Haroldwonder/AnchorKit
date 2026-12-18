//! End-to-end tests for `anchorkit register` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

const VALID_ADDRESS: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";

#[test]
fn register_missing_address() {
    let mut cmd = binary();
    cmd.arg("register")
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
fn register_invalid_address_format() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg("INVALID")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("invalid attestor address"));
}

#[test]
fn register_invalid_services_unknown() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("deposits,invalid_service")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("unknown service"));
}

#[test]
fn register_invalid_services_multiple_unknown() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("unknown1,unknown2")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("unknown service"));
}

#[test]
fn register_invalid_output_format() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--output")
        .arg("invalid")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid output format"));
}

#[test]
fn register_valid_basic() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Registering attestor"))
        .stdout(predicate::str::contains(VALID_ADDRESS))
        .stdout(predicate::str::contains("stellar contract invoke"))
        .stdout(predicate::str::contains("register_attestor"))
        .stdout(predicate::str::contains("<CONTRACT_ID>"))
        .stdout(predicate::str::contains("<ADMIN_ACCOUNT>"));
}

#[test]
fn register_valid_with_services() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("deposits,withdrawals")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Services: deposits,withdrawals"))
        .stdout(predicate::str::contains("configure_services"))
        .stdout(predicate::str::contains("--services \"deposits,withdrawals\""));
}

#[test]
fn register_valid_with_endpoint() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--endpoint")
        .arg("https://example.com/api")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Endpoint: https://example.com/api"))
        .stdout(predicate::str::contains("set_attestor_endpoint"))
        .stdout(predicate::str::contains("--endpoint \"https://example.com/api\""));
}

#[test]
fn register_valid_full() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("deposits,kyc")
        .arg("--endpoint")
        .arg("https://api.example.com")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Services: deposits,kyc"))
        .stdout(predicate::str::contains("Endpoint: https://api.example.com"))
        .stdout(predicate::str::contains("configure_services"))
        .stdout(predicate::str::contains("set_attestor_endpoint"))
        .stdout(predicate::str::contains("--services \"deposits,kyc\""))
        .stdout(predicate::str::contains("--endpoint \"https://api.example.com\""));
}

#[test]
fn register_output_json() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("deposits,withdrawals")
        .arg("--endpoint")
        .arg("https://example.com")
        .arg("--output")
        .arg("json")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("\"address\""))
        .stdout(predicate::str::contains("\"services\": \"deposits,withdrawals\""))
        .stdout(predicate::str::contains("\"endpoint\": \"https://example.com\""))
        .stdout(predicate::str::contains("\"status\": \"pending on-chain confirmation\""));
}

#[test]
fn register_output_table() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("deposits")
        .arg("--output")
        .arg("table")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Attestor registration"))
        .stdout(predicate::str::contains("Address"))
        .stdout(predicate::str::contains("Services"))
        .stdout(predicate::str::contains("Endpoint"))
        .stdout(predicate::str::contains("Status"))
        .stdout(predicate::str::contains(VALID_ADDRESS));
}

#[test]
fn register_output_table_no_optional() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--output")
        .arg("table")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("(none)"))
        .stdout(predicate::str::contains(VALID_ADDRESS));
}

#[test]
fn register_services_whitespace_handling() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg(" deposits , withdrawals ")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("deposits"))
        .stdout(predicate::str::contains("withdrawals"));
    // Note: whitespace is preserved in the output for the stellar CLI command
    // but validation trims it. This test just confirms it doesn't error.
}

#[test]
fn register_help_shows_all_flags() {
    let mut cmd = binary();
    cmd.arg("register").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--address"))
        .stdout(predicate::str::contains("--services"))
        .stdout(predicate::str::contains("--endpoint"))
        .stdout(predicate::str::contains("--output"));
}