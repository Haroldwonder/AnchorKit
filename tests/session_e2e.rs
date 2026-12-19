//! End-to-end tests for `anchorkit session` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

const VALID_INITIATOR: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";

fn clean_env(mut cmd: Command) -> Command {
    cmd.env_remove("ANCHORKIT_CONTRACT_ID");
    cmd.env_remove("SOROBAN_CONTRACT_ID");
    cmd.env_remove("ANCHORKIT_NETWORK");
    cmd.env_remove("SOROBAN_NETWORK");
    cmd.env_remove("STELLAR_SECRET_KEY");
    cmd.env_remove("SOROBAN_SECRET_KEY");
    cmd.env_remove("ANCHORKIT_SECRET_KEY");
    cmd
}

#[test]
fn session_create_missing_secret_key() {
    let mut cmd = binary();
    cmd.arg("session")
        .arg("create")
        .arg("--initiator")
        .arg(VALID_INITIATOR);
    clean_env(cmd).assert()
        .failure()
        .code(3) // CONFIG - secret key not set
        .stderr(predicate::str::contains("STELLAR_SECRET_KEY"));
}

#[test]
fn session_create_with_missing_initiator() {
    let mut cmd = binary();
    cmd.arg("session").arg("create");
    clean_env(cmd).assert()
        .failure()
        .code(3) // CONFIG - secret key not set
        .stderr(predicate::str::contains("STELLAR_SECRET_KEY"));
}

#[test]
fn session_get_missing_contract_id() {
    let mut cmd = binary();
    cmd.arg("session").arg("get").arg("42");
    clean_env(cmd).assert()
        .failure()
        .code(4) // NETWORK - no contract ID configured
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn session_get_with_invalid_id_zero() {
    let mut cmd = binary();
    cmd.arg("session").arg("get").arg("0");
    clean_env(cmd).assert()
        .failure()
        .code(4) // NETWORK - no contract ID configured before session lookup
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn session_list_missing_contract_id() {
    let mut cmd = binary();
    cmd.arg("session").arg("list");
    clean_env(cmd).assert()
        .failure()
        .code(4) // NETWORK - no contract ID configured
        .stderr(predicate::str::contains("no contract ID configured"))
        .stdout(predicate::str::contains("Fetching sessions"));
}

#[test]
fn session_list_json_format() {
    let mut cmd = binary();
    cmd.arg("session")
        .arg("list")
        .arg("--format")
        .arg("json");
    clean_env(cmd).assert()
        .failure()
        .code(4) // NETWORK
        .stderr(predicate::str::contains("no contract ID configured"))
        .stdout(predicate::str::contains("Fetching sessions"));
}

#[test]
fn session_list_json_pretty() {
    let mut cmd = binary();
    cmd.arg("session")
        .arg("list")
        .arg("--format")
        .arg("json")
        .arg("--pretty");
    clean_env(cmd).assert()
        .failure()
        .code(4)
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn session_list_csv_format() {
    let mut cmd = binary();
    cmd.arg("session")
        .arg("list")
        .arg("--format")
        .arg("csv");
    clean_env(cmd).assert()
        .failure()
        .code(4)
        .stderr(predicate::str::contains("no contract ID configured"));
}

#[test]
fn session_list_invalid_format() {
    let mut cmd = binary();
    cmd.arg("session")
        .arg("list")
        .arg("--format")
        .arg("invalid");
    clean_env(cmd).assert()
        .failure()
        .code(2) // USAGE
        .stderr(predicate::str::contains("unsupported format"));
}

#[test]
fn session_list_with_limit() {
    let mut cmd = binary();
    cmd.arg("session")
        .arg("list")
        .arg("--limit")
        .arg("10");
    clean_env(cmd).assert()
        .failure()
        .code(4)
        .stderr(predicate::str::contains("no contract ID configured"))
        .stdout(predicate::str::contains("limit: 10"));
}

#[test]
fn session_help_shows_all_subcommands() {
    let mut cmd = binary();
    cmd.arg("session").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("create"))
        .stdout(predicate::str::contains("get"))
        .stdout(predicate::str::contains("list"));
}

#[test]
fn session_create_help_shows_flags() {
    let mut cmd = binary();
    cmd.arg("session").arg("create").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--initiator"));
}

#[test]
fn session_list_help_shows_flags() {
    let mut cmd = binary();
    cmd.arg("session").arg("list").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("--format"))
        .stdout(predicate::str::contains("--pretty"))
        .stdout(predicate::str::contains("--limit"));
}
