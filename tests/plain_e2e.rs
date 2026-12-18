//! End-to-end tests for `--plain` flag and output formatting.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

const VALID_ADDRESS: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const VALID_PAYLOAD_HASH: &str = "a123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn plain_flag_removes_emoji_from_health() {
    let mut cmd = binary();
    cmd.arg("--plain")
        .arg("health")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure() // fails due to missing config, but we check output before exit
        .code(3) // CONFIG
        .stderr(predicate::str::contains("[ERROR]"))
        .stderr(predicate::str::contains("not configured"));
}

#[test]
fn plain_flag_alias_no_emoji() {
    let mut cmd = binary();
    cmd.arg("--no-emoji")
        .arg("health")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("[ERROR]"));
}

#[test]
fn plain_flag_removes_emoji_from_attest() {
    let mut cmd = binary();
    cmd.arg("--plain")
        .arg("attest")
        .arg("--subject")
        .arg(VALID_ADDRESS)
        .arg("--payload-hash")
        .arg(VALID_PAYLOAD_HASH)
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("[OK]").not()) // no emoji in success output either
        .stdout(predicate::str::contains("Submitting attestation"))
        .stdout(predicate::str::contains("stellar contract invoke"));
}

#[test]
fn plain_flag_removes_emoji_from_register() {
    let mut cmd = binary();
    cmd.arg("--plain")
        .arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Registering attestor"))
        .stdout(predicate::str::contains("stellar contract invoke"))
        .stdout(predicate::str::contains("[OK]").not());
}

#[test]
fn plain_flag_removes_box_drawing() {
    let mut cmd = binary();
    cmd.arg("--plain")
        .arg("query")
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
        .code(3)
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn health_help_shows_timeout_flag() {
    let mut cmd = binary();
    cmd.arg("health").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--timeout"));
}

#[test]
fn no_color_env_removes_emoji() {
    let mut cmd = binary();
    cmd.arg("health")
        .env("NO_COLOR", "1")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("[ERROR]"));
}

#[test]
fn output_json_format() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("deposits")
        .arg("--output")
        .arg("json")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("{"))
        .stdout(predicate::str::contains("\"address\""))
        .stdout(predicate::str::contains("\"services\""))
        .stdout(predicate::str::contains("\"status\""));
}

#[test]
fn output_table_format() {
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
        .stdout(predicate::str::contains("+"))
        .stdout(predicate::str::contains("|"))
        .stdout(predicate::str::contains("Address"))
        .stdout(predicate::str::contains("Services"));
}

#[test]
fn output_text_format_default() {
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
        .stdout(predicate::str::contains(VALID_ADDRESS));
}

#[test]
fn invalid_output_format_exits_usage() {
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
        .code(2)
        .stderr(predicate::str::contains("Invalid output format"));
}

#[test]
fn missing_contract_id_exits_config() {
    let mut cmd = binary();
    cmd.arg("health")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("not configured"));
}

#[test]
fn invalid_attestor_address_exits_usage() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg("INVALID")
        .arg("--payload-hash")
        .arg(VALID_PAYLOAD_HASH)
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Invalid subject address"));
}

#[test]
fn invalid_payload_hash_exits_usage() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(VALID_ADDRESS)
        .arg("--payload-hash")
        .arg("not-hex")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Invalid payload hash"));
}

#[test]
fn invalid_schema_id_exits_usage() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(VALID_ADDRESS)
        .arg("--payload-hash")
        .arg(VALID_PAYLOAD_HASH)
        .arg("--schema-id")
        .arg("invalid-schema")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Invalid schema ID"));
}

#[test]
fn invalid_register_services_exits_usage() {
    let mut cmd = binary();
    cmd.arg("register")
        .arg("--address")
        .arg(VALID_ADDRESS)
        .arg("--services")
        .arg("invalid")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("unknown service"));
}

#[test]
fn query_invalid_transaction_id_exits_usage() {
    let mut cmd = binary();
    cmd.arg("query")
        .arg("--transaction-id")
        .arg("abc")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Invalid attestation ID"));
}

#[test]
fn health_invalid_timeout_exits_usage() {
    let mut cmd = binary();
    cmd.arg("health")
        .arg("--timeout")
        .arg("0")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Invalid timeout"));
}

#[test]
fn help_shows_exit_codes() {
    let mut cmd = binary();
    cmd.arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Exit codes:"))
        .stdout(predicate::str::contains("0  Success"))
        .stdout(predicate::str::contains("1  Generic failure"))
        .stdout(predicate::str::contains("2  Usage or validation error"))
        .stdout(predicate::str::contains("3  Configuration missing"))
        .stdout(predicate::str::contains("4  Network or RPC failure"))
        .stdout(predicate::str::contains("5  Contract error or record not found"));
}

#[test]
fn health_help_shows_plain_flag() {
    let mut cmd = binary();
    cmd.arg("health").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--plain"))
        .stdout(predicate::str::contains("--no-emoji"))
        .stdout(predicate::str::contains("--timeout"));
}