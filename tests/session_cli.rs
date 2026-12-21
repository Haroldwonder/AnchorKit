//! End-to-end tests for `anchorkit session`. No network: every case either
//! fails validation before any RPC call or points the RPC seam at a closed
//! local port.

use assert_cmd::Command;
use predicates::prelude::*;

fn anchorkit() -> Command {
    let mut cmd = Command::cargo_bin("anchorkit").unwrap();
    cmd.env("NO_COLOR", "1")
        .env("SOROBAN_RPC_URL", "http://127.0.0.1:1")
        .env_remove("ANCHORKIT_RPC_URL")
        .env_remove("ANCHORKIT_CONTRACT_ID")
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("STELLAR_SECRET_KEY")
        .env_remove("SOROBAN_SECRET_KEY")
        .env_remove("ANCHORKIT_SECRET_KEY");
    cmd
}

#[test]
fn list_with_zero_limit_reports_no_sessions() {
    anchorkit()
        .args(["session", "list", "--limit", "0"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No sessions found"));
}

#[test]
fn list_rejects_unsupported_format() {
    anchorkit()
        .args(["session", "list", "--format", "xml", "--limit", "0"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unsupported format 'xml'"));
}

#[test]
fn list_rejects_limit_above_maximum() {
    anchorkit()
        .args(["session", "list", "--limit", "1001"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("exceeds the maximum"));
}

#[test]
fn get_unknown_session_fails() {
    anchorkit()
        .args(["session", "get", "999999"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Failed to fetch session 999999"));
}

#[test]
fn create_without_configuration_fails() {
    anchorkit()
        .args(["session", "create"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Failed to create session"));
}

#[test]
fn plain_flag_strips_decorative_symbols() {
    let out = anchorkit()
        .args(["--plain", "session", "list", "--limit", "0"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("Fetching sessions"));
    assert!(!text.contains('◈') && !text.contains('✗'), "got: {text}");
}
