//! Property-based tests for `select_routing_quote` (issue #1534).
//!
//! Generates random anchors, quotes and routing options and asserts the
//! routing invariants:
//!
//!   - the selected quote is never expired, inactive, below `min_reputation`,
//!     or outside the amount range
//!   - `LowestFee` picks a quote with fee <= every other eligible quote
//!   - dry run and real run select the same anchor
//!
//! Gated behind the `proptest-tests` feature so normal CI stays fast.

extern crate std;

use std::{format, vec::Vec as StdVec};

use ed25519_dalek::SigningKey;
use proptest::prelude::*;
use rand::rngs::OsRng;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    vec, Address, Env, String, Symbol, Vec,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::register_attestor_with_sep10;
use crate::storage::key_admin;
use crate::types::{RoutingOptions, RoutingRequest, SERVICE_QUOTES};

/// Ledger time at which quotes are submitted.
const SUBMITTED_AT: u64 = 2_000_000_000;
/// Ledger time at which routing runs. Quotes must be valid when submitted, so
/// expired quotes are produced by advancing the ledger past `valid_until`.
const ROUTED_AT: u64 = SUBMITTED_AT + 600;
/// Consecutive failures after which an anchor is auto-deactivated.
const FAILURE_THRESHOLD: u32 = 3;

#[derive(Clone, Debug)]
struct AnchorCfg {
    active: bool,
    reputation: u32,
    min_amount: u64,
    max_amount: u64,
    fee: u32,
    /// Seconds after `SUBMITTED_AT` at which the quote expires.
    valid_for: u64,
}

fn anchor_cfg() -> impl Strategy<Value = AnchorCfg> {
    (
        any::<bool>(),
        0u32..=10_000u32,
        0u64..100_000u64,
        0u64..100_000u64,
        0u32..=10_000u32,
        1u64..=1_200u64,
    )
        .prop_map(|(active, reputation, a, b, fee, valid_for)| AnchorCfg {
            active,
            reputation,
            min_amount: a.min(b),
            max_amount: a.max(b),
            fee,
            valid_for,
        })
}

fn scenario() -> impl Strategy<Value = (StdVec<AnchorCfg>, u32, u64)> {
    (
        prop::collection::vec(anchor_cfg(), 1..6),
        0u32..10_000u32,
        0u64..100_000u64,
    )
        .prop_filter("at least one eligible anchor", |(cfgs, min_rep, amount)| {
            cfgs.iter().any(|c| eligible(c, *min_rep, *amount))
        })
}

fn eligible(cfg: &AnchorCfg, min_reputation: u32, amount: u64) -> bool {
    cfg.active
        && cfg.reputation >= min_reputation
        && SUBMITTED_AT + cfg.valid_for > ROUTED_AT
        && (cfg.min_amount..=cfg.max_amount).contains(&amount)
}

fn setup_client(env: &Env) -> AnchorKitContractClient<'_> {
    #[allow(deprecated)]
    let contract_id = env.register_contract(None, AnchorKitContract);
    let admin = Address::generate(env);
    env.as_contract(&contract_id, || {
        env.storage().instance().set(&key_admin(env), &admin);
    });
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    client.set_health_failure_threshold(&FAILURE_THRESHOLD);
    client
}

fn register_and_quote(
    env: &Env,
    client: &AnchorKitContractClient,
    anchor: &Address,
    cfg: &AnchorCfg,
) {
    let signing_key = SigningKey::generate(&mut OsRng);
    register_attestor_with_sep10(env, client, anchor, anchor, &signing_key);
    client.configure_services(anchor, &vec![env, SERVICE_QUOTES]);
    client.set_anchor_metadata(
        anchor,
        &cfg.reputation,
        &300u64,
        &10_000u32,
        &5_000u32,
        &0u64,
        &None,
    );
    client.submit_quote(
        anchor,
        &String::from_str(env, "USD"),
        &String::from_str(env, "USDC"),
        &1u64,
        &cfg.fee,
        &cfg.min_amount,
        &cfg.max_amount,
        &(SUBMITTED_AT + cfg.valid_for),
    );
    let failures = if cfg.active { 0 } else { FAILURE_THRESHOLD };
    client.update_health_status(anchor, &100u64, &failures, &100u32);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn routing_selection_invariants((cfgs, min_reputation, amount) in scenario()) {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(SUBMITTED_AT);
        let client = setup_client(&env);

        let mut anchors: StdVec<Address> = StdVec::new();
        for cfg in &cfgs {
            let anchor = Address::generate(&env);
            register_and_quote(&env, &client, &anchor, cfg);
            anchors.push(anchor);
        }
        env.ledger().set_timestamp(ROUTED_AT);

        let options = RoutingOptions {
            request: RoutingRequest {
                base_asset: String::from_str(&env, "USD"),
                quote_asset: String::from_str(&env, "USDC"),
                amount,
                operation_type: 1,
            },
            strategy: vec![&env, Symbol::new(&env, "LowestFee")],
            min_reputation,
            max_anchors: 0,
            require_kyc: false,
            jurisdiction: None,
            fallback_chain: Vec::new(&env),
        };

        // The dry run ranks every anchor, best first. It runs before the real
        // run, which prunes expired quotes from the pair index.
        let ranked = client.route_transaction_dry_run(&options);
        let quote = client.route_transaction(&options);

        let selected = anchors
            .iter()
            .position(|a| a == &quote.anchor)
            .expect("selected anchor must be registered");
        let selected_cfg = &cfgs[selected];

        // Invariant 1: never expired, inactive, below min_reputation, or
        // outside the amount range.
        prop_assert!(
            eligible(selected_cfg, min_reputation, amount),
            "selected anchor ineligible: {:?} vs min_reputation={} amount={}",
            selected_cfg,
            min_reputation,
            amount
        );

        // Invariant 2: LowestFee picks a fee <= every other eligible quote.
        for cfg in cfgs.iter().filter(|c| eligible(c, min_reputation, amount)) {
            prop_assert!(
                quote.fee_percentage <= cfg.fee,
                "LowestFee selected fee {} but {} was eligible",
                quote.fee_percentage,
                cfg.fee
            );
        }

        // Invariant 3: dry run and real run select the same anchor.
        prop_assert_eq!(ranked.get(0).unwrap().anchor, quote.anchor);
    }
}
