//! End-to-end tests for `anchorkit register`. The command only validates input
//! and prints registration steps; it makes no network calls.

use assert_cmd::Command;
use predicates::str::contains;

const VALID_ADDR: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";

fn anchorkit() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn registers_attestor_with_valid_key() {
    anchorkit()
        .args(["register", "--address", VALID_ADDR])
        .assert()
        .success()
        .stdout(contains(VALID_ADDR));
}

#[test]
fn rejects_invalid_strkey_with_usage_error() {
    anchorkit()
        .args(["register", "--address", "not-a-key"])
        .assert()
        .code(2)
        .stderr(contains("invalid attestor address"));
}

#[test]
fn rejects_unknown_service() {
    anchorkit()
        .args(["register", "--address", VALID_ADDR, "--services", "bogus"])
        .assert()
        .code(2)
        .stderr(contains("unknown service"));
}
