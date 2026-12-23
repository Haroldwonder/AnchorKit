//! `anchorkit init` — print the steps to initialize the contract configuration.
//!
//! The admin is provided at deploy time through the constructor, so this step
//! only configures the remaining settings.

use crate::exit_code;
use crate::settings::resolve_network;
use crate::validation::is_valid_g_address;

pub fn run_init(admin: &str, network_flag: Option<&str>) {
    println!("🔧 Initializing contract configuration");

    // Resolve effective network: CLI flag → ANCHORKIT_NETWORK env → "testnet".
    // Issue #1397: the generated command must reflect the user's actual network,
    // not always "testnet".
    let network = resolve_network(network_flag);

    // The admin is still a positional input so we can show it as the invoke
    // source. Validate its format (prefix, length, base32 strkey charset).
    if !is_valid_g_address(admin) {
        eprintln!("❌ Invalid admin address format. Expected Stellar public key starting with 'G' followed by 55 base32 characters (A-Z2-7)");
        std::process::exit(exit_code::USAGE);
    }

    println!("📋 Initialization steps:");
    println!("  The admin was set by the deploy constructor. Configure the rest:");
    println!("  stellar contract invoke \\\\");
    println!("    --id <CONTRACT_ID> \\\\");
    println!("    --source {} \\\\", admin);
    println!("    --network {} \\\\", network);
    println!("    -- \\\\");
    println!("    initialize \\\\");
    println!("    --max_audit_log_size 1000");
    println!();
    println!("💡 Note: Replace <CONTRACT_ID> with your deployed contract address");
}
