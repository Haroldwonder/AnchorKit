use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::errors::ErrorCode;
use crate::sep10_test_util::register_attestor_with_sep10;
use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Env, String,
};

fn setup_ledger(env: &Env) {
    env.ledger().set(LedgerInfo {
        timestamp: 1_700_000_000,
        protocol_version: 26,
        sequence_number: 100,
        network_id: Default::default(),
        base_reserve: 100,
        min_persistent_entry_ttl: 4096,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6_312_000,
    });
}

/// Deploys and initializes the contract, returning the client and a
/// SEP-10 registered attestor (registered through the real admin path).
fn setup_registered_attestor<'a>(env: &'a Env) -> (AnchorKitContractClient<'a>, Address) {
    env.mock_all_auths();
    setup_ledger(env);

    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);

    let attestor = Address::generate(env);
    let secret_bytes: [u8; 32] = [3u8; 32];
    let keypair = SigningKey::from_bytes(&secret_bytes);
    register_attestor_with_sep10(env, &client, &attestor, &attestor, &keypair);

    (client, attestor)
}

#[test]
fn test_set_get_endpoint_happy_path() {
    let env = Env::default();
    let (client, attestor) = setup_registered_attestor(&env);

    let endpoint = String::from_str(&env, "https://example.com/api");
    client.set_endpoint(&attestor, &endpoint);

    assert_eq!(client.get_endpoint(&attestor), endpoint);
}

#[test]
fn test_get_endpoint_not_registered() {
    let env = Env::default();
    let (client, _attestor) = setup_registered_attestor(&env);

    let unregistered = Address::generate(&env);
    assert_eq!(
        client.try_get_endpoint(&unregistered).unwrap_err().unwrap(),
        ErrorCode::AttestorNotRegistered.into(),
    );
}

#[test]
fn test_set_endpoint_not_attestor() {
    let env = Env::default();
    let (client, _attestor) = setup_registered_attestor(&env);

    let unregistered = Address::generate(&env);
    let endpoint = String::from_str(&env, "https://example.com");
    assert_eq!(
        client
            .try_set_endpoint(&unregistered, &endpoint)
            .unwrap_err()
            .unwrap(),
        ErrorCode::AttestorNotRegistered.into(),
    );
}

#[test]
fn test_set_endpoint_invalid_url() {
    let env = Env::default();
    let (client, attestor) = setup_registered_attestor(&env);

    // Plain HTTP must be rejected: endpoints are only accepted over HTTPS.
    let invalid = String::from_str(&env, "http://invalid.com");
    assert_eq!(
        client
            .try_set_endpoint(&attestor, &invalid)
            .unwrap_err()
            .unwrap(),
        ErrorCode::InvalidEndpointFormat.into(),
    );
}
