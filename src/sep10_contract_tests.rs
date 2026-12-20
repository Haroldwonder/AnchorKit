#![cfg(test)]

use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env, String,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient, SERVICE_DEPOSITS};
use crate::sep10_test_util::{
    build_sep10_jwt, build_sep10_jwt_with_scope, register_attestor_with_sep10, sign_attestation,
};
use crate::storage::StorageKey;

const NOW: u64 = 1_700_000_000;

fn set_ledger(env: &Env, timestamp: u64) {
    env.ledger().set(LedgerInfo {
        timestamp,
        protocol_version: 21,
        sequence_number: 100,
        network_id: Default::default(),
        base_reserve: 100,
        min_persistent_entry_ttl: 4096,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6_312_000,
    });
}

fn setup(env: &Env) -> (AnchorKitContractClient, Address) {
    env.mock_all_auths();
    set_ledger(env, NOW);
    let contract_id = env.register_contract(None, AnchorKitContract);
    let client = AnchorKitContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize(&admin, &100_u64, &None, &None);
    (client, admin)
}

fn public_key(env: &Env, sk: &SigningKey) -> Bytes {
    Bytes::from_slice(env, sk.verifying_key().as_bytes())
}

/// Register `attestor` as its own SEP-10 issuer, using `sk` for both the
/// SEP-10 JWT key and the initial attestation signing key.
fn registered_attestor(env: &Env, client: &AnchorKitContractClient, sk: &SigningKey) -> Address {
    let attestor = Address::generate(env);
    register_attestor_with_sep10(env, client, &attestor, &attestor, sk);
    attestor
}

/// Submit an attestation signed by `sk` and report whether the contract accepted it.
fn attest_ok(
    env: &Env,
    client: &AnchorKitContractClient,
    issuer: &Address,
    sk: &SigningKey,
    byte: u8,
) -> bool {
    let subject = Address::generate(env);
    let timestamp = env.ledger().timestamp();
    let mut hash = [0u8; 32];
    hash[0] = byte;
    let payload_hash = Bytes::from_slice(env, &hash);
    let signature = sign_attestation(
        env,
        sk,
        &client.address,
        issuer,
        &subject,
        timestamp,
        &payload_hash,
    );
    client
        .try_submit_attestation(issuer, &subject, &timestamp, &payload_hash, &signature)
        .is_ok()
}

#[test]
fn contract_verify_sep10_token_succeeds() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let issuer = Address::generate(&env);
    let sk = SigningKey::from_bytes(&[11u8; 32]);
    client.set_sep10_jwt_verifying_key(&issuer, &public_key(&env, &sk));

    let jwt = build_sep10_jwt(&sk, "anchor-subject", NOW + 3_600);
    let token = String::from_str(&env, &jwt);

    assert!(client.try_verify_sep10_token(&token, &issuer).is_ok());
}

#[test]
fn contract_register_attestor_with_sep10_roundtrip() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let sk = SigningKey::from_bytes(&[12u8; 32]);
    let attestor = registered_attestor(&env, &client, &sk);

    assert!(client.is_attestor(&attestor));
    assert_eq!(client.get_attestation_keys(&attestor).len(), 1);
}

#[test]
fn key_rotation_old_key_still_works_during_window() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let old_sk = SigningKey::from_bytes(&[21u8; 32]);
    let new_sk = SigningKey::from_bytes(&[22u8; 32]);
    let attestor = registered_attestor(&env, &client, &old_sk);

    client.rotate_attestation_key(&attestor, &public_key(&env, &new_sk), &60_u64);

    assert!(attest_ok(&env, &client, &attestor, &old_sk, 1));
    assert!(attest_ok(&env, &client, &attestor, &new_sk, 2));
}

#[test]
fn key_rotation_old_key_rejected_after_removal() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let old_sk = SigningKey::from_bytes(&[31u8; 32]);
    let new_sk = SigningKey::from_bytes(&[32u8; 32]);
    let attestor = registered_attestor(&env, &client, &old_sk);
    client.rotate_attestation_key(&attestor, &public_key(&env, &new_sk), &60_u64);

    client.remove_attestation_key(&attestor, &public_key(&env, &old_sk));

    assert!(!attest_ok(&env, &client, &attestor, &old_sk, 1));
}

#[test]
fn key_rotation_new_key_still_works_after_removal() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let old_sk = SigningKey::from_bytes(&[41u8; 32]);
    let new_sk = SigningKey::from_bytes(&[42u8; 32]);
    let attestor = registered_attestor(&env, &client, &old_sk);
    client.rotate_attestation_key(&attestor, &public_key(&env, &new_sk), &60_u64);

    client.remove_attestation_key(&attestor, &public_key(&env, &old_sk));

    assert!(attest_ok(&env, &client, &attestor, &new_sk, 1));
}

#[test]
fn remove_missing_key_fails_and_removing_last_key_deletes_entry() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let issuer = Address::generate(&env);
    let sk = SigningKey::from_bytes(&[51u8; 32]);
    let other_sk = SigningKey::from_bytes(&[52u8; 32]);
    let pk = public_key(&env, &sk);
    client.set_sep10_jwt_verifying_key(&issuer, &pk);

    assert!(client
        .try_remove_sep10_verifying_key(&issuer, &public_key(&env, &other_sk))
        .is_err());

    assert!(client.try_remove_sep10_verifying_key(&issuer, &pk).is_ok());
    let entry_exists = env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .has(&StorageKey::Sep10Key(issuer.clone()))
    });
    assert!(!entry_exists);
}

#[test]
fn verify_sep10_token_for_service_matching_scope() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let issuer = Address::generate(&env);
    let sk = SigningKey::from_bytes(&[61u8; 32]);
    client.set_sep10_jwt_verifying_key(&issuer, &public_key(&env, &sk));

    let jwt = build_sep10_jwt_with_scope(&sk, "anchor-subject", NOW + 3_600, "deposit withdrawal");
    let token = String::from_str(&env, &jwt);

    assert!(client
        .try_verify_sep10_token_for_service(&token, &issuer, &SERVICE_DEPOSITS)
        .is_ok());
}

#[test]
fn verify_sep10_token_for_service_mismatching_scope() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let issuer = Address::generate(&env);
    let sk = SigningKey::from_bytes(&[71u8; 32]);
    client.set_sep10_jwt_verifying_key(&issuer, &public_key(&env, &sk));

    let jwt = build_sep10_jwt_with_scope(&sk, "anchor-subject", NOW + 3_600, "withdrawal");
    let token = String::from_str(&env, &jwt);

    assert!(client
        .try_verify_sep10_token_for_service(&token, &issuer, &SERVICE_DEPOSITS)
        .is_err());
}
