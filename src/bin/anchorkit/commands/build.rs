//! `anchorkit build` — build the smart contract to WASM.

use std::process::Command;
use crate::exit_code;

/// Arguments passed to `cargo` for a contract build.
fn build_args(release: bool) -> Vec<&'static str> {
    let mut args = vec!["build", "--target", "wasm32-unknown-unknown"];
    if release {
        args.push("--release");
    }
    args
}

pub fn run_build(release: bool) {
    println!("🔨 Building AnchorKit smart contract...");

    let mut cmd = Command::new("cargo");
    cmd.args(build_args(release));

    if release {
        println!("  Mode: Release (optimized)");
    } else {
        println!("  Mode: Debug");
    }
    
    match cmd.output() {
        Ok(output) if output.status.success() => {
            println!("✅ Contract built successfully");
            if release {
                println!("  Output: target/wasm32-unknown-unknown/release/anchorkit.wasm");
            } else {
                println!("  Output: target/wasm32-unknown-unknown/debug/anchorkit.wasm");
            }
        }
        Ok(output) => {
            eprintln!("❌ Build failed:");
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            std::process::exit(exit_code::GENERIC);
        }
        Err(e) => {
            eprintln!("❌ Failed to run cargo build: {}", e);
            std::process::exit(exit_code::GENERIC);
        }
    }
}
