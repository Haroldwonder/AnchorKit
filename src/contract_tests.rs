#![cfg(test)]

// Admin-lifecycle and initialization tests for `AnchorKitContract`.
//
// The contract has no constructor in this revision, so the admin is seeded
// directly into instance storage (the same key `get_admin` reads) before
// `initialize` is exercised.

use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::errors::ErrorCode;
use crate::storage::key_admin;

fn make_env() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env
}

/// Registers the contract and seeds `admin` as its stored admin.
fn deploy_with_admin<'a>(env: &'a Env, admin: &Address) -> (AnchorKitContractClient<'a>, Address) {
    let contract_id = env.register_contract(None, AnchorKitContract);
    env.as_contract(&contract_id, || {
        env.storage().instance().set(&key_admin(env), admin);
    });
    let client = AnchorKitContractClient::new(env, &contract_id);
    (client, contract_id)
}

fn setup<'a>(env: &'a Env) -> (AnchorKitContractClient<'a>, Address) {
    let admin = Address::generate(env);
    let (client, _) = deploy_with_admin(env, &admin);
    (client, admin)
}

#[test]
fn test_initialize_first_call_succeeds() {
    let env = make_env();
    let (client, _admin) = setup(&env);

    assert!(!client.is_initialized());
    assert_eq!(client.try_initialize(&100_u64, &None, &None), Ok(Ok(())));
    assert!(client.is_initialized());
}

#[test]
fn test_initialize_second_call_returns_already_initialized() {
    let env = make_env();
    let (client, _admin) = setup(&env);

    client.initialize(&100_u64, &None, &None);

    assert_eq!(
        client.try_initialize(&100_u64, &None, &None),
        Err(Ok(ErrorCode::AlreadyInitialized))
    );
}

#[test]
fn test_initialize_different_admin_fails() {
    // Without mocked auth, `initialize` cannot satisfy the stored admin's
    // `require_auth`, so a caller that is not that admin must be rejected
    // and leave the contract uninitialized.
    let env = Env::default();
    let (client, _admin) = setup(&env);

    assert!(client.try_initialize(&100_u64, &None, &None).is_err());
    assert!(!client.is_initialized());
}

#[test]
fn test_admin_transfer_full_flow() {
    let env = make_env();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);
    client.accept_admin();

    assert_eq!(client.get_admin(), new_admin);
    assert_ne!(client.get_admin(), admin);
}

#[test]
fn test_pending_admin_already_exists() {
    let env = make_env();
    let (client, admin) = setup(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);

    client.propose_admin(&first);

    assert_eq!(
        client.try_propose_admin(&second),
        Err(Ok(ErrorCode::PendingAdminAlreadyExists))
    );
    // The original proposal is still the one that can be accepted.
    client.accept_admin();
    assert_eq!(client.get_admin(), first);
    assert_ne!(client.get_admin(), admin);
}

#[test]
fn test_accept_admin_with_no_pending() {
    let env = make_env();
    let (client, admin) = setup(&env);

    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(ErrorCode::NoPendingAdmin))
    );
    assert_eq!(client.get_admin(), admin);
}

#[test]
fn test_admin_unchanged_after_propose_before_accept() {
    let env = make_env();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);

    assert_eq!(client.get_admin(), admin);
}

#[test]
fn test_accept_no_pending() {
    // After a completed transfer the pending slot is cleared, so a second
    // accept has nothing to consume.
    let env = make_env();
    let (client, _admin) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);
    client.accept_admin();

    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(ErrorCode::NoPendingAdmin))
    );
    assert_eq!(client.get_admin(), new_admin);
}
