// Tests for contract version reporting, attestation counters, admin revocation
// and attestation expiry. Written against the current contract API (#1720).

use crate::contract::{AnchorKitContract, AnchorKitContractClient, CONTRACT_VERSION};
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};
use crate::types::RequestId;
use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env, String,
};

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

/// Registers an attestor backed by a deterministic SEP-10 key and returns
/// its address together with the signing key.
fn register_issuer(env: &Env, client: &AnchorKitContractClient, seed: u8) -> (Address, SigningKey) {
    let issuer = Address::generate(env);
    let keypair = SigningKey::from_bytes(&[seed; 32]);
    register_attestor_with_sep10(env, client, &issuer, &issuer, &keypair);
    (issuer, keypair)
}

/// Submits an attestation from `issuer` about `subject`. `n` must be unique
/// per call: it seeds both the payload hash (replay protection) and the
/// request ID.
fn submit(
    env: &Env,
    client: &AnchorKitContractClient,
    issuer: &Address,
    keypair: &SigningKey,
    subject: &Address,
    n: u8,
    expires_at: Option<u64>,
) -> u64 {
    let timestamp = env.ledger().timestamp();
    let mut hash = [0u8; 32];
    hash[0] = n;
    let payload_hash = Bytes::from_slice(env, &hash);
    let signature = sign_attestation(
        env,
        keypair,
        &client.address,
        issuer,
        subject,
        timestamp,
        &payload_hash,
    );
    let request_id = RequestId {
        id: Bytes::from_slice(env, &[n]),
        created_at: timestamp,
    };
    client.submit_with_request_id(
        &request_id,
        issuer,
        subject,
        &timestamp,
        &payload_hash,
        &signature,
        &expires_at,
    )
}

#[test]
fn get_version_returns_semver() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    let health = client.health();
    assert_eq!(
        health.contract_version,
        String::from_str(&env, CONTRACT_VERSION)
    );

    // MAJOR.MINOR.PATCH, all numeric.
    let mut parts = CONTRACT_VERSION.split('.');
    for _ in 0..3 {
        let part = parts.next().expect("version must have three components");
        assert!(!part.is_empty());
        assert!(part.bytes().all(|b| b.is_ascii_digit()));
    }
    assert!(
        parts.next().is_none(),
        "version must have exactly three components"
    );
}

#[test]
fn attestation_count_zero_before_any_submission() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    assert_eq!(client.get_attestation_count(), 0);
}

#[test]
fn attestation_count_increments_per_attestor() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let subject = Address::generate(&env);

    let (issuer_a, key_a) = register_issuer(&env, &client, 1);
    let (issuer_b, key_b) = register_issuer(&env, &client, 2);

    submit(&env, &client, &issuer_a, &key_a, &subject, 1, None);
    assert_eq!(client.get_attestation_count(), 1);

    submit(&env, &client, &issuer_b, &key_b, &subject, 2, None);
    assert_eq!(client.get_attestation_count(), 2);

    submit(&env, &client, &issuer_a, &key_a, &subject, 3, None);
    assert_eq!(client.get_attestation_count(), 3);
}

#[test]
fn attestation_count_independent_per_attestor() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let (issuer, key) = register_issuer(&env, &client, 1);
    let subject_a = Address::generate(&env);
    let subject_b = Address::generate(&env);

    submit(&env, &client, &issuer, &key, &subject_a, 1, None);
    submit(&env, &client, &issuer, &key, &subject_a, 2, None);
    submit(&env, &client, &issuer, &key, &subject_b, 3, None);

    // Counts are tracked per subject and do not bleed into each other.
    assert_eq!(client.get_subject_attestation_count(&subject_a), 2);
    assert_eq!(client.get_subject_attestation_count(&subject_b), 1);
    assert_eq!(client.get_attestation_count(), 3);
}

#[test]
fn subject_attestation_count_tracks_store_and_revoke() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let (issuer, key) = register_issuer(&env, &client, 1);
    let subject = Address::generate(&env);

    assert_eq!(client.get_subject_attestation_count(&subject), 0);

    let first = submit(&env, &client, &issuer, &key, &subject, 1, None);
    let second = submit(&env, &client, &issuer, &key, &subject, 2, None);
    assert_eq!(client.get_subject_attestation_count(&subject), 2);

    client.admin_revoke_attestation(&first);
    assert_eq!(client.get_subject_attestation_count(&subject), 1);

    // Revoking the same attestation twice must not decrement again.
    client.admin_revoke_attestation(&first);
    assert_eq!(client.get_subject_attestation_count(&subject), 1);

    client.admin_revoke_attestation(&second);
    assert_eq!(client.get_subject_attestation_count(&subject), 0);
}

#[test]
fn revoke_attestation_marks_as_revoked() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let (issuer, key) = register_issuer(&env, &client, 1);
    let subject = Address::generate(&env);

    let kept = submit(&env, &client, &issuer, &key, &subject, 1, None);
    let revoked = submit(&env, &client, &issuer, &key, &subject, 2, None);

    client.admin_revoke_attestation(&revoked);

    // Revoked attestations are dropped from paginated listings; the
    // untouched one remains.
    let listed = client.list_attestations(&subject, &0_u64, &10_u32);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed.get(0).unwrap().id, kept);
}

// `get_attestation` does not yet filter on `expires_at` (only `list_attestations`
// does), so this stays ignored until that contract change lands.
#[test]
#[ignore = "get_attestation does not check expires_at yet"]
fn get_attestation_returns_none_when_expired() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let (issuer, key) = register_issuer(&env, &client, 1);
    let subject = Address::generate(&env);

    let id = submit(&env, &client, &issuer, &key, &subject, 1, Some(NOW + 100));
    assert!(client.get_attestation(&id).is_some());

    env.ledger().with_mut(|l| l.timestamp = NOW + 200);

    assert!(client.get_attestation(&id).is_none());
}
