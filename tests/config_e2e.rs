//! End-to-end tests for `anchorkit config` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn config_validate_valid_config() {
    // Create a valid config file
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("valid.json");
    let config = r#"{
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
    }"#;
    std::fs::write(&config_path, config).unwrap();

    let mut cmd = binary();
    cmd.arg("config").arg("validate").arg(&config_path);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid.json is valid"));
}

#[test]
fn config_validate_invalid_config() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("invalid.json");
    std::fs::write(&config_path, r#"{"attestors": {"registry": []}}"#).unwrap();

    let mut cmd = binary();
    cmd.arg("config").arg("validate").arg(&config_path);
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("Validation failed"));
}

#[test]
fn config_init_help() {
    let mut cmd = binary();
    cmd.arg("config").arg("init").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Interactively create a new validated AnchorKit config file"))
        .stdout(predicate::str::contains("Options:"));
}

#[test]
fn config_init_interactive() {
    // The config is written relative to the cwd (configs/<name>.json), so run
    // the command in a temp directory to keep the test hermetic.
    let dir = tempfile::tempdir().unwrap();

    // Answer every prompt on stdin in one shot: anchor name, network (1 =
    // testnet), a valid Stellar admin key (G + 55 base32 chars), default RPC
    // endpoint (blank), and blank contract ID to skip it.
    let mut cmd = binary();
    cmd.arg("config").arg("init").current_dir(dir.path());
    cmd.write_stdin(
        "my-anchor\n\
         1\n\
         GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n\
         \n\
         \n",
    );
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Config written to"))
        .stdout(predicate::str::contains("my-anchor.json"))
        .stdout(predicate::str::contains("Your config is ready"));

    // The generated config was written into the temp dir and validated by the
    // command itself; confirm its contents before the tempdir is dropped.
    let config_path = dir.path().join("configs").join("my-anchor.json");
    let config_content = std::fs::read_to_string(&config_path)
        .unwrap_or_else(|e| panic!("failed to read generated config at {:?}: {}", config_path, e));
    assert!(config_content.contains("my-anchor"), "config content: {}", config_content);
    assert!(config_content.contains("stellar-testnet"), "config content: {}", config_content);
    assert!(
        config_content.contains("GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        "config content: {}",
        config_content
    );
}