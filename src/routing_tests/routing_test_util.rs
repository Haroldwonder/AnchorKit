use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Env, String, Symbol, Vec,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::register_attestor_with_sep10;
use crate::storage::StorageKey;
use crate::types::{AssetInfo, RoutingOptions, RoutingRequest, StellarToml};

pub fn make_env() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env
}

pub fn set_ledger(env: &Env, timestamp: u64) {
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

pub fn setup<'a>(env: &'a Env) -> (AnchorKitContractClient<'a>, Address) {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    (client, admin)
}

pub fn register_anchor(env: &Env, client: &AnchorKitContractClient, anchor: &Address) {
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

pub fn make_request(env: &Env) -> RoutingRequest {
    RoutingRequest {
        base_asset: String::from_str(env, "USD"),
        quote_asset: String::from_str(env, "USDC"),
        amount: 5000,
        operation_type: 1,
    }
}

pub fn jurisdiction(env: &Env, code: &str) -> Option<String> {
    Some(String::from_str(env, code))
}

pub fn submit_standard_quote(
    env: &Env,
    client: &AnchorKitContractClient,
    anchor: &Address,
    fee: u32,
) {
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

pub fn make_lowest_fee_options(env: &Env) -> RoutingOptions {
    let mut strategy = Vec::new(env);
    strategy.push_back(Symbol::new(env, "LowestFee"));
    RoutingOptions {
        request: make_request(env),
        strategy,
        min_reputation: 0,
        max_anchors: 0,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(env),
    }
}

/// Cache a SEP-6 asset entry with the given fixed fee for an anchor.
pub fn cache_asset_fixed_fee(
    env: &Env,
    client: &AnchorKitContractClient,
    anchor: &Address,
    fixed: u64,
) {
    let mut currencies = Vec::new(env);
    currencies.push_back(AssetInfo {
        code: String::from_str(env, "USD"),
        issuer: String::from_str(env, "GABC123"),
        deposit_enabled: true,
        withdrawal_enabled: true,
        deposit_fee_fixed: fixed,
        deposit_fee_percent: 0,
        withdrawal_fee_fixed: fixed,
        withdrawal_fee_percent: 0,
        deposit_min_amount: 1,
        deposit_max_amount: 10_000_000,
        withdrawal_min_amount: 1,
        withdrawal_max_amount: 10_000_000,
        decimals: 7,
    });
    let toml = StellarToml {
        version: String::from_str(env, "2.0.0"),
        network_passphrase: String::from_str(env, "Test SDF Network ; September 2015"),
        accounts: Vec::new(env),
        signing_key: None,
        currencies,
        fiat_currencies: Vec::new(env),
        transfer_server: String::from_str(env, "https://api.example.com"),
        transfer_server_sep0024: String::from_str(env, "https://api.example.com/sep24"),
        kyc_server: String::from_str(env, "https://kyc.example.com"),
        web_auth_endpoint: String::from_str(env, "https://auth.example.com"),
        claimable_balance_supported: false,
    };
    env.as_contract(&client.address, || {
        env.storage()
            .temporary()
            .set(&StorageKey::TomlCache(anchor.clone()), &toml);
    });
}

pub fn strategy_options(env: &Env, name: &str, amount: u64) -> RoutingOptions {
    let mut strategy = Vec::new(env);
    strategy.push_back(Symbol::new(env, name));
    let mut request = make_request(env);
    request.amount = amount;
    RoutingOptions {
        request,
        strategy,
        min_reputation: 0,
        max_anchors: 0,
        require_kyc: false,
        jurisdiction: None,
        fallback_chain: Vec::new(env),
    }
}
