#![cfg(test)]

use crate::contract::{AnchorKitContract, AnchorKitContractClient, MAX_ATTESTORS};
use crate::rate_limiter::RateLimitConfig;
use crate::types::ContractConfig;
use soroban_sdk::{testutils::Address as _, Address, Env};

/// Helper to create a test environment with an initialized contract.
/// Audit log max size is fixed at 100 by `initialize`.
fn setup_test_env() -> (Env, AnchorKitContractClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, AnchorKitContract);
    let client = AnchorKitContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    client.initialize(&admin, &100_u64, &None, &None);
    (env, client, admin)
}

#[test]
fn get_config_returns_defaults() {
    let (_env, client, _admin) = setup_test_env();

    let config: ContractConfig = client.get_config();

    assert_eq!(config.max_page_size, 50);
    assert_eq!(config.replay_window_seconds, 300);
    assert_eq!(config.clock_skew_seconds, 60);
    assert_eq!(config.health_failure_threshold, 0);
    assert_eq!(
        config.rate_limit_config,
        RateLimitConfig {
            max_submissions: 10,
            window_length: 100,
            burst: 0,
        }
    );
    assert_eq!(config.audit_log_max_size, 100);
    assert_eq!(config.attestor_cap, MAX_ATTESTORS);
    assert!(!config.paused);
}

#[test]
fn get_config_reflects_admin_settings() {
    let (_env, client, _admin) = setup_test_env();

    client.set_max_page_size(&25_u32);
    client.set_replay_window_seconds(&600_u64);
    client.set_clock_skew_seconds(&120_u64);
    client.set_health_failure_threshold(&3_u32);
    client.pause_contract();

    let config = client.get_config();

    assert_eq!(config.max_page_size, 25);
    assert_eq!(config.replay_window_seconds, 600);
    assert_eq!(config.clock_skew_seconds, 120);
    assert_eq!(config.health_failure_threshold, 3);
    assert!(config.paused);
    // Settings that were not changed keep their defaults.
    assert_eq!(config.audit_log_max_size, 100);
    assert_eq!(config.attestor_cap, MAX_ATTESTORS);
}
