//! `anchorkit attestors` — inspect the attestors registered on the contract.

use crate::exit_code;
use crate::output::{print_ascii_table, validate_output_format};
use crate::soroban_rpc::list_attestors_rpc;

pub fn run_attestors_list(offset: u64, limit: u32, output: &str) {
    validate_output_format(output);

    let attestors = match list_attestors_rpc(offset, limit) {
        Ok(attestors) => attestors,
        Err(e) => {
            eprintln!("❌ Failed to list attestors: {}", e);
            std::process::exit(exit_code::exit_code_for_rpc_error(&e));
        }
    };

    match output {
        "json" => println!("{}", serde_json::to_string_pretty(&attestors).unwrap()),
        "table" => {
            let rows: Vec<Vec<String>> = attestors.into_iter().map(|a| vec![a]).collect();
            print_ascii_table(&["Attestor"], &rows);
        }
        _ if attestors.is_empty() => println!("No attestors found"),
        _ => {
            for attestor in &attestors {
                println!("{}", attestor);
            }
        }
    }
}
