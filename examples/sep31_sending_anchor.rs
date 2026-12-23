//! SEP-31 Cross-Border Payments — sending-anchor walkthrough.
//!
//! Goes through a full receiving-anchor interaction without making any network
//! requests: fetch info, create a transaction, poll it, patch requested fields,
//! register a callback URL, and verify a signed status callback.
//!
//! AnchorKit only normalizes and validates data here. Callers do the HTTP
//! themselves (e.g. with `reqwest`) and feed the raw response bodies into the
//! `Raw*` structs shown below; SEP-10 auth is the caller's responsibility too.
//!
//! Run with: `cargo run --example sep31_sending_anchor`

use anchorkit::{
    get_sep31_info, get_sep31_transaction, handle_sep31_http_status, initiate_sep31_transaction,
    set_sep31_callback, update_sep31_transaction, verify_anchor_callback_at, AnchorKitError,
    RawSep31Asset, RawSep31CallbackRequest, RawSep31Field, RawSep31InfoResponse,
    RawSep31TransactionRequest, RawSep31TransactionResponse, RawSep31TransactionStatusResponse,
    RawSep31UpdateRequest, Sep31TransactionStatus,
};

const RECEIVER_STELLAR_ACCOUNT: &str = "GAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB7JZX";
const CALLBACK_URL: &str = "https://sending.example.com/sep31/callback";

fn sep() {
    println!("\n{}", "─".repeat(60));
}

// ── Step 1: GET /info ─────────────────────────────────────────────────────────

fn demo_get_info() {
    sep();
    println!(" Step 1 · GET /info");
    sep();

    let raw = RawSep31InfoResponse {
        assets: vec![RawSep31Asset {
            asset_code: "USDC".to_string(),
            sep12_sender_types: vec!["sep31-sender".to_string()],
            sep12_receiver_types: vec!["sep31-receiver".to_string()],
            min_amount: Some(1_000_000),
            max_amount: Some(100_000_000_000),
            fee_fixed: Some(500_000),
            fee_percent: Some(30),
            fields: vec![RawSep31Field {
                name: "bank_account_number".to_string(),
                description: "Receiver's bank account number".to_string(),
                optional: false,
                choices: vec![],
            }],
        }],
    };

    match get_sep31_info(raw) {
        Ok(info) => {
            println!("Receiver anchor supports {} asset(s):", info.assets.len());
            for asset in &info.assets {
                println!(
                    "  {} — min: {:?}, max: {:?}, fee_percent: {:?} bps",
                    asset.asset_code, asset.min_amount, asset.max_amount, asset.fee_percent
                );
                for f in &asset.fields {
                    let req = if f.optional { "optional" } else { "required" };
                    println!("    field `{}` ({req}): {}", f.name, f.description);
                }
            }
        }
        Err(e) => println!("  ✗ GET /info failed: {e}"),
    }
}

// ── Step 2: POST /transactions ────────────────────────────────────────────────

fn demo_initiate() {
    sep();
    println!(" Step 2 · POST /transactions");
    sep();

    let req = RawSep31TransactionRequest {
        amount: 10_000_000,
        asset_code: "USDC".to_string(),
        asset_issuer: Some(RECEIVER_STELLAR_ACCOUNT.to_string()),
        destination_asset: None,
        quote_id: None,
        // SEP-12 KYC identifiers returned by the customer endpoints.
        sender_id: "d9f4e2a1-78bc-4c3e-a3b1-9f2201d81432".to_string(),
        receiver_id: "b7c3f1d0-e5a9-4d8b-bb0c-123456789abc".to_string(),
        fields: Some(vec![(
            "bank_account_number".to_string(),
            "00123456789".to_string(),
        )]),
    };

    let raw_resp = RawSep31TransactionResponse {
        id: "TX-SEP31-20241121-0001".to_string(),
        stellar_account_id: RECEIVER_STELLAR_ACCOUNT.to_string(),
        stellar_memo: Some("4209871234".to_string()),
        stellar_memo_type: Some("id".to_string()),
    };

    match initiate_sep31_transaction(req, raw_resp) {
        Ok(tx) => {
            println!("  ✓ Transaction initiated");
            println!("    id:                 {}", tx.id);
            println!("    stellar_account_id: {}", tx.stellar_account_id);
            println!("    stellar_memo:       {:?}", tx.stellar_memo);
            println!(
                "  → Send Stellar payment to {} with memo {} (type: id)",
                tx.stellar_account_id,
                tx.stellar_memo.as_deref().unwrap_or("(none)")
            );
        }
        Err(e) => println!("  ✗ POST /transactions failed: {e}"),
    }
}

// ── Step 3: GET /transactions/:id ─────────────────────────────────────────────

fn demo_get_transaction() {
    sep();
    println!(" Step 3 · GET /transactions/:id  (polling)");
    sep();

    let pending = RawSep31TransactionStatusResponse {
        id: "TX-SEP31-20241121-0001".to_string(),
        status: "pending_stellar".to_string(),
        message: Some("Waiting for Stellar payment.".to_string()),
        amount_in: Some(10_000_000),
        amount_out: Some(9_650_000),
        amount_fee: Some(350_000),
        stellar_account_id: RECEIVER_STELLAR_ACCOUNT.to_string(),
        stellar_memo: Some("4209871234".to_string()),
        stellar_memo_type: Some("id".to_string()),
        started_at: Some(1_732_185_600),
        completed_at: None,
        external_transaction_id: None,
    };

    println!("  Poll #1 (HTTP 200):");
    match get_sep31_transaction(200, pending) {
        Ok(tx) => println!(
            "    status={} terminal={} needs_action={}",
            tx.status.as_str(),
            tx.status.is_terminal(),
            tx.status.requires_action()
        ),
        Err(e) => println!("    ✗ {e}"),
    }

    let completed = RawSep31TransactionStatusResponse {
        id: "TX-SEP31-20241121-0001".to_string(),
        status: "completed".to_string(),
        message: Some("Payment delivered.".to_string()),
        amount_in: Some(10_000_000),
        amount_out: Some(9_650_000),
        amount_fee: Some(350_000),
        stellar_account_id: RECEIVER_STELLAR_ACCOUNT.to_string(),
        stellar_memo: Some("4209871234".to_string()),
        stellar_memo_type: Some("id".to_string()),
        started_at: Some(1_732_185_600),
        completed_at: Some(1_732_186_200),
        external_transaction_id: Some("WIRE-20241121-98765".to_string()),
    };

    println!("  Poll #2 (HTTP 200):");
    match get_sep31_transaction(200, completed) {
        Ok(tx) => println!(
            "    status={} terminal={} external_id={:?}",
            tx.status.as_str(),
            tx.status.is_terminal(),
            tx.external_transaction_id
        ),
        Err(e) => println!("    ✗ {e}"),
    }

    // A 404 is surfaced as a typed error even with a dummy body.
    let dummy = RawSep31TransactionStatusResponse {
        id: "MISSING".to_string(),
        status: String::new(),
        message: None,
        amount_in: None,
        amount_out: None,
        amount_fee: None,
        stellar_account_id: RECEIVER_STELLAR_ACCOUNT.to_string(),
        stellar_memo: None,
        stellar_memo_type: None,
        started_at: None,
        completed_at: None,
        external_transaction_id: None,
    };
    println!("  Simulated HTTP 404:");
    match get_sep31_transaction(404, dummy) {
        Ok(_) => println!("    Should not succeed"),
        Err(e) => println!("    ✓ Expected error: {e}"),
    }
}

// ── Step 4: PUT /transactions/:id ─────────────────────────────────────────────

fn demo_update() {
    sep();
    println!(" Step 4 · PUT /transactions/:id  (fix wrong routing number)");
    sep();

    let req = RawSep31UpdateRequest {
        transaction_id: "TX-SEP31-20241121-0001".to_string(),
        fields: vec![("bank_routing_number".to_string(), "021000089".to_string())],
    };
    match update_sep31_transaction(req) {
        Ok(r) => println!("  ✓ {} field(s) validated: {:?}", r.fields.len(), r.fields),
        Err(e) => println!("  ✗ {e}"),
    }
}

// ── Step 5: PUT /transactions/:id/callback ────────────────────────────────────

fn demo_callback() {
    sep();
    println!(" Step 5 · PUT /transactions/:id/callback");
    sep();

    let valid = RawSep31CallbackRequest {
        transaction_id: "TX-SEP31-20241121-0001".to_string(),
        callback_url: CALLBACK_URL.to_string(),
    };
    match set_sep31_callback(valid) {
        Ok(r) => println!("  ✓ Callback registered: {}", r.callback_url),
        Err(e) => println!("  ✗ {e}"),
    }

    // Plain HTTP is rejected so status updates can't be tampered with in transit.
    let insecure = RawSep31CallbackRequest {
        transaction_id: "TX-SEP31-20241121-0001".to_string(),
        callback_url: "http://insecure.example.com/cb".to_string(),
    };
    match set_sep31_callback(insecure) {
        Ok(_) => println!("  ✗ Should have been rejected"),
        Err(e) => println!("  ✓ HTTP callback correctly rejected: {e}"),
    }
}

// ── Step 6: verify the callback the receiver anchor POSTs back ────────────────

fn demo_verify_callback() {
    sep();
    println!(" Step 6 · verify a signed status callback");
    sep();

    // These values match tests/fixtures/anchor_callback.json: the anchor signs
    // `<Timestamp><body>` with its stellar.toml SIGNING_KEY.
    const SIGNING_KEY: &str = "GCARGMU3VAUYHDCZEJSRPZPGRZFX764FYRWZSPWQCJ6TBQXZQCWXP44R";
    const TIMESTAMP: &str = "1700000000";
    const BODY: &str = r#"{"id":"tx-123","status":"completed"}"#;
    const SIGNATURE: &str =
        "CNEhAiku0wQVhAYd2hw87XpWLm27IYE2UTQ861fx4FTN9oAwdUH9cePYvO1AzvXSV06+c+dWmX40DPDXUhXDBw==";

    let headers = [("Signature", SIGNATURE), ("Timestamp", TIMESTAMP)];

    // Fresh callback (now = timestamp + 60s, max age 300s) verifies.
    match verify_anchor_callback_at(&headers, BODY.as_bytes(), SIGNING_KEY, 300, 1_700_000_060) {
        Ok(()) => println!("  ✓ Callback signature verified"),
        Err(e) => println!("  ✗ {e}"),
    }

    // Too old: max age 60s but the callback is 100s old.
    match verify_anchor_callback_at(&headers, BODY.as_bytes(), SIGNING_KEY, 60, 1_700_000_100) {
        Ok(()) => println!("  ✗ Stale callback should have been rejected"),
        Err(e) => println!("  ✓ Stale callback rejected: {e}"),
    }

    // Tampered body no longer matches the signature.
    match verify_anchor_callback_at(&headers, b"tampered", SIGNING_KEY, 300, 1_700_000_060) {
        Ok(()) => println!("  ✗ Tampered callback should have been rejected"),
        Err(e) => println!("  ✓ Tampered callback rejected: {e}"),
    }
}

// ── HTTP status helper demo ───────────────────────────────────────────────────

fn demo_http_dispatcher() {
    sep();
    println!(" handle_sep31_http_status — all code paths");
    sep();
    for &code in &[200u32, 403, 404, 408, 429, 500, 503, 302] {
        let res = handle_sep31_http_status(code, || Ok::<_, AnchorKitError>("ok"));
        match res {
            Ok(v) => println!("  HTTP {code} → Ok({v})"),
            Err(e) => println!("  HTTP {code} → Err({e})"),
        }
    }
}

// ── Status enum reference ─────────────────────────────────────────────────────

fn demo_status_table() {
    sep();
    println!(" Sep31TransactionStatus reference");
    sep();
    let statuses = [
        "pending_sender",
        "pending_stellar",
        "pending_customer_info_update",
        "pending_transaction_info_update",
        "pending_receiver",
        "pending_external",
        "completed",
        "refunded",
        "expired",
        "error",
        "future_unknown",
    ];
    println!(
        "  {:<40} {:>8}  {:>12}",
        "status", "terminal", "needs_action"
    );
    println!("  {}", "─".repeat(64));
    for s in statuses {
        let st = Sep31TransactionStatus::from_str(s);
        println!(
            "  {:<40} {:>8}  {:>12}",
            st.as_str(),
            st.is_terminal(),
            st.requires_action()
        );
    }
}

fn main() {
    println!("╔══════════════════════════════════════════════════════════╗");
    println!("║   AnchorKit · SEP-31 Sending Anchor Example             ║");
    println!("╚══════════════════════════════════════════════════════════╝");

    demo_get_info();
    demo_initiate();
    demo_get_transaction();
    demo_update();
    demo_callback();
    demo_verify_callback();
    demo_http_dispatcher();
    demo_status_table();

    println!("\n=== Example Complete ===");
}
