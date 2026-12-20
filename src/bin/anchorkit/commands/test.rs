//! `anchorkit test` — run the contract test suite.

use std::process::Command;
use crate::exit_code;

/// Arguments passed to `cargo` for a test run.
fn test_args(pattern: Option<&str>, verbose: bool) -> Vec<String> {
    let mut args = vec!["test".to_string()];
    if let Some(p) = pattern {
        args.push(p.to_string());
    }
    if verbose {
        args.push("--verbose".to_string());
    }
    args
}

pub fn run_test(pattern: Option<&str>, verbose: bool) {
    println!("🧪 Running contract tests...");

    let mut cmd = Command::new("cargo");
    cmd.args(test_args(pattern, verbose));

    if let Some(p) = pattern {
        println!("  Pattern: {}", p);
    }

    if verbose {
        println!("  Mode: Verbose");
    }
    
    match cmd.output() {
        Ok(output) if output.status.success() => {
            println!("✅ All tests passed");
            if verbose {
                println!("{}", String::from_utf8_lossy(&output.stdout));
            }
        }
        Ok(output) => {
            eprintln!("❌ Some tests failed:");
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            std::process::exit(exit_code::GENERIC);
        }
        Err(e) => {
            eprintln!("❌ Failed to run tests: {}", e);
            std::process::exit(exit_code::GENERIC);
        }
    }
}
