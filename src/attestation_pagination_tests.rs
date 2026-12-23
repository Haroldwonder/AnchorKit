use ed25519_dalek::SigningKey;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Bytes, Env,
};

use crate::contract::{AnchorKitContract, AnchorKitContractClient};
use crate::errors::ErrorCode;
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};
use crate::storage::key_counter;

const DEFAULT_MAX_PAGE_SIZE: u32 = 50;

/// Deploy and initialise the contract, then register a signing issuer.
/// Returns the contract address, the client, the issuer's key and the issuer.
fn setup(env: &Env) -> (Address, AnchorKitContractClient<'_>, SigningKey, Address) {
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);
    client.initialize(&100_u64, &None, &None);

    let keypair = SigningKey::from_bytes(&[9u8; 32]);
    let issuer = Address::generate(env);
    register_attestor_with_sep10(env, &client, &issuer, &issuer, &keypair);

    (contract_id, client, keypair, issuer)
}

/// Submit a signed attestation for `subject`. `nonce` makes each payload hash
/// unique, since replayed hashes are rejected.
fn submit(
    env: &Env,
    client: &AnchorKitContractClient,
    contract_id: &Address,
    issuer: &Address,
    keypair: &SigningKey,
    subject: &Address,
    nonce: u32,
) -> u64 {
    let timestamp = env.ledger().timestamp();
    let mut hash = [0u8; 32];
    hash[..4].copy_from_slice(&nonce.to_be_bytes());
    let payload_hash = Bytes::from_slice(env, &hash);
    let signature = sign_attestation(
        env,
        keypair,
        contract_id,
        issuer,
        subject,
        timestamp,
        &payload_hash,
    );
    client.submit_attestation(issuer, subject, &timestamp, &payload_hash, &signature)
}

#[test]
fn test_list_attestations_empty() {
    let env = Env::default();
    let (_, client, _, _) = setup(&env);
    let subject = Address::generate(&env);

    assert_eq!(client.list_attestations(&subject, &0_u64, &10_u32).len(), 0);
}

#[test]
fn test_list_attestations_single_subject() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject = Address::generate(&env);

    let id = submit(&env, &client, &contract_id, &issuer, &keypair, &subject, 0);

    let page = client.list_attestations(&subject, &0_u64, &10_u32);
    assert_eq!(page.len(), 1);
    let att = page.get(0).unwrap();
    assert_eq!(att.id, id);
    assert_eq!(att.subject, subject);
    assert_eq!(att.issuer, issuer);
}

#[test]
fn test_list_attestations_pagination() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject = Address::generate(&env);

    let ids: [u64; 5] = core::array::from_fn(|i| {
        submit(
            &env,
            &client,
            &contract_id,
            &issuer,
            &keypair,
            &subject,
            i as u32,
        )
    });

    let first = client.list_attestations(&subject, &0_u64, &2_u32);
    assert_eq!(first.len(), 2);
    assert_eq!(first.get(0).unwrap().id, ids[0]);
    assert_eq!(first.get(1).unwrap().id, ids[1]);

    let second = client.list_attestations(&subject, &2_u64, &2_u32);
    assert_eq!(second.len(), 2);
    assert_eq!(second.get(0).unwrap().id, ids[2]);
    assert_eq!(second.get(1).unwrap().id, ids[3]);

    // Final partial page returns only the remaining entry.
    let last = client.list_attestations(&subject, &4_u64, &2_u32);
    assert_eq!(last.len(), 1);
    assert_eq!(last.get(0).unwrap().id, ids[4]);
}

#[test]
fn test_list_attestations_multiple_subjects() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject_a = Address::generate(&env);
    let subject_b = Address::generate(&env);

    // Interleave submissions so global IDs are not contiguous per subject.
    let a0 = submit(
        &env,
        &client,
        &contract_id,
        &issuer,
        &keypair,
        &subject_a,
        0,
    );
    let b0 = submit(
        &env,
        &client,
        &contract_id,
        &issuer,
        &keypair,
        &subject_b,
        1,
    );
    let a1 = submit(
        &env,
        &client,
        &contract_id,
        &issuer,
        &keypair,
        &subject_a,
        2,
    );

    let page_a = client.list_attestations(&subject_a, &0_u64, &10_u32);
    assert_eq!(page_a.len(), 2);
    assert_eq!(page_a.get(0).unwrap().id, a0);
    assert_eq!(page_a.get(1).unwrap().id, a1);
    assert_eq!(page_a.get(0).unwrap().subject, subject_a);

    let page_b = client.list_attestations(&subject_b, &0_u64, &10_u32);
    assert_eq!(page_b.len(), 1);
    assert_eq!(page_b.get(0).unwrap().id, b0);
    assert_eq!(page_b.get(0).unwrap().subject, subject_b);
}

#[test]
fn test_list_attestations_limit_capping() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject = Address::generate(&env);

    for i in 0..5u32 {
        submit(&env, &client, &contract_id, &issuer, &keypair, &subject, i);
    }

    // A caller-supplied limit above the configured max is capped to the max.
    client.set_max_page_size(&2_u32);
    assert_eq!(client.list_attestations(&subject, &0_u64, &5_u32).len(), 2);

    // A zero limit returns nothing.
    assert_eq!(client.list_attestations(&subject, &0_u64, &0_u32).len(), 0);
}

#[test]
fn test_attestation_id_overflow_returns_limit_reached() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject = Address::generate(&env);

    // Put the ID counter one step below the overflow guard so the next
    // allocation would hit u64::MAX.
    env.as_contract(&contract_id, || {
        env.storage()
            .instance()
            .set(&key_counter(&env), &(u64::MAX - 1));
    });

    let timestamp = env.ledger().timestamp();
    let payload_hash = Bytes::from_slice(&env, &[0xABu8; 32]);
    let signature = sign_attestation(
        &env,
        &keypair,
        &contract_id,
        &issuer,
        &subject,
        timestamp,
        &payload_hash,
    );

    assert_eq!(
        client
            .try_submit_attestation(&issuer, &subject, &timestamp, &payload_hash, &signature)
            .unwrap_err()
            .unwrap(),
        ErrorCode::AttestationLimitReached.into(),
    );
}

#[test]
fn test_list_attestations_offset_out_of_bounds() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject = Address::generate(&env);

    submit(&env, &client, &contract_id, &issuer, &keypair, &subject, 0);
    submit(&env, &client, &contract_id, &issuer, &keypair, &subject, 1);

    // offset == total count and offset beyond total both yield an empty page.
    assert_eq!(client.list_attestations(&subject, &2_u64, &10_u32).len(), 0);
    assert_eq!(
        client.list_attestations(&subject, &100_u64, &10_u32).len(),
        0
    );
}

#[test]
fn test_configurable_max_page_size() {
    let env = Env::default();
    let (contract_id, client, keypair, issuer) = setup(&env);
    let subject = Address::generate(&env);

    assert_eq!(client.get_max_page_size(), DEFAULT_MAX_PAGE_SIZE);

    for i in 0..10u32 {
        submit(&env, &client, &contract_id, &issuer, &keypair, &subject, i);
    }

    // Lowering the max caps every paginated read.
    client.set_max_page_size(&4_u32);
    assert_eq!(client.get_max_page_size(), 4);
    assert_eq!(client.list_attestations(&subject, &0_u64, &50_u32).len(), 4);

    // The upper bound (200) is accepted.
    client.set_max_page_size(&200_u32);
    assert_eq!(client.get_max_page_size(), 200);
    assert_eq!(
        client.list_attestations(&subject, &0_u64, &50_u32).len(),
        10
    );

    // Zero and values above 200 are rejected and leave the setting unchanged.
    assert_eq!(
        client.try_set_max_page_size(&0_u32).unwrap_err().unwrap(),
        ErrorCode::ValidationError.into(),
    );
    assert_eq!(
        client.try_set_max_page_size(&201_u32).unwrap_err().unwrap(),
        ErrorCode::ValidationError.into(),
    );
    assert_eq!(client.get_max_page_size(), 200);
}
