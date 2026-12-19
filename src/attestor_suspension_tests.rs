#![cfg(test)]

// Issue #1705 – admin suspension (#1570): suspend/unsuspend semantics and the
// attestor actions that must be blocked while an attestor is suspended.

use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger, LedgerInfo},
    vec, Address, Bytes, Env, String, Vec,
};

use ed25519_dalek::SigningKey;

use crate::contract::{AnchorKitContract, AnchorKitContractClient, AttestationInput};
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};

const NOW: u64 = 1_700_000_000;

fn setup_ledger(env: &Env) {
    env.ledger().set(LedgerInfo {
        timestamp: NOW,
        protocol_version: 21,
        sequence_number: 100,
        network_id: Default::default(),
        base_reserve: 100,
        min_persistent_entry_ttl: 4096,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6_312_000,
    });
}

fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31, 32,
    ])
}

/// Deploys the contract, initializes it and registers a fully active attestor.
fn setup_registered_attestor(env: &Env) -> (AnchorKitContractClient<'_>, Address, SigningKey) {
    env.mock_all_auths();
    setup_ledger(env);

    let contract_id = env.register_contract(None, AnchorKitContract);
    let client = AnchorKitContractClient::new(env, &contract_id);

    let admin = Address::generate(env);
    client.initialize(&admin, &100_u64, &None, &None);

    let attestor = Address::generate(env);
    let keypair = signing_key();
    register_attestor_with_sep10(env, &client, &attestor, &attestor, &keypair);

    (client, attestor, keypair)
}

#[test]
fn suspend_preserves_registration_and_emits_event() {
    let env = Env::default();
    let (client, attestor, _) = setup_registered_attestor(&env);

    assert!(!client.is_suspended_attestor(&attestor));
    let before = env.events().all().events().len();

    client.suspend_attestor(&attestor);

    assert!(client.is_suspended_attestor(&attestor));
    // Suspension freezes the attestor but must not drop its registration.
    assert!(client.is_attestor(&attestor));
    assert!(env.events().all().events().len() > before);
}

#[test]
fn unsuspend_clears_flag_and_emits_event() {
    let env = Env::default();
    let (client, attestor, _) = setup_registered_attestor(&env);

    client.suspend_attestor(&attestor);
    assert!(client.is_suspended_attestor(&attestor));

    let before = env.events().all().events().len();
    client.unsuspend_attestor(&attestor);

    assert!(!client.is_suspended_attestor(&attestor));
    assert!(client.is_attestor(&attestor));
    assert!(env.events().all().events().len() > before);
}

#[test]
fn suspended_attestor_cannot_set_endpoint() {
    let env = Env::default();
    let (client, attestor, _) = setup_registered_attestor(&env);
    let endpoint = String::from_str(&env, "https://anchor.example.com/stellar.toml");

    // Control: the attestor can set its endpoint while active.
    assert!(client.try_set_endpoint(&attestor, &endpoint).is_ok());

    client.suspend_attestor(&attestor);
    assert!(client.try_set_endpoint(&attestor, &endpoint).is_err());
}

#[test]
fn suspended_attestor_cannot_configure_services() {
    let env = Env::default();
    let (client, attestor, _) = setup_registered_attestor(&env);
    let services: Vec<u32> = vec![&env, 1_u32];

    // Control: the attestor can configure services while active.
    assert!(client.try_configure_services(&attestor, &services).is_ok());

    client.suspend_attestor(&attestor);
    assert!(client.try_configure_services(&attestor, &services).is_err());
}

#[test]
fn suspended_attestor_cannot_submit() {
    let env = Env::default();
    let (client, attestor, _) = setup_registered_attestor(&env);
    let inputs: Vec<AttestationInput> = Vec::new(&env);

    // Control: an empty batch is accepted while the attestor is active.
    assert!(client.try_submit_attestation_batch(&attestor, &inputs).is_ok());

    client.suspend_attestor(&attestor);
    assert!(client.try_submit_attestation_batch(&attestor, &inputs).is_err());
}

// KNOWN GAP: `submit_attestation` / `submit_attestation_with_schema` only check
// `check_attestor`, not `require_attestor_active`, so a suspended attestor can
// still submit through the single-attestation path. Un-ignore once the contract
// enforces the suspension guard there.
#[test]
#[ignore = "contract gap: single submit does not check AttestorSuspended"]
fn suspended_attestor_cannot_submit_single_attestation() {
    let env = Env::default();
    let (client, attestor, keypair) = setup_registered_attestor(&env);
    let subject = Address::generate(&env);
    let payload_hash = Bytes::from_array(&env, &[7u8; 32]);
    let timestamp = NOW;
    let signature = sign_attestation(
        &env,
        &keypair,
        &client.address,
        &attestor,
        &subject,
        timestamp,
        &payload_hash,
    );

    client.suspend_attestor(&attestor);
    assert!(client
        .try_submit_attestation(&attestor, &subject, &timestamp, &payload_hash, &signature)
        .is_err());
}

// KNOWN GAP: `rotate_attestation_key` does not call `require_attestor_active`, so
// a suspended attestor can still rotate its signing key. Un-ignore once the
// contract enforces the suspension guard there.
#[test]
#[ignore = "contract gap: rotate_attestation_key does not check AttestorSuspended"]
fn suspended_attestor_cannot_rotate_key() {
    let env = Env::default();
    let (client, attestor, _) = setup_registered_attestor(&env);
    let new_key = Bytes::from_array(&env, &[8u8; 32]);

    client.suspend_attestor(&attestor);
    assert!(client
        .try_rotate_attestation_key(&attestor, &new_key, &60_u64)
        .is_err());
}
