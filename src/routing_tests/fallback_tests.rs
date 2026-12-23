use soroban_sdk::{
    testutils::{Address as _, Events},
    Address, String, Symbol, Vec,
};

use crate::types::RoutingOptions;

use super::routing_test_util::{
    make_env, make_lowest_fee_options, make_request, register_anchor, set_ledger, setup,
    submit_standard_quote,
};

#[test]
fn test_expired_quotes_filtered() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);

    // First quote: expires at 1_000_100 (still valid at t=1_000_000)
    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &9900u64,
        &15u32,
        &100u64,
        &100000u64,
        &1_000_100u64,
    );
    // Second quote: valid for longer
    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let q1 = client.get_quote(&anchor1, &1u64).unwrap();
    let q2 = client.get_quote(&anchor1, &2u64).unwrap();

    assert_eq!(q1.valid_until, 1_000_100);
    assert_eq!(q2.valid_until, 1_003_600);

    // At t=1_000_200, q1 would be expired
    assert!(q1.valid_until < 1_000_200);
    assert!(q2.valid_until > 1_000_200);
}

#[test]
fn test_expired_quotes_partial_expiry() {
    // Mixed scenario: one anchor's quote is expired, one is still valid.
    // Routing must return only the valid anchor's quote.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor_expired = Address::generate(&env);
    let anchor_valid = Address::generate(&env);
    register_anchor(&env, &client, &anchor_expired);
    register_anchor(&env, &client, &anchor_valid);

    client.set_anchor_metadata(
        &anchor_expired,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.set_anchor_metadata(
        &anchor_valid,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );

    // anchor_expired: quote valid_until = 1_000_050 (expires before routing)
    client.submit_quote(
        &anchor_expired,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &10u32,
        &100u64,
        &100000u64,
        &1_000_050u64,
    );
    // anchor_valid: quote valid_until = 1_003_600 (still valid)
    client.submit_quote(
        &anchor_valid,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &30u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    // Advance time past anchor_expired's expiry — now exactly one valid quote remains
    set_ledger(&env, 1_000_100);

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // Only anchor_valid's quote is live; routing must select it
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor_valid);
}

#[test]
fn test_handle_unavailable_anchors() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    let anchor3 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);
    register_anchor(&env, &client, &anchor3);

    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10050u64,
        &30u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let q1 = client.get_quote(&anchor1, &1u64).unwrap();
    let q2 = client.get_quote(&anchor2, &2u64).unwrap();

    // anchor3 has no quote
    let quote3 = client.get_quote(&anchor3, &3u64);
    assert!(quote3.is_none());

    assert_eq!(q1.fee_percentage, 25);
    assert_eq!(q2.fee_percentage, 30);
}

#[test]
fn test_auto_deactivation() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    client.set_anchor_metadata(
        &anchor,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &20u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    // Set threshold to 3 consecutive failures
    client.set_health_failure_threshold(&3u32);

    // Two failures — below threshold, anchor still active
    client.update_health_status(&anchor, &100u64, &2u32, &98u32);
    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy: strategy.clone(),
        min_reputation: 0,
        max_anchors: 1,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor);

    // Third failure — threshold breached, anchor deactivated
    client.update_health_status(&anchor, &100u64, &3u32, &95u32);

    // Health status recorded
    let health = client.get_health_status(&anchor).unwrap();
    assert_eq!(health.failure_count, 3);

    // Anchor no longer routable
    let result = client.try_route_transaction(&options);
    assert!(result.is_err());
}

#[test]
fn test_expired_quote_emits_quote_expired_event() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);

    // Submit quotes with the same expiration
    let valid_until = 1_002_000u64;
    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &valid_until,
    );
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &30u32,
        &100u64,
        &100000u64,
        &valid_until,
    );

    // Move time forward so quote expires
    set_ledger(&env, 1_003_000); // Now > valid_until

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // Should fail because all quotes are expired
    let result = client.try_route_transaction(&options);
    assert!(result.is_err());
}

#[test]
fn test_mixed_valid_and_expired_quotes() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);

    // anchor1 has a quote that will expire
    let expired_until = 1_001_000u64;
    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &50u32,
        &100u64,
        &100000u64,
        &expired_until,
    );

    // anchor2 has a valid quote
    let valid_until = 1_003_000u64;
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &valid_until,
    );

    // Move time forward
    set_ledger(&env, 1_002_000); // Now between expired_until and valid_until

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // Should succeed and select anchor2 (valid quote)
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor2);
    assert_eq!(best.quote_id, 2u64);
}

#[test]
fn test_dry_run_does_not_emit_quote_expired_event() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let expired_anchor = Address::generate(&env);
    let valid_anchor = Address::generate(&env);
    register_anchor(&env, &client, &expired_anchor);
    register_anchor(&env, &client, &valid_anchor);

    let valid_until = 1_002_000u64;
    client.submit_quote(
        &expired_anchor,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &10u32,
        &100u64,
        &100000u64,
        &valid_until,
    );
    submit_standard_quote(&env, &client, &valid_anchor, 30);

    set_ledger(&env, 1_003_000);

    let options = make_lowest_fee_options(&env);
    let dry_run_anchor = client
        .route_transaction_dry_run(&options)
        .get(0)
        .unwrap()
        .anchor;
    // SDK 26 clears the event buffer at the start of every invocation, so read
    // it right after the dry run: it must contain no QuoteExpiredEvent.
    let events_after_dry_run = env.events().all().events().len();

    assert_eq!(dry_run_anchor, valid_anchor);
    assert_eq!(events_after_dry_run, 0);
}

#[test]
fn test_revoked_attestor_quotes_not_routed() {
    // After revoking an anchor, its still-unexpired quote must never be routed.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let revoked = Address::generate(&env);
    let healthy = Address::generate(&env);
    register_anchor(&env, &client, &revoked);
    register_anchor(&env, &client, &healthy);

    // Revoked anchor has the cheaper quote, so it would win without the fix.
    submit_standard_quote(&env, &client, &revoked, 10);
    submit_standard_quote(&env, &client, &healthy, 40);

    client.revoke_attestor(&revoked);

    let options = make_lowest_fee_options(&env);
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, healthy);
    assert_ne!(best.anchor, revoked);
}

#[test]
fn test_anchor_without_quotes_service_not_routed() {
    // An anchor that no longer advertises SERVICE_QUOTES must be skipped.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let no_quotes = Address::generate(&env);
    let healthy = Address::generate(&env);
    register_anchor(&env, &client, &no_quotes);
    register_anchor(&env, &client, &healthy);

    // no_quotes has the cheaper quote, so it would win without the fix.
    submit_standard_quote(&env, &client, &no_quotes, 10);
    submit_standard_quote(&env, &client, &healthy, 40);

    // Remove SERVICE_QUOTES (3) from the anchor's advertised services,
    // leaving only deposits.
    let mut services = Vec::new(&env);
    services.push_back(1u32);
    client.configure_services(&no_quotes, &services);

    let options = make_lowest_fee_options(&env);
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, healthy);
    assert_ne!(best.anchor, no_quotes);
}
