//! End-to-end tests for `anchorkit query`. The Soroban RPC is stubbed with a
//! local HTTP server (via `SOROBAN_RPC_URL`), so no network access is needed.

use assert_cmd::Command;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

const CONTRACT_ID: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";

fn cmd() -> Command {
    let mut c = Command::cargo_bin("anchorkit").unwrap();
    c.env("ANCHORKIT_CONTRACT_ID", CONTRACT_ID)
        .env_remove("SOROBAN_CONTRACT_ID")
        .env_remove("ANCHORKIT_CONFIG")
        .env_remove("ANCHORKIT_NETWORK")
        .env_remove("SOROBAN_NETWORK");
    c
}

/// Serve JSON-RPC responses that report no ledger entries.
fn stub_rpc_no_entries() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);
            let body = r#"{"jsonrpc":"2.0","id":1,"result":{"entries":null,"latestLedger":1}}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    url
}

#[test]
fn non_numeric_id_is_a_usage_error() {
    cmd()
        .args(["query", "--transaction-id", "not-a-number"])
        .assert()
        .code(2);
}

#[test]
fn invalid_output_format_is_a_usage_error() {
    cmd()
        .args(["query", "--transaction-id", "1", "--output", "yaml"])
        .assert()
        .code(2);
}

#[test]
fn not_found_exits_with_contract_code_for_text_and_json() {
    let url = stub_rpc_no_entries();
    for output in ["text", "json"] {
        cmd()
            .env("SOROBAN_RPC_URL", &url)
            .args(["query", "--transaction-id", "42", "--output", output])
            .assert()
            .code(5);
    }
}
