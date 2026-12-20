//! End-to-end checks for secret-key sourcing in the CLI entry point (#1700).
//! No network access: every run fails before any RPC call is made.

use assert_cmd::Command;

const SECRET: &str = "SDUMMYSECRETKEYFORTESTSONLY0000000000000000000000000000";

fn cli() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn empty_secret_file_is_rejected() {
    let path = std::env::temp_dir().join(format!("anchorkit_empty_secret_{}", std::process::id()));
    std::fs::write(&path, "\n").unwrap();
    cli()
        .args(["--secret-file", path.to_str().unwrap(), "doctor"])
        .assert()
        .failure()
        .code(3);
}

#[test]
fn secret_never_appears_in_help_or_errors() {
    let help = cli().env("STELLAR_SECRET_KEY", SECRET).arg("--help").output().unwrap();
    let missing = cli()
        .env("STELLAR_SECRET_KEY", SECRET)
        .args(["--secret-file", "/nonexistent/secret", "doctor"])
        .output()
        .unwrap();
    for out in [help, missing] {
        let all = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!all.contains(SECRET));
    }
}
