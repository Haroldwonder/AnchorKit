//! End-to-end tests for `anchorkit attest` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn valid_contract_id() -> &'static str {
    // Valid contract ID format: 'C' + 55 base32 chars (A-Z, 2-7)
    "CBM3NN2TFW5PZ5BHFGCBZOLAH7DBC4TSATLN6KRHVDBTXGLDV3D4ZFJG"
}

fn valid_subject() -> &'static str {
    "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"
}

fn valid_payload_hash() -> &'static str {
    "a123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
}

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn attest_missing_subject() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--payload-hash")
        .arg(valid_payload_hash())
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
fn attest_missing_payload_hash() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("required"));
}

#[test]
fn attest_invalid_subject_format() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg("INVALID")
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid subject address"));
}

#[test]
fn attest_invalid_payload_hash_format() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg("not-hex")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid payload hash"));
}

#[test]
fn attest_payload_hash_wrong_length() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg("abc") // too short
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid payload hash"));
}

#[test]
fn attest_invalid_schema_id_format() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .arg("--schema-id")
        .arg("invalid-schema") // hyphen not allowed
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid schema ID"));
}

#[test]
fn attest_schema_id_too_long() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .arg("--schema-id")
        .arg(&"a".repeat(33)) // too long
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("Invalid schema ID"));
}

#[test]
fn attest_valid_basic() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Submitting attestation"))
        .stdout(predicate::str::contains("Subject:"))
        .stdout(predicate::str::contains("Payload Hash:"))
        .stdout(predicate::str::contains("stellar contract invoke"))
        .stdout(predicate::str::contains("submit_attestation"))
        .stdout(predicate::str::contains("--subject"))
        .stdout(predicate::str::contains("--payload-hash"));
}

#[test]
fn attest_valid_with_session() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .arg("--session")
        .arg("12345")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Session: 12345"))
        .stdout(predicate::str::contains("submit_attestation_with_session"))
        .stdout(predicate::str::contains("--session 12345"));
}

#[test]
fn attest_valid_with_schema() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .arg("--schema-id")
        .arg("kyc_result_v1")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Schema ID: kyc_result_v1"))
        .stdout(predicate::str::contains("submit_attestation_with_schema"))
        .stdout(predicate::str::contains("--schema-id kyc_result_v1"));
}

#[test]
fn attest_valid_with_session_and_schema() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .arg("--session")
        .arg("12345")
        .arg("--schema-id")
        .arg("kyc_result_v1")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Session: 12345"))
        .stdout(predicate::str::contains("Schema ID: kyc_result_v1"))
        .stdout(predicate::str::contains("submit_session_with_schema"))
        .stdout(predicate::str::contains("--session 12345"))
        .stdout(predicate::str::contains("--schema-id kyc_result_v1"));
}

#[test]
fn attest_network_flag() {
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .arg("--network")
        .arg("mainnet")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--network mainnet"));
}

#[test]
fn attest_help_shows_all_flags() {
    let mut cmd = binary();
    cmd.arg("attest").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--subject"))
        .stdout(predicate::str::contains("--payload-hash"))
        .stdout(predicate::str::contains("--session"))
        .stdout(predicate::str::contains("--schema-id"))
        .stdout(predicate::str::contains("--network"));
}

#[test]
fn attest_missing_contract_id_shows_placeholder() {
    // Without ANCHORKIT_CONTRACT_ID, the output should contain the placeholder
    let mut cmd = binary();
    cmd.arg("attest")
        .arg("--subject")
        .arg(valid_subject())
        .arg("--payload-hash")
        .arg(valid_payload_hash())
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("<CONTRACT_ID>"))
        .stdout(predicate::str::contains("<ATTESTOR_ACCOUNT>"));
}