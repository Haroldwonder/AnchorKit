// Tests for the attestor credential storage functions on `AnchorKitContract`
// (`set_credential_policy`, `store_encrypted_credential`, `rotate_credential`).
//
// The constructor writes the admin key at deploy time. Every credential write
// goes through `require_admin`, which returns `NotInitialized` while the admin
// key is absent, so the "before init" cases remove it after deploying.

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::storage::{key_admin, StorageKey};
use crate::types::StoredCredential;
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Env, String,
};

const NOW: u64 = 1_700_000_000;
const START_SEQUENCE: u32 = 100;
const MIN_PERSISTENT_ENTRY_TTL: u32 = 4096;

fn set_ledger(env: &Env, timestamp: u64, sequence_number: u32) {
    env.ledger().set(LedgerInfo {
        timestamp,
        protocol_version: 26,
        sequence_number,
        network_id: Default::default(),
        base_reserve: 100,
        min_persistent_entry_ttl: MIN_PERSISTENT_ENTRY_TTL,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6_312_000,
    });
}

/// Deploy the contract and drop the admin key, reproducing a contract whose
/// initialization never completed.
fn deploy_uninitialized(env: &Env) -> (Address, AnchorKitContractClient<'_>) {
    env.mock_all_auths();
    set_ledger(env, NOW, START_SEQUENCE);
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    env.as_contract(&contract_id, || {
        env.storage().instance().remove(&key_admin(env));
    });
    let client = AnchorKitContractClient::new(env, &contract_id);
    (contract_id, client)
}

/// Deploy the contract; the constructor already stored the admin, so
/// credential writes are authorized.
fn deploy_initialized(env: &Env) -> (Address, AnchorKitContractClient<'_>, Address) {
    env.mock_all_auths();
    set_ledger(env, NOW, START_SEQUENCE);
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    (contract_id, client, admin)
}

#[test]
#[should_panic(expected = "Error(Contract, #26)")]
fn credential_functions_fail_with_not_initialized_before_init() {
    let env = Env::default();
    let (_contract_id, client) = deploy_uninitialized(&env);
    let attestor = Address::generate(&env);

    client.set_credential_policy(&attestor, &86_400_u64, &true);
}

#[test]
#[should_panic(expected = "Error(Contract, #26)")]
fn store_encrypted_credential_fails_with_not_initialized_before_init() {
    let env = Env::default();
    let (_contract_id, client) = deploy_uninitialized(&env);
    let attestor = Address::generate(&env);

    client.store_encrypted_credential(
        &attestor,
        &symbol_short!("KYC"),
        &String::from_str(&env, "ciphertext"),
        &0_u64,
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #26)")]
fn rotate_credential_fails_with_not_initialized_before_init() {
    let env = Env::default();
    let (_contract_id, client) = deploy_uninitialized(&env);
    let attestor = Address::generate(&env);

    client.rotate_credential(
        &attestor,
        &symbol_short!("KYC"),
        &String::from_str(&env, "ciphertext"),
        &0_u64,
    );
}

#[test]
fn credential_entries_survive_past_minimum_persistent_ttl() {
    let env = Env::default();
    let (contract_id, client, _admin) = deploy_initialized(&env);
    let attestor = Address::generate(&env);

    // `rotate_credential` extends the entry's persistent TTL to PERSISTENT_TTL.
    client.rotate_credential(
        &attestor,
        &symbol_short!("KYC"),
        &String::from_str(&env, "ciphertext"),
        &0_u64,
    );

    // Advance past the minimum persistent entry TTL.
    set_ledger(
        &env,
        NOW + u64::from(MIN_PERSISTENT_ENTRY_TTL) + 1,
        START_SEQUENCE + MIN_PERSISTENT_ENTRY_TTL + 1,
    );

    let stored: Option<StoredCredential> = env.as_contract(&contract_id, || {
        env.storage()
            .persistent()
            .get(&StorageKey::StoredCredential(attestor.clone()))
    });
    let stored = stored.expect("credential should survive past the minimum persistent TTL");
    assert_eq!(stored.attestor, attestor);
    assert_eq!(stored.credential_type, symbol_short!("KYC"));
    assert_eq!(stored.expires_at, 0);
}
