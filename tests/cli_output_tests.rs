//! End-to-end checks for CLI output formatting. No network access is needed:
//! only argument parsing and validation paths are exercised.

use assert_cmd::Command;

fn cli() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn help_documents_exit_codes() {
    let out = cli().arg("--help").assert().success();
    let text = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(text.contains("Exit codes:"));
}

#[test]
fn plain_help_has_no_ansi_or_emoji() {
    let out = cli().args(["--plain", "--help"]).assert().success();
    let text = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(!text.contains('\u{1b}'));
    assert!(text.chars().all(|c| !matches!(c as u32, 0x1F000..=0x1FAFF)));
}
