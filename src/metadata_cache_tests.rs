#![cfg(test)]

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::types::AnchorMetadata;
use soroban_sdk::{testutils::{Address as _, Ledger}, Address, Env};

/// Helper to create a test environment with initialized contract
fn setup_test_env() -> (Env, AnchorKitContractClient<'static>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, AnchorKitContract);
    let client = AnchorKitContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let anchor = Address::generate(&env);
    client.initialize(&admin, &100_u64, &None, &None);
    (env, client, admin, anchor)
}

/// Helper to create metadata with specific values
fn create_metadata(
    anchor: &Address,
    reputation: u32,
    uptime: u32,
) -> AnchorMetadata {
    AnchorMetadata {
        anchor: anchor.clone(),
        reputation_score: reputation,
        liquidity_score: 5000,
        uptime_percentage: uptime,
        total_volume: 1_000_000,
        average_settlement_time: 300,
        is_active: true,
        homepage_url: None,
    }
}

#[test]
#[should_panic(expected = "Error(Contract, #49)")]
fn test_cache_not_found() {
    let (_env, client, _admin, anchor) = setup_test_env();

    // Nothing cached for this anchor: lookup must panic with CacheNotFound (49)
    client.get_cached_metadata(&anchor);
}

#[test]
fn test_cache_and_retrieve_metadata() {
    let (_env, client, _admin, anchor) = setup_test_env();

    let metadata = create_metadata(&anchor, 8500, 9500);
    client.cache_metadata(&anchor, &metadata, &3600);

    let retrieved = client.get_cached_metadata(&anchor);
    assert_eq!(retrieved.anchor, anchor);
    assert_eq!(retrieved.reputation_score, 8500);
    assert_eq!(retrieved.liquidity_score, 5000);
    assert_eq!(retrieved.uptime_percentage, 9500);
    assert_eq!(retrieved.total_volume, 1_000_000);
    assert_eq!(retrieved.average_settlement_time, 300);
    assert!(retrieved.is_active);
    assert_eq!(retrieved.homepage_url, None);

    // Age is measured from the ledger timestamp at write time
    assert_eq!(client.get_cache_age_seconds(&anchor), 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #15)")]
fn test_cache_metadata_reputation_score_must_be_at_most_10000() {
    let (_env, client, _admin, anchor) = setup_test_env();

    // 10000 is the inclusive maximum and must be accepted
    let at_max = create_metadata(&anchor, 10000, 5000);
    client.cache_metadata(&anchor, &at_max, &3600);
    assert_eq!(client.get_cached_metadata(&anchor).reputation_score, 10000);

    // 10001 must be rejected with ValidationError (15)
    let over_max = create_metadata(&anchor, 10001, 5000);
    client.cache_metadata(&anchor, &over_max, &3600);
}

#[test]
#[should_panic(expected = "Error(Contract, #15)")]
fn test_cache_metadata_uptime_percentage_must_be_at_most_10000() {
    let (_env, client, _admin, anchor) = setup_test_env();

    // 10000 is the inclusive maximum and must be accepted
    let at_max = create_metadata(&anchor, 5000, 10000);
    client.cache_metadata(&anchor, &at_max, &3600);
    assert_eq!(client.get_cached_metadata(&anchor).uptime_percentage, 10000);

    // 10001 must be rejected with ValidationError (15)
    let over_max = create_metadata(&anchor, 5000, 10001);
    client.cache_metadata(&anchor, &over_max, &3600);
}

#[test]
#[should_panic(expected = "Error(Contract, #48)")]
fn test_cache_expiration() {
    let (env, client, _admin, anchor) = setup_test_env();

    let metadata = create_metadata(&anchor, 8000, 9000);
    client.cache_metadata(&anchor, &metadata, &100);

    // Still valid just before the TTL boundary
    env.ledger().with_mut(|li| {
        li.timestamp += 99;
    });
    assert_eq!(client.get_cached_metadata(&anchor).reputation_score, 8000);

    // At cached_at + ttl the entry is expired: lookup must panic with CacheExpired (48)
    env.ledger().with_mut(|li| {
        li.timestamp += 1;
    });
    client.get_cached_metadata(&anchor);
}

#[test]
fn test_zero_ttl_never_expires() {
    let (env, client, _admin, anchor) = setup_test_env();

    let metadata = create_metadata(&anchor, 7000, 8000);
    client.cache_metadata(&anchor, &metadata, &0);

    // Far past any finite TTL, a zero-TTL entry must still be served
    env.ledger().with_mut(|li| {
        li.timestamp += 10 * 365 * 24 * 3600;
    });
    let retrieved = client.get_cached_metadata(&anchor);
    assert_eq!(retrieved.reputation_score, 7000);
    assert_eq!(retrieved.uptime_percentage, 8000);
}

#[test]
#[should_panic(expected = "Error(Contract, #49)")]
fn test_manual_refresh() {
    let (_env, client, _admin, anchor) = setup_test_env();

    let metadata = create_metadata(&anchor, 9000, 9900);
    client.cache_metadata(&anchor, &metadata, &3600);

    // Manual refresh returns the cached data and evicts the entry
    let refreshed = client.refresh_metadata_cache(&anchor);
    assert_eq!(refreshed.reputation_score, 9000);
    assert_eq!(refreshed.uptime_percentage, 9900);

    // The entry is gone: a subsequent lookup must panic with CacheNotFound (49)
    client.get_cached_metadata(&anchor);
}
