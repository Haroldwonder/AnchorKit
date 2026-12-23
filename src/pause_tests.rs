use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env, String,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};

const NOW: u64 = 1_700_000_000;

fn setup(env: &Env) -> (AnchorKitContractClient<'_>, Address) {
    env.mock_all_auths();
    env.ledger().set(LedgerInfo {
        timestamp: NOW,
        protocol_version: 26,
        sequence_number: 100,
        network_id: Default::default(),
        base_reserve: 100,
        min_persistent_entry_ttl: 4096,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6_312_000,
    });
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    (client, admin)
}

fn payload(env: &Env, byte: u8) -> Bytes {
    let mut b = Bytes::new(env);
    for _ in 0..32 {
        b.push_back(byte);
    }
    b
}

#[test]
fn is_paused_false_by_default() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    assert!(!client.is_paused());
}

#[test]
fn pause_sets_paused_flag() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    client.pause_contract();
    assert!(client.is_paused());
}

#[test]
fn unpause_clears_paused_flag() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    client.pause_contract();
    client.unpause_contract();
    assert!(!client.is_paused());
}

#[test]
fn submit_attestation_rejected_when_paused() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let signing_key = SigningKey::from_bytes(&[9u8; 32]);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &signing_key);

    client.pause_contract();

    let p = payload(&env, 0x01);
    let sig = sign_attestation(
        &env,
        &signing_key,
        &client.address,
        &issuer,
        &subject,
        NOW,
        &p,
    );
    assert!(client
        .try_submit_attestation(&issuer, &subject, &NOW, &p, &sig)
        .is_err());
}

#[test]
fn register_attestor_rejected_when_paused() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    let attestor = Address::generate(&env);
    let signing_key = SigningKey::from_bytes(&[9u8; 32]);
    let pk = Bytes::from_slice(&env, signing_key.verifying_key().as_bytes());
    client.set_sep10_jwt_verifying_key(&attestor, &pk);

    client.pause_contract();

    let token = String::from_str(&env, "unused");
    assert!(client
        .try_register_attestor(&attestor, &token, &attestor)
        .is_err());
}

#[test]
fn submit_attestation_succeeds_after_unpause() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let signing_key = SigningKey::from_bytes(&[9u8; 32]);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &signing_key);

    client.pause_contract();
    client.unpause_contract();

    let p = payload(&env, 0x01);
    let sig = sign_attestation(
        &env,
        &signing_key,
        &client.address,
        &issuer,
        &subject,
        NOW,
        &p,
    );
    let id = client.submit_attestation(&issuer, &subject, &NOW, &p, &sig);
    assert_eq!(id, 0);
}

#[test]
fn submit_with_request_id_rejected_when_paused() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let signing_key = SigningKey::from_bytes(&[9u8; 32]);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &signing_key);

    client.pause_contract();

    let req_id = client.generate_request_id();
    let p = payload(&env, 0x01);
    let sig = sign_attestation(
        &env,
        &signing_key,
        &client.address,
        &issuer,
        &subject,
        NOW,
        &p,
    );
    assert!(client
        .try_submit_with_request_id(&req_id, &issuer, &subject, &NOW, &p, &sig, &None)
        .is_err());
}
