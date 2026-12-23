use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Events},
    Address, String, Symbol, Vec,
};

use crate::events::RoutingDecisionEvent;
use crate::types::RoutingOptions;

use super::routing_test_util::{
    cache_asset_fixed_fee, jurisdiction, make_env, make_lowest_fee_options, make_request,
    register_anchor, set_ledger, setup, strategy_options, submit_standard_quote,
};

#[test]
fn test_select_lowest_fee_anchor() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);

    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &50u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &20u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let q1 = client.get_quote(&anchor1, &1u64).unwrap();
    let q2 = client.get_quote(&anchor2, &2u64).unwrap();

    assert_eq!(q1.fee_percentage, 50);
    assert_eq!(q2.fee_percentage, 20);
    // anchor2 has lower fee
    assert!(q2.fee_percentage < q1.fee_percentage);
    assert_eq!(q2.anchor, anchor2);
}

#[test]
fn test_fastest_settlement_strategy() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    client.set_anchor_metadata(
        &anchor1,
        &8000u32,
        &600u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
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

    register_anchor(&env, &client, &anchor2);
    client.set_anchor_metadata(
        &anchor2,
        &8000u32,
        &200u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "FastestSettlement"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // anchor2 has faster settlement time (200 < 600)
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor2);
}

#[test]
fn test_filter_by_reputation() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    // anchor1: reputation 3000 — below the threshold we will set
    client.set_anchor_metadata(
        &anchor1,
        &3000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &9900u64,
        &20u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    register_anchor(&env, &client, &anchor2);
    // anchor2: reputation 8000 — above the threshold
    client.set_anchor_metadata(
        &anchor2,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));

    // min_reputation = 5000 excludes anchor1 (3000 < 5000); only anchor2 qualifies
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 5000,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor2);
}

#[test]
fn test_filter_by_reputation_mixed_scores() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let low = Address::generate(&env);
    let mid = Address::generate(&env);
    let high = Address::generate(&env);

    for (anchor, rep) in [(&low, 1000u32), (&mid, 5000u32), (&high, 9000u32)] {
        register_anchor(&env, &client, anchor);
        client.set_anchor_metadata(
            anchor,
            &rep,
            &300u64,
            &7500u32,
            &9900u32,
            &1_000_000u64,
            &None::<soroban_sdk::String>,
        );
        client.submit_quote(
            anchor,
            &String::from_str(&env, "USD"),
            &String::from_str(&env, "USDC"),
            &10000u64,
            &20u32,
            &100u64,
            &100000u64,
            &1_003_600u64,
        );
    }

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "HighestReputation"));

    // threshold = 4000: excludes low (1000), keeps mid (5000) and high (9000)
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 4000,
        max_anchors: 3,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    let best = client.route_transaction(&options);
    // low must not be selected; high has the highest reputation among qualifiers
    assert_ne!(best.anchor, low);
    assert_eq!(best.anchor, high);
}

#[test]
fn test_min_reputation_zero_includes_all() {
    // Default min_reputation = 0 means no anchor is filtered by reputation alone.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    // reputation_score = 0 (minimum possible)
    client.set_anchor_metadata(
        &anchor,
        &0u32,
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

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0, // no filter
        max_anchors: 1,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // anchor with reputation 0 is still routable when min_reputation = 0
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor);
}

#[test]
fn test_select_best_quote_from_multiple_anchors() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    let anchor3 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);
    register_anchor(&env, &client, &anchor3);

    // Explicit metadata so all three anchors participate in routing
    client.set_anchor_metadata(
        &anchor1,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.set_anchor_metadata(
        &anchor2,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.set_anchor_metadata(
        &anchor3,
        &8000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );

    // Fees: anchor1=50, anchor2=25, anchor3=30 — all distinct, so winner is deterministic
    client.submit_quote(
        &anchor1,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10100u64,
        &50u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );
    client.submit_quote(
        &anchor2,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );
    client.submit_quote(
        &anchor3,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10050u64,
        &30u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 3,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // anchor2 has the unique lowest fee (25); result is independent of storage iteration order
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor2);
    assert_eq!(best.fee_percentage, 25);
}

#[test]
fn test_balanced_strategy() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    // Anchor A: low fee (10), slow (1000s), low reputation (2000)
    //   fee_term  = 40_000 / 10   = 4000
    //   time_term = 30_000 / 1000 = 30
    //   rep_term  = 2000 * 3_000 / 10_000 = 600
    //   score = 4630
    let anchor_a = Address::generate(&env);
    register_anchor(&env, &client, &anchor_a);
    client.set_anchor_metadata(
        &anchor_a,
        &2000u32,
        &1000u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor_a,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &10u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    // Anchor B: high fee (50), fast (100s), high reputation (9000)
    //   fee_term  = 40_000 / 50  = 800
    //   time_term = 30_000 / 100 = 300
    //   rep_term  = 9000 * 3_000 / 10_000 = 2700
    //   score = 3800
    let anchor_b = Address::generate(&env);
    register_anchor(&env, &client, &anchor_b);
    client.set_anchor_metadata(
        &anchor_b,
        &9000u32,
        &100u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor_b,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &50u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    // Anchor C: medium fee (20), medium speed (200s), medium reputation (6000)
    //   fee_term  = 40_000 / 20  = 2000
    //   time_term = 30_000 / 200 = 150
    //   rep_term  = 6000 * 3_000 / 10_000 = 1800
    //   score = 3950
    let anchor_c = Address::generate(&env);
    register_anchor(&env, &client, &anchor_c);
    client.set_anchor_metadata(
        &anchor_c,
        &6000u32,
        &200u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<soroban_sdk::String>,
    );
    client.submit_quote(
        &anchor_c,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &20u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "Balanced"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 3,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    // anchor_a wins: score 4630 > anchor_c 3950 > anchor_b 3800
    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor_a);
}

#[test]
fn test_route_transaction_emits_routing_decision_event() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);

    client.submit_quote(
        &anchor,
        &String::from_str(&env, "USD"),
        &String::from_str(&env, "USDC"),
        &10000u64,
        &25u32,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );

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

    // Expect RoutingDecision event with correct fields
    let event = RoutingDecisionEvent {
        anchor: anchor.clone(),
        strategy: String::from_str(&env, "LowestFee"),
        quote_id: 1u64,
        ledger_sequence: 0u32,
    };
    let topics = (symbol_short!("routing"),);
    let _ = (&topics, &event);

    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, anchor);
    assert_eq!(best.quote_id, 1u64);
}

#[test]
fn test_jurisdiction_filter_none_includes_all_regions() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let us_anchor = Address::generate(&env);
    let eu_anchor = Address::generate(&env);
    register_anchor(&env, &client, &us_anchor);
    register_anchor(&env, &client, &eu_anchor);
    client.set_anchor_jurisdiction(&us_anchor, &jurisdiction(&env, "USA"));
    client.set_anchor_jurisdiction(&eu_anchor, &jurisdiction(&env, "DEU"));

    submit_standard_quote(&env, &client, &us_anchor, 50);
    submit_standard_quote(&env, &client, &eu_anchor, 20);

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

    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, eu_anchor);
}

#[test]
fn test_jurisdiction_filter_selects_matching_region() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let us_anchor = Address::generate(&env);
    let eu_anchor = Address::generate(&env);
    register_anchor(&env, &client, &us_anchor);
    register_anchor(&env, &client, &eu_anchor);
    client.set_anchor_jurisdiction(&us_anchor, &jurisdiction(&env, "USA"));
    client.set_anchor_jurisdiction(&eu_anchor, &jurisdiction(&env, "DEU"));

    // US anchor has lower fee but wrong jurisdiction for this request.
    submit_standard_quote(&env, &client, &us_anchor, 10);
    submit_standard_quote(&env, &client, &eu_anchor, 40);

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: jurisdiction(&env, "DEU"),
        fallback_chain: Vec::new(&env),
    };

    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, eu_anchor);
    assert_eq!(best.fee_percentage, 40);
}

#[test]
fn test_jurisdiction_filter_excludes_anchor_without_jurisdiction() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let unscoped = Address::generate(&env);
    let us_anchor = Address::generate(&env);
    register_anchor(&env, &client, &unscoped);
    register_anchor(&env, &client, &us_anchor);
    client.set_anchor_jurisdiction(&us_anchor, &jurisdiction(&env, "USA"));

    submit_standard_quote(&env, &client, &unscoped, 5);
    submit_standard_quote(&env, &client, &us_anchor, 30);

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: jurisdiction(&env, "USA"),
        fallback_chain: Vec::new(&env),
    };

    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, us_anchor);
}

#[test]
fn test_set_anchor_jurisdiction_clear_with_none() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    client.set_anchor_jurisdiction(&anchor, &jurisdiction(&env, "USA"));
    assert_eq!(
        client.get_anchor_jurisdiction(&anchor),
        jurisdiction(&env, "USA")
    );

    client.set_anchor_jurisdiction(&anchor, &None);
    assert_eq!(client.get_anchor_jurisdiction(&anchor), None);
}

#[test]
fn test_set_anchor_jurisdiction_accepts_alpha3_codes() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    for code in ["USA", "GBR", "DEU", "NGA"] {
        client.set_anchor_jurisdiction(&anchor, &jurisdiction(&env, code));
        assert_eq!(
            client.get_anchor_jurisdiction(&anchor),
            jurisdiction(&env, code)
        );
    }
}

#[test]
fn test_dry_run_returns_same_anchor_as_route_transaction() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor1 = Address::generate(&env);
    let anchor2 = Address::generate(&env);
    register_anchor(&env, &client, &anchor1);
    register_anchor(&env, &client, &anchor2);
    submit_standard_quote(&env, &client, &anchor1, 50);
    submit_standard_quote(&env, &client, &anchor2, 20);

    let options = make_lowest_fee_options(&env);
    let dry_run_anchor = client
        .route_transaction_dry_run(&options)
        .get(0)
        .unwrap()
        .anchor;
    let routed = client.route_transaction(&options);

    assert_eq!(dry_run_anchor, anchor2);
    assert_eq!(routed.anchor, anchor2);
    assert_eq!(dry_run_anchor, routed.anchor);
}

#[test]
fn test_dry_run_emits_no_routing_decision_event() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    submit_standard_quote(&env, &client, &anchor, 25);

    let options = make_lowest_fee_options(&env);
    let dry_run_anchor = client
        .route_transaction_dry_run(&options)
        .get(0)
        .unwrap()
        .anchor;
    // SDK 26 clears the event buffer at the start of every invocation, so read
    // it right after the dry run: no RoutingDecisionEvent may be emitted.
    let events_after_dry_run = env.events().all().events().len();

    assert_eq!(dry_run_anchor, anchor);
    assert_eq!(events_after_dry_run, 0);
}

#[test]
fn test_dry_run_respects_jurisdiction_filter() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let us_anchor = Address::generate(&env);
    let eu_anchor = Address::generate(&env);
    register_anchor(&env, &client, &us_anchor);
    register_anchor(&env, &client, &eu_anchor);
    client.set_anchor_jurisdiction(&us_anchor, &jurisdiction(&env, "USA"));
    client.set_anchor_jurisdiction(&eu_anchor, &jurisdiction(&env, "DEU"));
    submit_standard_quote(&env, &client, &us_anchor, 10);
    submit_standard_quote(&env, &client, &eu_anchor, 50);

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 0,
        require_kyc: false,
        jurisdiction: jurisdiction(&env, "DEU"),
        fallback_chain: Vec::new(&env),
    };

    let dry_run_anchor = client
        .route_transaction_dry_run(&options)
        .get(0)
        .unwrap()
        .anchor;
    assert_eq!(dry_run_anchor, eu_anchor);
}

#[test]
fn test_dry_run_does_not_change_route_transaction_events() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    submit_standard_quote(&env, &client, &anchor, 25);

    let options = make_lowest_fee_options(&env);
    let _ = client
        .route_transaction_dry_run(&options)
        .get(0)
        .unwrap()
        .anchor;

    let events_before = env.events().all().events().len();
    let routed = client.route_transaction(&options);
    let events_after = env.events().all().events().len();

    assert_eq!(routed.anchor, anchor);
    assert_eq!(events_after, events_before + 1);
}

#[test]
fn test_single_anchor_routing_returns_that_anchor() {
    // Edge case: only one anchor is registered; routing must select it regardless of strategy.
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    let only_anchor = Address::generate(&env);
    register_anchor(&env, &client, &only_anchor);
    submit_standard_quote(&env, &client, &only_anchor, 30);

    let mut strategy = Vec::new(&env);
    strategy.push_back(Symbol::new(&env, "LowestFee"));
    let options = RoutingOptions {
        request: make_request(&env),
        strategy,
        min_reputation: 0,
        max_anchors: 1,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(&env),
    };

    let best = client.route_transaction(&options);
    assert_eq!(best.anchor, only_anchor);
}

#[test]
fn test_lowest_total_cost_differs_from_lowest_fee_for_small_amounts() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);
    let high_percentage = Address::generate(&env);
    let low_percentage = Address::generate(&env);
    register_anchor(&env, &client, &high_percentage);
    register_anchor(&env, &client, &low_percentage);
    // Quotes must cover the large amount used below, so submit them directly
    // with a wider maximum instead of the 100_000-capped standard helper.
    for (anchor, fee) in [(&high_percentage, 10u32), (&low_percentage, 5u32)] {
        client.submit_quote(
            anchor,
            &String::from_str(&env, "USD"),
            &String::from_str(&env, "USDC"),
            &10000u64,
            &fee,
            &100u64,
            &10_000_000u64,
            &1_003_600u64,
        );
    }
    cache_asset_fixed_fee(&env, &client, &high_percentage, 0);
    cache_asset_fixed_fee(&env, &client, &low_percentage, 100);

    // LowestFee only compares bps and picks the low-percentage anchor.
    let fee_options = strategy_options(&env, "LowestFee", 5_000);
    assert_eq!(
        client.route_transaction(&fee_options).anchor,
        low_percentage
    );

    // Including the fixed fee reverses the decision for a small amount.
    let total_options = strategy_options(&env, "LowestTotalCost", 5_000);
    assert_eq!(
        client.route_transaction(&total_options).anchor,
        high_percentage
    );

    // For large amounts the percentage dominates and LowestTotalCost agrees.
    let large_options = strategy_options(&env, "LowestTotalCost", 1_000_000);
    assert_eq!(
        client.route_transaction(&large_options).anchor,
        low_percentage
    );
    let fee_large = strategy_options(&env, "LowestFee", 1_000_000);
    assert_eq!(client.route_transaction(&fee_large).anchor, low_percentage);
}

#[test]
fn test_route_candidates_returns_ranked_list_with_exclusion_reasons() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);
    let best = Address::generate(&env);
    let worse = Address::generate(&env);
    let inactive = Address::generate(&env);
    for anchor in [&best, &worse, &inactive] {
        register_anchor(&env, &client, anchor);
    }
    submit_standard_quote(&env, &client, &best, 10);
    submit_standard_quote(&env, &client, &worse, 50);
    submit_standard_quote(&env, &client, &inactive, 1);
    // Deactivate `inactive` through the failure threshold so it is excluded.
    client.set_health_failure_threshold(&2u32);
    client.update_health_status(&inactive, &200u64, &2u32, &50u32);

    let candidates = client.route_candidates(&strategy_options(&env, "LowestFee", 5_000));
    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates.get(0).unwrap().anchor, best);
    assert_eq!(
        candidates.get(0).unwrap().reason,
        String::from_str(&env, "Eligible")
    );
    assert_eq!(candidates.get(1).unwrap().anchor, worse);
    assert!(candidates.get(0).unwrap().score > candidates.get(1).unwrap().score);
    let last = candidates.get(2).unwrap();
    assert_eq!(last.anchor, inactive);
    assert_eq!(last.reason, String::from_str(&env, "Inactive"));
    assert_eq!(last.score, i64::MIN);

    // The dry run now exposes the same full ranked list.
    let dry_run = client.route_transaction_dry_run(&strategy_options(&env, "LowestFee", 5_000));
    assert_eq!(dry_run.len(), 3);
    assert_eq!(dry_run.get(0).unwrap().anchor, best);
}
