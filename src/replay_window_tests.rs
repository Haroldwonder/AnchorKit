use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env,
};
use ed25519_dalek::SigningKey;

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::errors::ErrorCode;
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};

const NOW: u64 = 1_700_000_000;

/// Deploy and initialise the contract with the given replay window and register
/// an attestor. Returns the env, the contract address, the attestor's signing
/// key, and the issuer and subject addresses used for submissions.
fn setup(replay_window_seconds: u64) -> (Env, Address, SigningKey, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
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

    let contract_id = env.register_contract(None, AnchorKitContract);
    let client = AnchorKitContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let subject = Address::generate(&env);
    client.initialize(&admin, &100_u64, &Some(replay_window_seconds), &None);

    let secret_bytes: [u8; 32] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
        17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32,
    ];
    let keypair = SigningKey::from_bytes(&secret_bytes);
    register_attestor_with_sep10(&env, &client, &issuer, &issuer, &keypair);

    (env, contract_id, keypair, issuer, subject)
}

/// A 32-byte payload hash whose first byte is `tag`, so each submission in a
/// test uses a distinct hash and never trips the replay-attack check.
fn payload_hash(env: &Env, tag: u8) -> Bytes {
    let mut data = [0u8; 32];
    data[0] = tag;
    Bytes::from_slice(env, &data)
}

#[test]
fn custom_window_accepts_timestamp_within_custom_range() {
    let window = 600u64;
    let (env, contract_id, keypair, issuer, subject) = setup(window);
    let client = AnchorKitContractClient::new(&env, &contract_id);

    // Inside the window, and exactly on the lower boundary `now - window`.
    let timestamps = [NOW - 100, NOW - window];
    for (i, &ts) in timestamps.iter().enumerate() {
        let hash = payload_hash(&env, i as u8 + 1);
        let sig = sign_attestation(&env, &keypair, &contract_id, &issuer, &subject, ts, &hash);
        let id = client.submit_attestation(&issuer, &subject, &ts, &hash, &sig);
        assert_eq!(id, i as u64);
    }
}

#[test]
fn custom_window_rejects_timestamp_outside_custom_range() {
    let window = 600u64;
    let (env, contract_id, keypair, issuer, subject) = setup(window);
    let client = AnchorKitContractClient::new(&env, &contract_id);

    // One second older than the lower boundary of the custom window.
    let ts = NOW - window - 1;
    let hash = payload_hash(&env, 1);
    let sig = sign_attestation(&env, &keypair, &contract_id, &issuer, &subject, ts, &hash);

    assert_eq!(
        client.try_submit_attestation(&issuer, &subject, &ts, &hash, &sig).unwrap_err().unwrap(),
        ErrorCode::InvalidTimestamp,
    );
}

#[test]
fn rejects_future_timestamp_within_window() {
    let window = 600u64;
    let (env, contract_id, keypair, issuer, subject) = setup(window);
    let client = AnchorKitContractClient::new(&env, &contract_id);

    // Ahead of the ledger clock, even though it is within the window's span: never accepted.
    let ts = NOW + 1;
    let hash = payload_hash(&env, 1);
    let sig = sign_attestation(&env, &keypair, &contract_id, &issuer, &subject, ts, &hash);

    assert_eq!(
        client.try_submit_attestation(&issuer, &subject, &ts, &hash, &sig).unwrap_err().unwrap(),
        ErrorCode::InvalidTimestamp,
    );
}

#[test]
fn custom_window_zero_only_accepts_exact_timestamp() {
    let (env, contract_id, keypair, issuer, subject) = setup(0);
    let client = AnchorKitContractClient::new(&env, &contract_id);

    // Only the exact ledger timestamp is accepted when the window is zero.
    let hash = payload_hash(&env, 1);
    let sig = sign_attestation(&env, &keypair, &contract_id, &issuer, &subject, NOW, &hash);
    assert_eq!(client.submit_attestation(&issuer, &subject, &NOW, &hash, &sig), 0);

    for (tag, ts) in [(2u8, NOW - 1), (3u8, NOW + 1)] {
        let hash = payload_hash(&env, tag);
        let sig = sign_attestation(&env, &keypair, &contract_id, &issuer, &subject, ts, &hash);
        assert_eq!(
            client.try_submit_attestation(&issuer, &subject, &ts, &hash, &sig).unwrap_err().unwrap(),
            ErrorCode::InvalidTimestamp,
        );
    }
}

#[cfg(feature = "proptest-tests")]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn prop_replay_window_accepts_within_bounds_and_rejects_outside(
            window in 1u64..10_000u64,
            offset in 0u64..10_000u64,
        ) {
            let (env, contract_id, keypair, issuer, subject) = setup(window);
            let client = AnchorKitContractClient::new(&env, &contract_id);
            let ts = NOW - offset;
            let hash = payload_hash(&env, (offset % 250) as u8 + 1);
            let sig = sign_attestation(&env, &keypair, &contract_id, &issuer, &subject, ts, &hash);
            let res = client.try_submit_attestation(&issuer, &subject, &ts, &hash, &sig);
            if offset <= window {
                prop_assert!(res.is_ok());
            } else {
                prop_assert_eq!(res.unwrap_err().unwrap(), ErrorCode::InvalidTimestamp);
            }
        }
    }
}
