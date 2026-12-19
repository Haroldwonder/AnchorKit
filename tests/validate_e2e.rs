//! End-to-end tests for `anchorkit validate` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;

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
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(tmp, "{}", valid_json_config()).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(tmp.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid configuration"));
}

#[test]
fn validate_invalid_json_file() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(tmp, "{invalid json").unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(tmp.path());
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("invalid JSON"));
}

#[test]
fn validate_missing_required_fields() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(tmp, r#"{"attestors": {"registry": []}}"#).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(tmp.path());
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("invalid configuration"));
}

#[test]
fn validate_unsupported_extension() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(tmp, "key: value").unwrap();
    let path = tmp.path().with_extension("yml");
    std::fs::copy(tmp.path(), &path).unwrap();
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
    let mut file1 = std::fs::File::create(dir.path().join("a.json")).unwrap();
    writeln!(file1, "{}", valid_json_config()).unwrap();
    let mut file2 = std::fs::File::create(dir.path().join("b.toml")).unwrap();
    writeln!(file2, r#"contract = { name = "b", version = "2.0.0", network = "stellar-testnet" }"#).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(dir.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid configuration"));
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
    let mut file = std::fs::File::create(&path).unwrap();
    writeln!(file, r#"contract = { name = "b", version = "2.0.0", network = "stellar-testnet" }"#).unwrap();
    let mut cmd = binary();
    cmd.arg("validate").arg(&path);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid configuration"));
}
