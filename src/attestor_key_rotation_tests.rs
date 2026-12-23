use super::*;
use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::storage::StorageKey;
use ed25519_dalek::{Signer, SigningKey};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger, LedgerInfo},
    Address, Bytes, Env,
};

const NOW: u64 = 1_700_000_000;

/// Deploys and initialises the contract, fixing the ledger clock at `NOW`.
///
/// Every helper below needs the returned contract id: storage reads and writes
/// and the attestation helpers only work inside `env.as_contract`.
fn deploy(env: &Env) -> Address {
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
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);
    contract_id
}

fn register_attestor(env: &Env, contract_id: &Address, attestor: &Address) {
    env.as_contract(contract_id, || {
        env.storage()
            .persistent()
            .set(&StorageKey::Attestor(attestor.clone()), &true);
    });
}

fn register_key(env: &Env, contract_id: &Address, attestor: &Address, key: &[u8; 32]) -> Bytes {
    let bytes = Bytes::from_array(env, key);
    let keys = soroban_sdk::vec![env, bytes.clone()];
    env.as_contract(contract_id, || {
        env.storage()
            .persistent()
            .set(&StorageKey::AttestationKey(attestor.clone()), &keys);
    });
    bytes
}

fn signature(
    env: &Env,
    contract_id: &Address,
    key: &SigningKey,
    issuer: &Address,
    subject: &Address,
    timestamp: u64,
    payload: &Bytes,
) -> Bytes {
    // The digest binds the contract address, so it must be built in context.
    let digest = env.as_contract(contract_id, || {
        crate::contract::attestation_signing_digest(env, issuer, subject, timestamp, payload)
    });
    let sig = key.sign(&digest);
    Bytes::from_slice(env, &sig.to_bytes())
}

#[test]
fn rotation_accepts_old_and_new_keys_during_overlap() {
    let env = Env::default();
    let contract_id = deploy(&env);
    let attestor = Address::generate(&env);
    register_attestor(&env, &contract_id, &attestor);
    let old_signer = SigningKey::from_bytes(&[7u8; 32]);
    let new_signer = SigningKey::from_bytes(&[8u8; 32]);
    let old_key = register_key(
        &env,
        &contract_id,
        &attestor,
        &old_signer.verifying_key().to_bytes(),
    );
    let new_key = Bytes::from_array(&env, &new_signer.verifying_key().to_bytes());

    env.as_contract(&contract_id, || {
        AnchorKitContract::rotate_attestation_key(env.clone(), attestor.clone(), new_key, 60);
    });

    let subject = Address::generate(&env);
    let payload = Bytes::from_array(&env, &[42u8; 32]);
    let old_sig = signature(
        &env,
        &contract_id,
        &old_signer,
        &attestor,
        &subject,
        NOW,
        &payload,
    );
    let new_sig = signature(
        &env,
        &contract_id,
        &new_signer,
        &attestor,
        &subject,
        NOW,
        &payload,
    );
    env.as_contract(&contract_id, || {
        AnchorKitContract::verify_attestation_signature(
            &env, &attestor, &subject, NOW, &payload, &old_sig,
        );
        AnchorKitContract::verify_attestation_signature(
            &env, &attestor, &subject, NOW, &payload, &new_sig,
        );
    });
    let keys: Vec<Bytes> = env.as_contract(&contract_id, || {
        AnchorKitContract::get_attestation_keys(env.clone(), attestor.clone())
    });
    assert_eq!(keys.len(), 2);
    assert_eq!(keys.get(0).unwrap(), old_key);
}

#[test]
#[should_panic(expected = "Error(Contract, #4)")]
fn old_key_rejected_when_overlap_expires() {
    let env = Env::default();
    let contract_id = deploy(&env);
    let attestor = Address::generate(&env);
    register_attestor(&env, &contract_id, &attestor);
    let old_signer = SigningKey::from_bytes(&[7u8; 32]);
    register_key(
        &env,
        &contract_id,
        &attestor,
        &old_signer.verifying_key().to_bytes(),
    );

    let new_signer = SigningKey::from_bytes(&[9u8; 32]);
    env.as_contract(&contract_id, || {
        AnchorKitContract::rotate_attestation_key(
            env.clone(),
            attestor.clone(),
            Bytes::from_array(&env, &new_signer.verifying_key().to_bytes()),
            30,
        );
    });
    env.ledger().set(LedgerInfo {
        timestamp: NOW + 31,
        ..env.ledger().get()
    });

    let subject = Address::generate(&env);
    let payload = Bytes::from_array(&env, &[42u8; 32]);
    let new_sig = signature(
        &env,
        &contract_id,
        &new_signer,
        &attestor,
        &subject,
        NOW,
        &payload,
    );
    let old_sig = signature(
        &env,
        &contract_id,
        &old_signer,
        &attestor,
        &subject,
        NOW,
        &payload,
    );
    // New key remains valid after the overlap; only the old key must fail.
    env.as_contract(&contract_id, || {
        AnchorKitContract::verify_attestation_signature(
            &env, &attestor, &subject, NOW, &payload, &new_sig,
        );
        AnchorKitContract::verify_attestation_signature(
            &env, &attestor, &subject, NOW, &payload, &old_sig,
        );
    });
}

#[test]
#[should_panic(expected = "Error(Contract, #3)")]
fn rotation_requires_registered_attestor() {
    let env = Env::default();
    let contract_id = deploy(&env);
    let other = Address::generate(&env);
    env.as_contract(&contract_id, || {
        AnchorKitContract::rotate_attestation_key(
            env.clone(),
            other,
            Bytes::from_array(&env, &[9u8; 32]),
            10,
        );
    });
}

#[test]
fn rotation_emits_event() {
    let env = Env::default();
    let contract_id = deploy(&env);
    let attestor = Address::generate(&env);
    register_attestor(&env, &contract_id, &attestor);
    let old_signer = SigningKey::from_bytes(&[7u8; 32]);
    let old_key = register_key(
        &env,
        &contract_id,
        &attestor,
        &old_signer.verifying_key().to_bytes(),
    );
    let new_key = Bytes::from_array(&env, &[8u8; 32]);

    let keys: Vec<Bytes> = env.as_contract(&contract_id, || {
        AnchorKitContract::get_attestation_keys(env.clone(), attestor.clone())
    });
    assert_eq!(keys.get(0).unwrap(), old_key);

    env.as_contract(&contract_id, || {
        AnchorKitContract::rotate_attestation_key(env.clone(), attestor, new_key, 45);
    });

    assert!(!env.events().all().events().is_empty());
}
