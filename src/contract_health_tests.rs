use crate::contract::{AnchorKitContract, AnchorKitContractClient, CONTRACT_VERSION};
use soroban_sdk::{testutils::Address as _, Address, Env, String};

/// Helper to create a test environment with a deployed contract.
///
/// The constructor writes the admin at deploy time, but `initialize` has not
/// run yet, so `health().initialized` is still `false`.
fn setup_test_env() -> (Env, AnchorKitContractClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(&env, &contract_id);
    (env, client, admin)
}

#[test]
fn health_reports_defaults_before_initialization() {
    let (env, client, admin) = setup_test_env();

    let health = client.health();

    // The constructor stored the admin, but `initialize` hasn't run.
    assert!(!health.initialized);
    assert!(!health.paused);
    assert_eq!(health.admin, Some(admin));
    assert_eq!(health.attestor_count, 0);
    assert_eq!(health.attestation_counter, 0);
    assert_eq!(health.session_counter, 0);
    assert_eq!(
        health.contract_version,
        String::from_str(&env, CONTRACT_VERSION)
    );
}

#[test]
fn health_reports_current_state_and_counters() {
    let (env, client, _admin) = setup_test_env();

    let initiator = Address::generate(&env);
    let other = Address::generate(&env);

    // Sessions are not admin-gated, so creating them advances the session counter
    // that `health()` reports.
    assert_eq!(client.health().session_counter, 0);
    client.create_session(&initiator);
    assert_eq!(client.health().session_counter, 1);
    client.create_session(&other);

    let health = client.health();
    assert_eq!(health.session_counter, 2);

    // Nothing has touched attestations or attestors, and `initialize` hasn't
    // run, so those fields keep their defaults.
    assert_eq!(health.attestation_counter, 0);
    assert_eq!(health.attestor_count, 0);
    assert!(!health.initialized);
    assert!(!health.paused);
    assert_eq!(
        health.contract_version,
        String::from_str(&env, CONTRACT_VERSION)
    );
}
