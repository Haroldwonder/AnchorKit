#![cfg(test)]

use crate::contract::{AnchorKitContract, AnchorKitContractClient, CONTRACT_VERSION};
use soroban_sdk::{testutils::Address as _, Address, Env, String};

/// Helper to create a test environment with a deployed, uninitialized contract.
fn setup_test_env() -> (Env, AnchorKitContractClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, AnchorKitContract);
    let client = AnchorKitContractClient::new(&env, &contract_id);
    (env, client)
}

#[test]
fn health_reports_defaults_before_initialization() {
    let (env, client) = setup_test_env();

    let health = client.health();

    assert!(!health.initialized);
    assert!(!health.paused);
    assert_eq!(health.admin, None);
    assert_eq!(health.attestor_count, 0);
    assert_eq!(health.attestation_counter, 0);
    assert_eq!(health.session_counter, 0);
    assert_eq!(health.contract_version, String::from_str(&env, CONTRACT_VERSION));
}

#[test]
fn health_reports_current_state_and_counters() {
    let (env, client) = setup_test_env();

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

    // Nothing has touched attestations or attestors, and no admin has been set,
    // so those fields keep their defaults.
    assert_eq!(health.attestation_counter, 0);
    assert_eq!(health.attestor_count, 0);
    assert!(!health.initialized);
    assert_eq!(health.admin, None);
    assert!(!health.paused);
    assert_eq!(health.contract_version, String::from_str(&env, CONTRACT_VERSION));
}
