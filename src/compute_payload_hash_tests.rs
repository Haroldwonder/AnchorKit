//! Tests for the `compute_payload_hash` contract method and its internal
//! counterpart in `deterministic_hash`.
//!
//! Canonical layout (see `deterministic_hash::compute_payload_hash`):
//! `subject XDR bytes || timestamp (8-byte BE) || data bytes`, hashed with SHA-256.

use soroban_sdk::{testutils::Address as _, xdr::ToXdr, Address, Bytes, BytesN, Env};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::deterministic_hash::compute_payload_hash;

fn setup() -> (Env, AnchorKitContractClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(AnchorKitContract, (admin,));
    let client = AnchorKitContractClient::new(&env, &contract_id);
    (env, client)
}

/// The public contract method must produce exactly the same hash as the
/// internal module function for the same inputs.
#[test]
fn test_compute_payload_hash_public_matches_internal() {
    let (env, client) = setup();
    let subject = Address::generate(&env);
    let data = Bytes::from_slice(&env, b"kyc_approved");
    let ts: u64 = 1_700_000_000;

    let internal = compute_payload_hash(&env, &subject, ts, &data);
    let public = client.compute_payload_hash_public(&subject, &ts, &data);

    assert_eq!(public, internal);
}

/// Backward compatibility: the public method must keep the canonical encoding
/// `sha256(subject_xdr || ts_be_u64 || data)`. Any change to field order,
/// width, or endianness would silently break previously issued attestations.
#[test]
fn test_compute_payload_hash_public_backward_compat() {
    let (env, client) = setup();
    let subject = Address::generate(&env);
    let data = Bytes::from_slice(&env, b"payment_confirmed");
    let ts: u64 = 1_700_000_123;

    let mut manual = Bytes::new(&env);
    manual.append(&subject.clone().to_xdr(&env));
    manual.append(&Bytes::from_slice(&env, &ts.to_be_bytes()));
    manual.append(&data);
    let expected: BytesN<32> = env.crypto().sha256(&manual).into();

    let public = client.compute_payload_hash_public(&subject, &ts, &data);

    assert_eq!(public, expected);
}

/// Same inputs always yield the same hash, across repeated calls and across
/// independent client handles bound to the same contract.
#[test]
fn test_deterministic_same_inputs() {
    let (env, client) = setup();
    let other_client = AnchorKitContractClient::new(&env, &client.address);
    let subject = Address::generate(&env);
    let data = Bytes::from_slice(&env, b"kyc_approved");
    let ts: u64 = 1_700_000_000;

    let h1 = client.compute_payload_hash_public(&subject, &ts, &data);
    let h2 = client.compute_payload_hash_public(&subject, &ts, &data);
    let h3 = other_client.compute_payload_hash_public(&subject, &ts, &data);

    assert_eq!(h1, h2);
    assert_eq!(h1, h3);
    assert_eq!(h1.len(), 32);
}
