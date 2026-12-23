use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};

const NOW: u64 = 1_700_000_000;

fn new_env() -> Env {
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
    SigningKey::from_bytes(&[7u8; 32])
}

fn setup_client(env: &Env) -> AnchorKitContractClient<'_> {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    client
}

fn register(env: &Env, client: &AnchorKitContractClient, attestor: &Address) {
    register_attestor_with_sep10(env, client, attestor, attestor, &signing_key());
}

/// Submit an attestation for `attestor` about `subject`. `nonce` varies the
/// payload hash so each submission passes replay protection.
fn submit(
    env: &Env,
    client: &AnchorKitContractClient,
    attestor: &Address,
    subject: &Address,
    nonce: u8,
) -> u64 {
    let mut hash_data = [0u8; 32];
    hash_data[0] = nonce;
    let payload_hash = Bytes::from_slice(env, &hash_data);
    let timestamp = env.ledger().timestamp();
    let signature = sign_attestation(
        env,
        &signing_key(),
        &client.address,
        attestor,
        subject,
        timestamp,
        &payload_hash,
    );
    client.submit_attestation(attestor, subject, &timestamp, &payload_hash, &signature)
}

#[test]
fn returns_some_for_existing_id() {
    let env = new_env();
    let client = setup_client(&env);
    let attestor = Address::generate(&env);
    let subject = Address::generate(&env);

    register(&env, &client, &attestor);
    let id = submit(&env, &client, &attestor, &subject, 1);

    let attestation = client
        .get_attestation(&id)
        .expect("attestation should exist");
    assert_eq!(attestation.id, id);
    assert_eq!(attestation.issuer, attestor);
    assert_eq!(attestation.subject, subject);
    assert!(!attestation.issuer_revoked);
}

#[test]
fn returns_some_for_revoked_id_not_none() {
    // Historical attestations are kept for audit: a revoked issuer's
    // attestation is still returned, with `issuer_revoked` set.
    let env = new_env();
    let client = setup_client(&env);
    let attestor = Address::generate(&env);
    let subject = Address::generate(&env);

    register(&env, &client, &attestor);
    let id = submit(&env, &client, &attestor, &subject, 1);
    client.revoke_attestor(&attestor);

    let attestation = client.get_attestation(&id);
    assert!(attestation.is_some());
    assert_eq!(attestation.unwrap().id, id);
}

#[test]
fn issuer_revoked_true_for_revoked_attestor() {
    // `get_attestation` has no separate validity helper; the revocation
    // signal is the `issuer_revoked` flag on the returned attestation.
    let env = new_env();
    let client = setup_client(&env);
    let attestor = Address::generate(&env);
    let subject = Address::generate(&env);

    register(&env, &client, &attestor);
    let id = submit(&env, &client, &attestor, &subject, 1);
    client.revoke_attestor(&attestor);

    let attestation = client
        .get_attestation(&id)
        .expect("attestation should exist");
    assert!(attestation.issuer_revoked);
}

#[test]
fn reregistered_attestor_new_attestation_not_flagged_revoked() {
    let env = new_env();
    let client = setup_client(&env);
    let attestor = Address::generate(&env);
    let subject = Address::generate(&env);

    register(&env, &client, &attestor);
    submit(&env, &client, &attestor, &subject, 1);
    client.revoke_attestor(&attestor);

    // Re-registration clears the revocation marker, so attestations submitted
    // after it must not be flagged as issued by a revoked attestor.
    register(&env, &client, &attestor);
    let new_id = submit(&env, &client, &attestor, &subject, 2);

    let attestation = client
        .get_attestation(&new_id)
        .expect("attestation should exist");
    assert_eq!(attestation.issuer, attestor);
    assert!(!attestation.issuer_revoked);
}

#[test]
fn reregistered_attestor_keeps_historical_attestations_flagged_revoked() {
    let env = new_env();
    let client = setup_client(&env);
    let attestor = Address::generate(&env);
    let subject = Address::generate(&env);

    register(&env, &client, &attestor);
    let old_id = submit(&env, &client, &attestor, &subject, 1);
    client.revoke_attestor(&attestor);

    // After re-registration the old attestation must stay flagged: it was
    // issued before the revocation, and `AttestorRevokedBefore` records that.
    register(&env, &client, &attestor);
    let old = client
        .get_attestation(&old_id)
        .expect("attestation should exist");
    assert!(old.issuer_revoked);
}
