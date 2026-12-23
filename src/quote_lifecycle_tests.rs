use soroban_sdk::{
    testutils::{Address as _, Events, Ledger, LedgerInfo},
    Address, Env, String, Symbol, Vec,
};

use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::register_attestor_with_sep10;
use crate::types::{RoutingOptions, RoutingRequest};

const LEDGER_START: u64 = 1_000_000;
const VALID_UNTIL: u64 = 1_003_600;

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

fn setup<'a>(env: &'a Env) -> AnchorKitContractClient<'a> {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    client
}

fn register_anchor(env: &Env, client: &AnchorKitContractClient, anchor: &Address) {
    let signing_key = SigningKey::generate(&mut OsRng);
    register_attestor_with_sep10(env, client, anchor, anchor, &signing_key);
    let mut services = Vec::new(env);
    services.push_back(1u32);
    services.push_back(3u32);
    client.configure_services(anchor, &services);
    client.set_anchor_metadata(
        anchor,
        &5000u32,
        &300u64,
        &7500u32,
        &9900u32,
        &1_000_000u64,
        &None,
    );
}

fn submit(
    env: &Env,
    client: &AnchorKitContractClient,
    anchor: &Address,
    fee: u32,
    valid_until: u64,
) -> u64 {
    client.submit_quote(
        anchor,
        &String::from_str(env, "USD"),
        &String::from_str(env, "USDC"),
        &10000u64,
        &fee,
        &100u64,
        &100000u64,
        &valid_until,
    )
}

fn lowest_fee_options(env: &Env) -> RoutingOptions {
    let mut strategy = Vec::new(env);
    strategy.push_back(Symbol::new(env, "LowestFee"));
    RoutingOptions {
        request: RoutingRequest {
            base_asset: String::from_str(env, "USD"),
            quote_asset: String::from_str(env, "USDC"),
            amount: 5000,
            operation_type: 1,
        },
        strategy,
        min_reputation: 0,
        max_anchors: 2,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(env),
    }
}

#[test]
fn cancelled_quote_is_rejected_by_receive_quote() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    let receiver = Address::generate(&env);

    let quote_id = submit(&env, &client, &anchor, 25, VALID_UNTIL);
    assert!(client
        .try_receive_quote(&receiver, &anchor, &quote_id)
        .is_ok());

    client.cancel_quote(&anchor, &quote_id);

    assert!(client
        .try_receive_quote(&receiver, &anchor, &quote_id)
        .is_err());
}

#[test]
fn cancel_quote_emits_event() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    let quote_id = submit(&env, &client, &anchor, 25, VALID_UNTIL);

    client.cancel_quote(&anchor, &quote_id);

    // SDK 26 clears the event buffer at the start of every invocation, so read
    // it right after the cancel: it must contain the cancellation event.
    assert!(!env.events().all().events().is_empty());
}

#[test]
fn cancel_twice_or_unknown_fails() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    let quote_id = submit(&env, &client, &anchor, 25, VALID_UNTIL);

    client.cancel_quote(&anchor, &quote_id);
    assert!(client.try_cancel_quote(&anchor, &quote_id).is_err());

    // Unknown quote id for an anchor that has quotes.
    assert!(client.try_cancel_quote(&anchor, &999u64).is_err());

    // Anchor that never submitted a quote.
    let stranger = Address::generate(&env);
    assert!(client.try_cancel_quote(&stranger, &1u64).is_err());
}

#[test]
fn cancelled_quote_is_skipped_by_routing() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);

    let cheap = Address::generate(&env);
    let pricey = Address::generate(&env);
    register_anchor(&env, &client, &cheap);
    register_anchor(&env, &client, &pricey);

    let cheap_id = submit(&env, &client, &cheap, 10, VALID_UNTIL);
    submit(&env, &client, &pricey, 50, VALID_UNTIL);

    // Sanity: without cancellation the cheaper anchor wins.
    assert_eq!(
        client.route_transaction(&lowest_fee_options(&env)).anchor,
        cheap
    );

    client.cancel_quote(&cheap, &cheap_id);

    let best = client.route_transaction(&lowest_fee_options(&env));
    assert_eq!(best.anchor, pricey);
    assert_ne!(best.quote_id, cheap_id);
}

#[test]
fn cancelling_only_quote_leaves_no_route() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);
    let quote_id = submit(&env, &client, &anchor, 25, VALID_UNTIL);

    client.cancel_quote(&anchor, &quote_id);

    assert!(client
        .try_route_transaction(&lowest_fee_options(&env))
        .is_err());
}

#[test]
fn get_latest_quote_returns_most_recent() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);

    assert!(client.get_latest_quote(&anchor).is_none());

    submit(&env, &client, &anchor, 10, VALID_UNTIL);
    let second = submit(&env, &client, &anchor, 20, VALID_UNTIL);

    let latest = client.get_latest_quote(&anchor).unwrap();
    assert_eq!(latest.quote_id, second);
    assert_eq!(latest.fee_percentage, 20);
}

#[test]
fn list_quotes_paginates_and_prunes() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);

    let q1 = submit(&env, &client, &anchor, 10, VALID_UNTIL);
    let q2 = submit(&env, &client, &anchor, 11, VALID_UNTIL);
    let q3 = submit(&env, &client, &anchor, 12, VALID_UNTIL);
    let q4 = submit(&env, &client, &anchor, 13, VALID_UNTIL);

    // Cancelled quotes are pruned from listings.
    client.cancel_quote(&anchor, &q2);

    let all = client.list_quotes(&anchor, &0u32, &10u32);
    assert_eq!(all.len(), 3);
    assert_eq!(all.get(0).unwrap().quote_id, q1);
    assert_eq!(all.get(1).unwrap().quote_id, q3);
    assert_eq!(all.get(2).unwrap().quote_id, q4);

    // Offset counts only eligible quotes.
    let page = client.list_quotes(&anchor, &1u32, &1u32);
    assert_eq!(page.len(), 1);
    assert_eq!(page.get(0).unwrap().quote_id, q3);

    assert_eq!(client.list_quotes(&anchor, &3u32, &10u32).len(), 0);

    // Advance past the first batch's expiry, then submit a longer-lived quote.
    set_ledger(&env, VALID_UNTIL - 1_000);
    let q5 = submit(&env, &client, &anchor, 14, VALID_UNTIL + 3_600);

    set_ledger(&env, VALID_UNTIL);
    // q1, q3, q4 are now expired (valid_until <= now) and must be pruned.
    let active = client.list_quotes(&anchor, &0u32, &10u32);
    assert_eq!(active.len(), 1);
    assert_eq!(active.get(0).unwrap().quote_id, q5);
}

#[test]
fn list_quotes_respects_max_page_size() {
    let env = make_env();
    set_ledger(&env, LEDGER_START);
    let client = setup(&env);
    let anchor = Address::generate(&env);
    register_anchor(&env, &client, &anchor);

    assert_eq!(client.get_max_page_size(), 50);

    for fee in 10..14u32 {
        submit(&env, &client, &anchor, fee, VALID_UNTIL);
    }

    client.set_max_page_size(&2u32);
    assert_eq!(client.get_max_page_size(), 2);
    assert_eq!(client.list_quotes(&anchor, &0u32, &100u32).len(), 2);
    assert_eq!(client.list_quotes(&anchor, &0u32, &0u32).len(), 0);

    // Out-of-range page sizes are rejected.
    assert!(client.try_set_max_page_size(&0u32).is_err());
    assert!(client.try_set_max_page_size(&201u32).is_err());
    assert_eq!(client.get_max_page_size(), 2);
}
