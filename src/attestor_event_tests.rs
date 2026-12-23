use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::register_attestor_with_sep10;
use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Events as _, MockAuth, MockAuthInvoke},
    Address, Env, IntoVal, String,
};

/// Deploys and initializes the contract. Attestors are registered through the
/// real SEP-10 path (see `register_attestor_with_sep10`), because the contract
/// verifies the token against the issuer's stored key.
fn deploy<'a>(env: &'a Env) -> (AnchorKitContractClient<'a>, Address) {
    env.mock_all_auths();
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    (client, contract_id)
}

fn register_attestor<'a>(env: &'a Env, client: &AnchorKitContractClient<'a>) -> Address {
    let attestor = Address::generate(env);
    let keypair = SigningKey::from_bytes(&[7u8; 32]);
    register_attestor_with_sep10(env, client, &attestor, &attestor, &keypair);
    attestor
}

#[test]
fn test_register_attestor_emits_registered_event() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let events_before = env.events().all().events().len();
    register_attestor(&env, &client);
    assert!(env.events().all().events().len() > events_before);
}

#[test]
fn test_revoke_attestor_emits_revoked_event() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let attestor = register_attestor(&env, &client);

    client.revoke_attestor(&attestor);
    assert!(!env.events().all().events().is_empty());
}

#[test]
fn test_set_get_endpoint_happy_path() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let attestor = register_attestor(&env, &client);
    let endpoint = String::from_str(&env, "https://example.com/api");

    client.set_endpoint(&attestor, &endpoint);
    assert_eq!(client.get_endpoint(&attestor), endpoint);
}

#[test]
#[should_panic(expected = "Error(Contract, #3)")]
fn test_get_endpoint_not_registered() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let attestor = Address::generate(&env);
    client.get_endpoint(&attestor);
}

#[test]
#[should_panic(expected = "Error(Contract, #3)")]
fn test_set_endpoint_not_attestor() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let attestor = Address::generate(&env);
    let endpoint = String::from_str(&env, "https://example.com");
    client.set_endpoint(&attestor, &endpoint);
}

#[test]
#[should_panic(expected = "Error(Contract, #12)")]
fn test_set_endpoint_invalid_url() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let attestor = register_attestor(&env, &client);

    // Plain HTTP must be rejected: endpoints are only accepted over HTTPS.
    let invalid = String::from_str(&env, "http://invalid.com");
    client.set_endpoint(&attestor, &invalid);
}

#[test]
#[should_panic(expected = "Unauthorized")]
fn test_set_endpoint_unauthorized() {
    let env = Env::default();
    let (client, contract_id) = deploy(&env);

    let attestor = register_attestor(&env, &client);
    let endpoint = String::from_str(&env, "https://example.com");

    // Only the attestor itself may set its endpoint. Mock the auth of an
    // unrelated caller, so `attestor.require_auth()` fails.
    let caller = Address::generate(&env);
    let args = (attestor.clone(), endpoint.clone()).into_val(&env);
    let invoke = MockAuthInvoke {
        contract: &contract_id,
        fn_name: "set_endpoint",
        args,
        sub_invokes: &[],
    };
    let auth = MockAuth {
        address: &caller,
        invoke: &invoke,
    };
    client
        .mock_auths(&[auth])
        .set_endpoint(&attestor, &endpoint);
}

#[test]
fn test_endpoint_updated_event() {
    let env = Env::default();
    let (client, _id) = deploy(&env);

    let attestor = register_attestor(&env, &client);
    let endpoint = String::from_str(&env, "https://test.com");

    client.set_endpoint(&attestor, &endpoint);
    assert!(!env.events().all().events().is_empty());
}
