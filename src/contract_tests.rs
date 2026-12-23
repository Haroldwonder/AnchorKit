// Admin-lifecycle and initialization tests for `AnchorKitContract`.
//
// The constructor writes the admin at deploy time (and requires its auth), so
// every deployment here goes through `env.register(AnchorKitContract, (admin,))`.

use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::errors::ErrorCode;

fn make_env() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env
}

/// Registers the contract with `admin` as the constructor-provided admin.
fn deploy_with_admin<'a>(env: &'a Env, admin: &Address) -> (AnchorKitContractClient<'a>, Address) {
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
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

    // The constructor stored the admin, but `initialize` has not run yet.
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
    use soroban_sdk::{
        testutils::{MockAuth, MockAuthInvoke},
        IntoVal,
    };

    // Deploy normally so the constructor stores `admin` as the real admin.
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let (client, contract_id) = deploy_with_admin(&env, &admin);

    // Then authorize only a different address for the `initialize` call. The
    // constructor-stored admin's `require_auth` cannot be satisfied, so the
    // call must be rejected.
    let attacker = Address::generate(&env);
    let invoke = MockAuthInvoke {
        contract: &contract_id,
        fn_name: "initialize",
        args: (100_u64, None::<u64>, None::<u64>).into_val(&env),
        sub_invokes: &[],
    };
    env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &invoke,
    }]);

    // A rejected call writes nothing, so `is_initialized()` stays false.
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
        Err(Ok(ErrorCode::PendingAdminAlreadyExists.into()))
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
        Err(Ok(ErrorCode::NoPendingAdmin.into()))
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
        Err(Ok(ErrorCode::NoPendingAdmin.into()))
    );
    assert_eq!(client.get_admin(), new_admin);
}
