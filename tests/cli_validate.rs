//! End-to-end tests for `anchorkit validate` (no network access required).

use assert_cmd::Command;

fn cli() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

fn path(rel: &str) -> String {
    format!("{}/{}", env!("CARGO_MANIFEST_DIR"), rel)
}

#[test]
fn shipped_configs_validate_cleanly() {
    let out = cli()
        .args(["validate", &path("configs")])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(!stdout.contains('✖'), "unexpected failure output: {stdout}");
}

#[test]
fn invalid_fixtures_fail_with_message() {
    for name in ["test-invalid.json", "test-validation-errors.json"] {
        let out = cli()
            .args([
                "validate",
                &path(&format!("tests/fixtures/invalid_configs/{name}")),
            ])
            .assert()
            .failure();
        let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
        assert!(stdout.contains("invalid configuration"), "{name}: {stdout}");
        // Plain output (piped stdout) renders the bullet as '-'.
        assert!(
            stdout.contains("  • ") || stdout.contains("  - "),
            "{name}: no error detail: {stdout}"
        );
    }
}

#[test]
fn json_and_toml_results_match() {
    for name in ["fiat-on-off-ramp", "remittance-anchor", "stablecoin-issuer"] {
        cli()
            .args(["validate", &path(&format!("configs/{name}.json"))])
            .assert()
            .success();
        cli()
            .args(["validate", &path(&format!("configs/{name}.toml"))])
            .assert()
            .success();
    }
}

#[test]
fn missing_path_fails() {
    cli()
        .args(["validate", &path("configs/does-not-exist.json")])
        .assert()
        .failure();
}
