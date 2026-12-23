use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::register_attestor_with_sep10;
use crate::types::{RoutingOptions, RoutingRequest};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Env, String, Symbol, Vec,
};

fn make_env() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env
}

fn set_ledger(env: &Env, timestamp: u64) {
    env.ledger().set(LedgerInfo {
        timestamp,
        protocol_version: 26,
        sequence_number: 0,
        network_id: Default::default(),
        base_reserve: 0,
        min_persistent_entry_ttl: 4096,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6312000,
    });
}

fn setup<'a>(env: &'a Env) -> (AnchorKitContractClient<'a>, Address) {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    (client, admin)
}

fn register_anchor(env: &Env, client: &AnchorKitContractClient, anchor: &Address) {
    let signing_key = SigningKey::generate(&mut OsRng);
    register_attestor_with_sep10(env, client, anchor, anchor, &signing_key);
    let mut services = Vec::new(env);
    services.push_back(1u32);
    services.push_back(3u32);
    client.configure_services(anchor, &services);
}

fn submit_quote(env: &Env, client: &AnchorKitContractClient, anchor: &Address, fee: u32) {
    client.submit_quote(
        anchor,
        &String::from_str(env, "USD"),
        &String::from_str(env, "USDC"),
        &10000u64,
        &fee,
        &100u64,
        &100000u64,
        &1_003_600u64,
    );
}

fn make_options(env: &Env, strategy_name: &str) -> RoutingOptions {
    let mut strategy = Vec::new(env);
    strategy.push_back(Symbol::new(env, strategy_name));
    RoutingOptions {
        request: RoutingRequest {
            base_asset: String::from_str(env, "USD"),
            quote_asset: String::from_str(env, "USDC"),
            amount: 5000,
            operation_type: 1,
        },
        strategy,
        min_reputation: 0,
        max_anchors: 0,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(env),
    }
}

#[test]
fn balanced_zero_fee_quote_beats_paid_quote() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    // Identical metadata; only the fee differs.
    let free = Address::generate(&env);
    let paid = Address::generate(&env);
    register_anchor(&env, &client, &free);
    register_anchor(&env, &client, &paid);
    client.set_anchor_metadata(
        &free,
        &5000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<String>,
    );
    client.set_anchor_metadata(
        &paid,
        &5000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<String>,
    );
    submit_quote(&env, &client, &paid, 10);
    submit_quote(&env, &client, &free, 0);

    let best = client.route_transaction(&make_options(&env, "Balanced"));
    assert_eq!(best.anchor, free);
    assert_eq!(best.fee_percentage, 0);
}

#[test]
fn balanced_instant_settlement_beats_timed_settlement() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    // Identical metadata except settlement time; identical fee.
    let instant = Address::generate(&env);
    let timed = Address::generate(&env);
    register_anchor(&env, &client, &instant);
    register_anchor(&env, &client, &timed);
    client.set_anchor_metadata(
        &instant,
        &5000u32,
        &0u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<String>,
    );
    client.set_anchor_metadata(
        &timed,
        &5000u32,
        &100u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<String>,
    );
    submit_quote(&env, &client, &timed, 25);
    submit_quote(&env, &client, &instant, 25);

    let best = client.route_transaction(&make_options(&env, "Balanced"));
    assert_eq!(best.anchor, instant);
}

#[test]
fn weighted_never_selects_zero_weight_anchor() {
    let env = make_env();
    set_ledger(&env, 1_000_000);
    let (client, _) = setup(&env);

    // Zero-weight anchor: availability 0% gives a health score of 0.
    let zero_weight = Address::generate(&env);
    // Positive-weight anchor: full availability gives a health score of 100.
    let weighted = Address::generate(&env);
    register_anchor(&env, &client, &zero_weight);
    register_anchor(&env, &client, &weighted);
    client.set_anchor_metadata(
        &zero_weight,
        &5000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<String>,
    );
    client.set_anchor_metadata(
        &weighted,
        &5000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None::<String>,
    );
    submit_quote(&env, &client, &zero_weight, 25);
    submit_quote(&env, &client, &weighted, 25);
    client.update_health_status(&zero_weight, &0u64, &0u32, &0u32);
    client.update_health_status(&weighted, &0u64, &0u32, &100u32);

    // Guard against a vacuous pass: the zero-weight anchor must be routable,
    // so the only reason it is never chosen is its weight.
    let candidates = client.route_candidates(&make_options(&env, "Weighted"));
    let eligible = String::from_str(&env, "Eligible");
    let zero_candidate = candidates.iter().find(|c| c.anchor == zero_weight).unwrap();
    assert_eq!(zero_candidate.reason, eligible);

    for _ in 0..20 {
        let best = client.route_transaction(&make_options(&env, "Weighted"));
        assert_eq!(best.anchor, weighted);
    }
}
