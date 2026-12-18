//! End-to-end tests for `anchorkit query` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn query_missing_transaction_id() {
    let mut cmd = binary();
    cmd.arg("query")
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
fn query_invalid_transaction_id_not_numeric() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("not-a-number")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid attestation ID"));
}

#[test]
fn query_invalid_transaction_id_negative() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id=-1")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid attestation ID"));
}

#[test]
fn query_invalid_transaction_id_float() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("1.5")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid attestation ID"));
}

#[test]
fn query_invalid_output_format() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("42")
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
fn query_valid_basic() {
    // Query with valid ID but no contract configured -> should fail with CONFIG
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("42")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG - missing contract ID
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn query_output_json_flag() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("42")
        .arg("--output")
        .arg("json")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn query_output_table_flag() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("42")
        .arg("--output")
        .arg("table")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn query_network_flag() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("42")
        .arg("--network")
        .arg("mainnet")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3) // CONFIG
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn query_help_shows_all_flags() {
    let mut cmd = binary();
    cmd.arg("query").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--transaction-id"))
        .stdout(predicate::str::contains("--output"))
        .stdout(predicate::str::contains("--network"));
}

#[test]
fn query_with_contract_id_env() {
    // With contract ID set but no RPC, should fail with NETWORK error
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("42")
        .env("ANCHORKIT_CONTRACT_ID", "CBM3NN2TFW5PZ5BHFGCBZOLAH7DBC4TSATLN6KRHVDBTXGLDV3D4ZFJG")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(4) // NETWORK - RPC unreachable
        .stderr(predicate::str::contains("Failed to query attestation"));
}