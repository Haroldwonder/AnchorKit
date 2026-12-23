//! `anchorkit deploy` — print the steps to deploy the contract.

use super::build::run_build;

pub fn run_deploy(network: &str) {
    println!("🚀 Deploying to {} network...", network);

    // Check if contract is built
    let wasm_path = "target/wasm32-unknown-unknown/release/anchorkit.wasm";
    if !std::path::Path::new(wasm_path).exists() {
        println!("⚠️  Contract not found. Building first...");
        run_build(true);
    }

    println!("📋 Deployment steps:");
    println!("  1. Use stellar CLI to deploy (the admin is a constructor arg):");
    println!("     stellar contract deploy \\\\");
    println!("       --wasm {} \\\\", wasm_path);
    println!("       --source <YOUR_ACCOUNT> \\\\");
    println!("       --network {} \\\\", network);
    println!("       -- \\\\");
    println!("       --admin <ADMIN_ADDRESS>");
    println!();
    println!("  2. Initialize the contract configuration:");
    println!("     anchorkit init --admin <ADMIN_ADDRESS>");
    println!();
    println!("💡 Note: Actual deployment requires stellar CLI and configured account");
}
