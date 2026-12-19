//! End-to-end tests for `anchorkit validate` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

fn valid_json_config() -> &'static str {
    r#"{
        "contract": {"name": "mycontract", "version": "1.0.0", "network": "stellar-testnet"},
        "attestors": {
            "registry": [
                {
                    "name": "attestor1",
                    "address": "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
                    "endpoint": "https://example.com",
                    "role": "attestor",
                    "enabled": true
                }
            ]
        },
        "sessions": {
            "enable_session_tracking": true,
            "session_timeout_seconds": 300,
            "operations_per_session": 100,
            "audit_log_retention_days": 365
        }
    }"#
}

fn valid_toml_config() -> &'static str {
    r#"contract = { name = "b", version = "2.0.0", network = "stellar-testnet" }"#
}

#[test]
fn validate_missing_path() {
    let mut cmd = binary();
    cmd.arg("validate");
    cmd.assert()
        .failure()
        .code(2) // USAGE - clap requires the path arg
        .stderr(predicate::str::contains("required"));
}

#[test]
fn validate_valid_json_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("valid.json");
    std::fs::write(&path, valid_json_config()).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid configuration"));
}

#[test]
fn validate_invalid_json_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid.json");
    std::fs::write(&path, "{invalid json").unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("invalid JSON"));
}

#[test]
fn validate_missing_required_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.json");
    std::fs::write(&path, r#"{"attestors": {"registry": []}}"#).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("invalid configuration"))
        .stdout(predicate::str::contains("field 'contract' is missing"));
}

#[test]
fn validate_unsupported_extension() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    std::fs::write(&path, "key: value").unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("unsupported format"));
}

#[test]
fn validate_nonexistent_path() {
    let mut cmd = binary();
    cmd.arg("validate").arg("/nonexistent/config.json");
    cmd.assert()
        .failure()
        .code(3) // CONFIG
        .stderr(predicate::str::contains("does not exist"));
}

#[test]
fn validate_directory_with_valid_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.json"), valid_json_config()).unwrap();
    std::fs::write(dir.path().join("b.toml"), valid_toml_config()).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(dir.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("a.json"))
        .stdout(predicate::str::contains("b.toml"))
        .stdout(predicate::str::contains("valid configuration"));
}

#[test]
fn validate_directory_with_one_invalid_file_fails() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("good.json"), valid_json_config()).unwrap();
    std::fs::write(dir.path().join("bad.json"), "{broken").unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(dir.path());
    cmd.assert()
        .failure()
        .code(2) // USAGE - any invalid file makes the whole run fail
        .stdout(predicate::str::contains("valid configuration"))
        .stdout(predicate::str::contains("invalid JSON"));
}

#[test]
fn validate_directory_ignores_non_config_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes.txt"), "not a config").unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(dir.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("No .json or .toml files found"));
}

#[test]
fn validate_directory_no_config_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(dir.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("No .json or .toml files found"));
}

#[test]
fn validate_valid_toml_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("valid.toml");
    std::fs::write(&path, valid_toml_config()).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid configuration"));
}

#[test]
fn validate_invalid_toml_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid.toml");
    std::fs::write(&path, "key = ").unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("invalid TOML"));
}

#[test]
fn validate_plain_flag_strips_emoji() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("valid.json");
    std::fs::write(&path, valid_json_config()).unwrap();
    let mut cmd = binary();
    cmd.arg("--plain").arg("validate").arg(&path);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("[OK]"))
        .stdout(predicate::str::contains("valid configuration"));
}
