use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};
use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env,
};

#[test]
fn test_submit_attestation_happy_path() {
    let env = Env::default();
    env.mock_all_auths();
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

    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(&env, &contract_id);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    client.initialize(&100_u64, &None, &None);

    // Deterministic key material so the happy path registers a real SEP-10
    // verifying key and submits a valid attestation signature.
    let secret_bytes: [u8; 32] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32,
    ];
    let keypair = SigningKey::from_bytes(&secret_bytes);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &keypair);

    let mut hash_data = [0u8; 32];
    hash_data[0] = 1;
    let payload_hash = Bytes::from_slice(&env, &hash_data);
    let timestamp = env.ledger().timestamp();
    let signature = sign_attestation(
        &env,
        &keypair,
        &client.address,
        &issuer,
        &subject,
        timestamp,
        &payload_hash,
    );

    let id = client.submit_attestation(&issuer, &subject, &timestamp, &payload_hash, &signature);

    assert_eq!(id, 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #15)")]
fn test_submit_attestation_empty_hash() {
    let env = Env::default();
    env.mock_all_auths();
    // Keep the submission timestamp inside the replay window so the length
    // guard is what rejects the call, not `InvalidTimestamp`.
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(&env, &contract_id);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);

    let keypair = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &keypair);

    // Empty hash
    let payload_hash = Bytes::new(&env);
    let signature = Bytes::from_slice(&env, &[0u8; 64]);
    let timestamp = 900;

    client.submit_attestation(&issuer, &subject, &timestamp, &payload_hash, &signature);
}

#[test]
#[should_panic(expected = "Error(Contract, #15)")]
fn test_submit_attestation_short_hash() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(&env, &contract_id);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);

    let keypair = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &keypair);

    // 31-byte hash (one byte short)
    let payload_hash = Bytes::from_slice(&env, &[0u8; 31]);
    let signature = Bytes::from_slice(&env, &[0u8; 64]);
    let timestamp = 900;

    client.submit_attestation(&issuer, &subject, &timestamp, &payload_hash, &signature);
}

#[test]
fn test_submit_attestation_valid_signature() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(&env, &contract_id);

    // Using a predictable hardcoded seed for deterministic tests
    let secret_bytes: [u8; 32] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32,
    ];
    let keypair = ed25519_dalek::SigningKey::from_bytes(&secret_bytes);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);

    // Registering through SEP-10 sets both the JWT verifying key and the
    // attestation signing key, and marks the issuer as a registered attestor.
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &keypair);

    let mut hash_data = [0u8; 32];
    hash_data[0] = 42;
    let payload_hash = Bytes::from_slice(&env, &hash_data);

    let timestamp = 900;
    let signature = sign_attestation(
        &env,
        &keypair,
        &contract_id,
        &issuer,
        &subject,
        timestamp,
        &payload_hash,
    );

    let id = client.submit_attestation(&issuer, &subject, &timestamp, &payload_hash, &signature);

    assert_eq!(id, 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #4)")]
fn test_submit_attestation_tampered_signature() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(&env, &contract_id);

    let secret_bytes: [u8; 32] = [2u8; 32];
    let keypair = ed25519_dalek::SigningKey::from_bytes(&secret_bytes);

    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);

    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &keypair);

    let mut hash_data = [0u8; 32];
    hash_data[0] = 42;
    let payload_hash = Bytes::from_slice(&env, &hash_data);

    let timestamp = 900;

    // Sign correctly, then flip one byte so only the tamper can explain the
    // verification failure.
    let good = sign_attestation(
        &env,
        &keypair,
        &contract_id,
        &issuer,
        &subject,
        timestamp,
        &payload_hash,
    );
    let mut sig_arr = [0u8; 64];
    good.copy_into_slice(&mut sig_arr);
    sig_arr[0] ^= 1;
    let signature = Bytes::from_slice(&env, &sig_arr);

    client.submit_attestation(&issuer, &subject, &timestamp, &payload_hash, &signature);
}

// ---------------------------------------------------------------------------
// #1376: the signature covers issuer, subject, timestamp, contract and network
// ---------------------------------------------------------------------------

/// A registered issuer with a signing key on a fresh contract, ledger at t=1000.
fn signed_setup(
    env: &Env,
    seed: u8,
) -> (
    Address,
    AnchorKitContractClient<'_>,
    ed25519_dalek::SigningKey,
    Address,
    Bytes,
) {
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(env, &contract_id);
    let keypair = ed25519_dalek::SigningKey::from_bytes(&[seed; 32]);
    let issuer = Address::generate(env);
    register_attestor_with_sep10(env, &client, &issuer, &issuer, &keypair);
    (
        contract_id,
        client,
        keypair,
        issuer,
        Bytes::from_slice(env, &[7u8; 32]),
    )
}

#[test]
fn test_attestation_signature_binds_subject_and_timestamp() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer, payload_hash) = signed_setup(&env, 3);
    let subject = Address::generate(&env);
    let sig = crate::sep10_test_util::sign_attestation(
        &env,
        &keypair,
        &contract_id,
        &issuer,
        &subject,
        900,
        &payload_hash,
    );

    // Changing the subject or the timestamp invalidates the signature.
    let other_subject = Address::generate(&env);
    assert_eq!(
        client
            .try_submit_attestation(&issuer, &other_subject, &900, &payload_hash, &sig)
            .unwrap_err()
            .unwrap(),
        crate::errors::ErrorCode::UnauthorizedAttestor.into(),
    );
    assert_eq!(
        client
            .try_submit_attestation(&issuer, &subject, &901, &payload_hash, &sig)
            .unwrap_err()
            .unwrap(),
        crate::errors::ErrorCode::UnauthorizedAttestor.into(),
    );

    // The untouched submission verifies.
    assert_eq!(
        client.submit_attestation(&issuer, &subject, &900, &payload_hash, &sig),
        0
    );
}

#[test]
fn test_attestation_signature_is_bound_to_the_contract() {
    let env = Env::default();
    let (contract_a, _client_a, keypair, issuer, payload_hash) = signed_setup(&env, 4);
    let subject = Address::generate(&env);
    let sig_for_a = crate::sep10_test_util::sign_attestation(
        &env,
        &keypair,
        &contract_a,
        &issuer,
        &subject,
        900,
        &payload_hash,
    );

    // A second deployment registering the same issuer key must not accept it.
    let admin_b = Address::generate(&env);
    let contract_b = env.register(AnchorKitContract, (admin_b,));
    let client_b = AnchorKitContractClient::new(&env, &contract_b);
    register_attestor_with_sep10(&env, &client_b, &issuer, &issuer, &keypair);

    assert_eq!(
        client_b
            .try_submit_attestation(&issuer, &subject, &900, &payload_hash, &sig_for_a)
            .unwrap_err()
            .unwrap(),
        crate::errors::ErrorCode::UnauthorizedAttestor.into(),
    );
}
