use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger, LedgerInfo},
    Address, Bytes, Env, String,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::errors::ErrorCode;
use crate::storage::StorageKey;
use crate::types::Attestation;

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

/// Deploy the contract and write an attestation record directly into storage.
///
/// Going through `submit_attestation*` would require admin setup and a valid
/// SEP-10 key, which is irrelevant to expiry handling, so fixtures are written
/// straight to the persistent keys the contract reads from.
fn setup_attestation(
    env: &Env,
    issuer: &Address,
    subject: &Address,
    id: u64,
    expires_at: Option<u64>,
) -> (Address, AnchorKitContractClient<'static>) {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(env, &contract_id);

    let attestation = Attestation {
        id,
        issuer: issuer.clone(),
        subject: subject.clone(),
        timestamp: NOW,
        payload_hash: Bytes::from_array(env, &[7u8; 32]),
        signature: Bytes::from_array(env, &[9u8; 64]),
        issuer_revoked: false,
        expires_at,
        schema_id: None,
    };

    env.as_contract(&contract_id, || {
        env.storage()
            .persistent()
            .set(&StorageKey::Attest(id), &attestation);
        env.storage()
            .persistent()
            .set(&StorageKey::SubjectAttestation(subject.clone(), 0), &id);
        env.storage()
            .persistent()
            .set(&StorageKey::SubjectCount(subject.clone()), &1u64);
    });

    (contract_id, client)
}

#[test]
fn issuer_can_extend_expiry_and_event_is_emitted() {
    let env = make_env();
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let (_, client) = setup_attestation(&env, &issuer, &subject, 0, Some(NOW + 1_000));

    client.extend_attestation_expiry(&issuer, &0, &(NOW + 5_000));
    // SDK 26 clears the event buffer at the start of every invocation, so read
    // it right after the extend before any further contract call.
    let events_after_extend = env.events().all().events().len();

    let stored = client.get_attestation(&0).unwrap();
    assert_eq!(stored.expires_at, Some(NOW + 5_000));
    // Both the expiry-extended event and the audit-logged event are emitted.
    assert!(events_after_extend >= 2);
}

#[test]
fn extension_writes_audit_entry_and_event() {
    let env = make_env();
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let (_, client) = setup_attestation(&env, &issuer, &subject, 0, Some(NOW + 1_000));

    client.extend_attestation_expiry(&issuer, &0, &(NOW + 5_000));
    // SDK 26 clears the event buffer at the start of every invocation, so read
    // it right after the extend before any further contract call.
    let events_after_extend = env.events().all().events().len();

    // First audit entry written on a fresh contract has log_id 0.
    let audit = client.get_audit_log(&0);
    assert_eq!(audit.log_id, 0);
    assert_eq!(audit.actor, issuer);
    assert_eq!(audit.session_id, 0);
    assert_eq!(
        audit.operation.operation_type,
        String::from_str(&env, "extend_expiry")
    );
    assert_eq!(audit.operation.status, String::from_str(&env, "success"));
    assert_eq!(
        audit.operation.result_summary,
        String::from_str(&env, "attestation_id=0 new_expires_at=1700005000")
    );

    // SDK 26 clears the event buffer at the start of every invocation, so the
    // pre-extend count is stale; assert the extend's own buffer holds both the
    // expiry-extended event and the audit-logged event.
    assert!(events_after_extend >= 2);
}

#[test]
fn extended_expiry_keeps_attestation_listed_until_new_expiry() {
    let env = make_env();
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let (_, client) = setup_attestation(&env, &issuer, &subject, 0, Some(NOW + 1_000));

    client.extend_attestation_expiry(&issuer, &0, &(NOW + 5_000));

    // Past the original expiry but before the new one: still listed.
    env.ledger().with_mut(|l| l.timestamp = NOW + 3_000);
    let listed = client.list_attestations(&subject, &0, &10);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed.get(0).unwrap().id, 0);

    // Past the new expiry: no longer listed.
    env.ledger().with_mut(|l| l.timestamp = NOW + 6_000);
    assert_eq!(client.list_attestations(&subject, &0, &10).len(), 0);
}

#[test]
fn non_issuer_cannot_extend_expiry() {
    let env = make_env();
    let issuer = Address::generate(&env);
    let stranger = Address::generate(&env);
    let subject = Address::generate(&env);
    let (_, client) = setup_attestation(&env, &issuer, &subject, 0, Some(NOW + 1_000));

    assert_eq!(
        client
            .try_extend_attestation_expiry(&stranger, &0, &(NOW + 5_000))
            .unwrap_err()
            .unwrap(),
        ErrorCode::UnauthorizedAttestor.into(),
    );

    // Stored expiry is untouched.
    assert_eq!(
        client.get_attestation(&0).unwrap().expires_at,
        Some(NOW + 1_000)
    );
}

#[test]
fn new_expiry_must_be_later_than_current() {
    let env = make_env();
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let (_, client) = setup_attestation(&env, &issuer, &subject, 0, Some(NOW + 1_000));

    // Equal to the current expiry is rejected.
    assert_eq!(
        client
            .try_extend_attestation_expiry(&issuer, &0, &(NOW + 1_000))
            .unwrap_err()
            .unwrap(),
        ErrorCode::InvalidTimestamp.into(),
    );
    // Earlier than the current expiry is rejected.
    assert_eq!(
        client
            .try_extend_attestation_expiry(&issuer, &0, &(NOW + 500))
            .unwrap_err()
            .unwrap(),
        ErrorCode::InvalidTimestamp.into(),
    );

    assert_eq!(
        client.get_attestation(&0).unwrap().expires_at,
        Some(NOW + 1_000)
    );
}

#[test]
fn attestation_without_expiry_cannot_be_extended() {
    let env = make_env();
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    let (_, client) = setup_attestation(&env, &issuer, &subject, 0, None);

    assert_eq!(
        client
            .try_extend_attestation_expiry(&issuer, &0, &(NOW + 5_000))
            .unwrap_err()
            .unwrap(),
        ErrorCode::InvalidTimestamp.into(),
    );

    // Still has no expiry after the rejected call.
    assert_eq!(client.get_attestation(&0).unwrap().expires_at, None);
}
