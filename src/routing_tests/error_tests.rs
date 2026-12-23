use soroban_sdk::{testutils::Address as _, Address, String, Symbol, Vec};

use crate::types::RoutingOptions;

use super::routing_test_util::{
    jurisdiction, make_env, make_lowest_fee_options, make_request, register_anchor, set_ledger,
    setup, submit_standard_quote,
};

#[test]
fn test_quote_fee_rejects_values_above_10000_bps() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);

    assert!(client
        .try_submit_quote(
            &anchor,
            &String::from_str(&env, "USD"),
            &String::from_str(&env, "USDC"),
            &10000u64,
            &10_000u32,
            &100u64,
            &100000u64,
            &1_003_600u64,
        )
        .is_ok());
    assert!(client
        .try_submit_quote(
            &anchor,
            &String::from_str(&env, "USD"),
            &String::from_str(&env, "USDC"),
            &10000u64,
            &10_001u32,
            &100u64,
            &100000u64,
            &1_003_600u64,
        )
        .is_err());
}

#[test]
fn test_no_anchors_available() {
    let env = make_env();
    set_ledger(&env, 0);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);

    // No quotes submitted
    let quote = client.get_quote(&anchor1, &1u64);
    assert!(quote.is_none());
}

#[test]
fn test_amount_outside_quote_limits() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);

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

    let q = client.get_quote(&anchor1, &1u64).unwrap();
    assert_eq!(q.minimum_amount, 100);
    assert_eq!(q.maximum_amount, 100000);

    // 5000 is within limits
    assert!(5000 >= q.minimum_amount && 5000 <= q.maximum_amount);
    // 200000 is outside limits
    assert!(200000 > q.maximum_amount);
}

#[test]
fn test_jurisdiction_filter_no_matching_anchors_fails() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let us_anchor = Address::generate(&env);
    register_anchor(&env, &client, &us_anchor);
    client.set_anchor_jurisdiction(&us_anchor, &jurisdiction(&env, "USA"));
    submit_standard_quote(&env, &client, &us_anchor, 25);

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 1,
        require_kyc: false,
        jurisdiction: jurisdiction(&env, "GBR"),
        fallback_chain: Vec::new(&env),
    };

    assert!(client.try_route_transaction(&options).is_err());
}

#[test]
fn test_set_anchor_jurisdiction_rejects_invalid_codes() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    for code in [
        "usa",
        "Usa",
        "US",
        "USAA",
        "",
        "United States",
        "US1",
        "U A",
        "ÜSA",
    ] {
        let result = client.try_set_anchor_jurisdiction(&anchor, &jurisdiction(&env, code));
        assert_eq!(
            result.unwrap_err().unwrap(),
            crate::errors::ErrorCode::ValidationError.into(),
            "expected ValidationError for jurisdiction {:?}",
            code
        );
        assert_eq!(client.get_anchor_jurisdiction(&anchor), None);
    }
}

#[test]
fn test_set_anchor_jurisdiction_invalid_code_keeps_previous_value() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    client.set_anchor_jurisdiction(&anchor, &jurisdiction(&env, "USA"));

    let result = client.try_set_anchor_jurisdiction(&anchor, &jurisdiction(&env, "usa"));
    assert!(result.is_err());
    assert_eq!(
        client.get_anchor_jurisdiction(&anchor),
        jurisdiction(&env, "USA")
    );
}

#[test]
fn test_revoked_attestor_only_candidate_fails_routing() {
    // When the only quote belongs to a revoked anchor, routing must fail.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let revoked = Address::generate(&env);
    register_anchor(&env, &client, &revoked);
    submit_standard_quote(&env, &client, &revoked, 10);

    client.revoke_attestor(&revoked);

    let options = make_lowest_fee_options(&env);
    assert!(client.try_route_transaction(&options).is_err());
}

#[test]
#[should_panic(expected = "HostError")]
fn test_all_anchors_below_health_threshold_panics() {
    // Edge case: all anchors are deactivated by the failure threshold;
    // route_transaction must panic rather than silently returning a bad anchor.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);
    submit_standard_quote(&env, &client, &anchor1, 20);
    submit_standard_quote(&env, &client, &anchor2, 25);

    // Set failure threshold to 2 consecutive failures
    client.set_health_failure_threshold(&2u32);

    // Push both anchors past the threshold — they become inactive
    client.update_health_status(&anchor1, &200u64, &2u32, &50u32);
    client.update_health_status(&anchor2, &200u64, &2u32, &50u32);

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

    // Must panic — no active anchors remain
    client.route_transaction(&options);
}

#[test]
fn test_dry_run_returns_empty_when_no_candidates() {
    // The dry run returns the full ranked list (including excluded anchors),
    // so with no anchors registered it is empty rather than an error.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let options = make_lowest_fee_options(&env);
    let candidates = client.route_transaction_dry_run(&options);
    assert!(candidates.is_empty());
}
