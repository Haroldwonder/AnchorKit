// Tests for attestor registration caps, duplicate registration, and the
// batch / session attestation submission paths (issue #1703).

use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env, Vec,
};

use ed25519_dalek::SigningKey;

use crate::contract::{
    AnchorKitContract, AnchorKitContractClient, AttestationInput, MAX_ATTESTORS,
};
use crate::errors::ErrorCode;
use crate::rate_limiter::RateLimitConfig;
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};

const NOW: u64 = 1_700_000_000;

fn make_env() -> Env {
    let env = Env::default();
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
    env
}

fn signing_key() -> SigningKey {
    let secret_bytes: [u8; 32] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32,
    ];
    SigningKey::from_bytes(&secret_bytes)
}

/// Deploy and initialize the contract. Returns the client and the admin address.
fn setup(env: &Env) -> AnchorKitContractClient<'_> {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    client
}

/// Register a fresh attestor whose SEP-10 issuer is `issuer`.
fn register(env: &Env, client: &AnchorKitContractClient, issuer: &Address, attestor: &Address) {
    register_attestor_with_sep10(env, client, attestor, issuer, &signing_key());
}

/// Build a SEP-10 token for `attestor` signed by the shared test key, so that
/// `try_register_attestor` gets past token verification and reaches the cap /
/// duplicate checks under test. Assumes the issuer's verifying key is already set.
fn sep10_token(env: &Env, attestor: &Address) -> soroban_sdk::String {
    let sub = attestor.to_string();
    let mut buf = [0u8; 128];
    let len = (sub.len() as usize).min(128);
    sub.copy_into_slice(&mut buf[..len]);
    let sub_str = core::str::from_utf8(&buf[..len]).unwrap_or("");
    let exp = env.ledger().timestamp().saturating_add(86_400);
    let jwt = crate::sep10_test_util::build_sep10_jwt(&signing_key(), sub_str, exp);
    soroban_sdk::String::from_str(env, jwt.as_str())
}

fn hash(env: &Env, tag: u8) -> Bytes {
    let mut data = [0u8; 32];
    data[0] = tag;
    Bytes::from_slice(env, &data)
}

fn input(
    env: &Env,
    contract_id: &Address,
    issuer: &Address,
    subject: &Address,
    tag: u8,
) -> AttestationInput {
    let payload_hash = hash(env, tag);
    let signature = sign_attestation(
        env,
        &signing_key(),
        contract_id,
        issuer,
        subject,
        NOW,
        &payload_hash,
    );
    AttestationInput {
        subject: subject.clone(),
        timestamp: NOW,
        payload_hash,
        signature,
        schema_id: None,
    }
}

fn batch(env: &Env, items: &[AttestationInput]) -> Vec<AttestationInput> {
    let mut v = Vec::new(env);
    for item in items {
        v.push_back(item.clone());
    }
    v
}

fn rate_limit(max_submissions: u32) -> RateLimitConfig {
    RateLimitConfig {
        max_submissions,
        window_length: 100,
        burst: 0,
    }
}

#[test]
fn test_attestor_cap_enforced() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);

    for _ in 0..MAX_ATTESTORS {
        let attestor = Address::generate(&env);
        register(&env, &client, &issuer, &attestor);
    }

    // The next registration must be rejected once the cap is reached.
    let overflow = Address::generate(&env);
    let result = client.try_register_attestor(&overflow, &sep10_token(&env, &overflow), &issuer);
    assert_eq!(
        result.unwrap_err().unwrap(),
        ErrorCode::AttestorCapExceeded.into()
    );
}

#[test]
fn test_double_register_rejected() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    let attestor = Address::generate(&env);

    register(&env, &client, &issuer, &attestor);

    let result = client.try_register_attestor(&attestor, &sep10_token(&env, &attestor), &issuer);
    assert_eq!(
        result.unwrap_err().unwrap(),
        ErrorCode::AttestorAlreadyRegistered.into(),
    );
}

#[test]
fn test_batch_empty_returns_empty_vec() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    register(&env, &client, &issuer, &issuer);

    let ids = client.submit_attestation_batch(&issuer, &Vec::new(&env));
    assert_eq!(ids.len(), 0);
}

#[test]
fn test_batch_assigns_sequential_ids() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    register(&env, &client, &issuer, &issuer);

    let subject = Address::generate(&env);
    let items = [
        input(&env, &client.address, &issuer, &subject, 1),
        input(&env, &client.address, &issuer, &subject, 2),
        input(&env, &client.address, &issuer, &subject, 3),
    ];
    let ids = client.submit_attestation_batch(&issuer, &batch(&env, &items));

    assert_eq!(ids.len(), 3);
    assert_eq!(ids.get(0).unwrap(), 0);
    assert_eq!(ids.get(1).unwrap(), 1);
    assert_eq!(ids.get(2).unwrap(), 2);
}

#[test]
fn test_batch_replay_rejected() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    register(&env, &client, &issuer, &issuer);

    let subject = Address::generate(&env);
    let first = [input(&env, &client.address, &issuer, &subject, 7)];
    client.submit_attestation_batch(&issuer, &batch(&env, &first));

    // Re-submitting the same payload hash inside a batch must be rejected.
    let replay = [input(&env, &client.address, &issuer, &subject, 7)];
    let result = client.try_submit_attestation_batch(&issuer, &batch(&env, &replay));
    assert_eq!(result.unwrap_err().unwrap(), ErrorCode::ReplayAttack.into());
}

#[test]
fn test_batch_unregistered_issuer_rejected() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);

    let items = [input(&env, &client.address, &issuer, &subject, 1)];
    let result = client.try_submit_attestation_batch(&issuer, &batch(&env, &items));
    assert_eq!(
        result.unwrap_err().unwrap(),
        ErrorCode::AttestorNotRegistered.into(),
    );
}

#[test]
fn test_batch_rate_limit_enforced() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    register(&env, &client, &issuer, &issuer);
    client.update_rate_limit_config(&rate_limit(2));

    let subject = Address::generate(&env);
    // Each batch item consumes one submission from the issuer's window.
    let items = [
        input(&env, &client.address, &issuer, &subject, 1),
        input(&env, &client.address, &issuer, &subject, 2),
        input(&env, &client.address, &issuer, &subject, 3),
    ];
    let result = client.try_submit_attestation_batch(&issuer, &batch(&env, &items));
    assert_eq!(
        result.unwrap_err().unwrap(),
        ErrorCode::RateLimitExceeded.into()
    );
}

#[test]
fn test_session_rate_limit_enforced() {
    let env = make_env();
    let client = setup(&env);
    let issuer = Address::generate(&env);
    register(&env, &client, &issuer, &issuer);
    client.update_rate_limit_config(&rate_limit(2));

    let session_id = client.create_session(&issuer);
    let subject = Address::generate(&env);

    for tag in 1..=2u8 {
        let item = input(&env, &client.address, &issuer, &subject, tag);
        client.submit_attestation_with_session(
            &session_id,
            &issuer,
            &subject,
            &item.timestamp,
            &item.payload_hash,
            &item.signature,
            &None,
        );
    }

    let item = input(&env, &client.address, &issuer, &subject, 3);
    let result = client.try_submit_attestation_with_session(
        &session_id,
        &issuer,
        &subject,
        &item.timestamp,
        &item.payload_hash,
        &item.signature,
        &None,
    );
    assert_eq!(
        result.unwrap_err().unwrap(),
        ErrorCode::RateLimitExceeded.into()
    );
}
