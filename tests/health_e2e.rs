//! End-to-end tests for `anchorkit health` command.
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
fn health_invalid_output_format() {
    let mut cmd = binary();
    cmd.arg("health")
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
fn health_missing_contract_id() {
    let mut cmd = binary();
    cmd.arg("health")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG
        .stderr(predicate::str::contains("not configured"));
}

#[test]
fn health_watch_invalid_interval_zero() {
    let mut cmd = binary();
    cmd.arg("health")
        .arg("--watch")
        .arg("--interval")
        .arg("0")
        .env("ANCHORKIT_CONTRACT_ID", valid_contract_id())
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid interval"));
}

#[test]
fn health_watch_invalid_timeout_zero() {
    let mut cmd = binary();
    cmd.arg("health")
        .arg("--watch")
        .arg("--interval")
        .arg("1")
        .arg("--timeout")
        .arg("0")
        .env("ANCHORKIT_CONTRACT_ID", valid_contract_id())
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid timeout"));
}

#[test]
fn health_invalid_timeout_zero_non_watch() {
    // --timeout 0 should be rejected even in non-watch mode
    let mut cmd = binary();
    cmd.arg("health")
        .arg("--timeout")
        .arg("0")
        .env("ANCHORKIT_CONTRACT_ID", valid_contract_id())
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid timeout"));
}

#[test]
fn health_help_shows_timeout_flag() {
    let mut cmd = binary();
    cmd.arg("health")
        .arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--timeout"));
}

#[test]
fn health_help_shows_watch_and_interval() {
    let mut cmd = binary();
    cmd.arg("health")
        .arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--watch"))
        .stdout(predicate::str::contains("--interval"));
}