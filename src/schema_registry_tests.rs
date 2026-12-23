use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, Bytes, Env, String, Symbol, Vec,
};

use ed25519_dalek::SigningKey;

use crate::contract::{AnchorKitContract, AnchorKitContractClient, AttestationInput};
use crate::sep10_test_util::{register_attestor_with_sep10, sign_attestation};

fn make_env() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set(LedgerInfo {
        timestamp: 1_700_000_000,
        protocol_version: 26,
        sequence_number: 100,
        network_id: Default::default(),
        base_reserve: 100,
        min_persistent_entry_ttl: 4096,
        min_temp_entry_ttl: 16,
        max_entry_ttl: 6_312_000,
    });
    env
}

/// Deploy and initialize the contract, then register an attestor (issuer)
/// with a deterministic SEP-10 signing key.
fn setup(env: &Env) -> (AnchorKitContractClient<'_>, Address, Address, SigningKey) {
    let admin = Address::generate(env);
    let contract_id = env.register(AnchorKitContract, (admin.clone(),));
    let client = AnchorKitContractClient::new(env, &contract_id);

    client.initialize(&100_u64, &None, &None);

    let secret_bytes: [u8; 32] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32,
    ];
    let keypair = SigningKey::from_bytes(&secret_bytes);
    let issuer = Address::generate(env);
    register_attestor_with_sep10(env, &client, &issuer, &issuer, &keypair);

    (client, admin, issuer, keypair)
}

fn payload_hash(env: &Env, nonce: u8) -> Bytes {
    let mut data = [0u8; 32];
    data[0] = nonce;
    Bytes::from_slice(env, &data)
}

fn schema_id(env: &Env) -> Symbol {
    Symbol::new(env, "kyc_v1")
}

fn register_default_schema(env: &Env, client: &AnchorKitContractClient<'_>) -> Symbol {
    let id = schema_id(env);
    client.register_attestation_schema(
        &id,
        &String::from_str(env, "KYC Result"),
        &String::from_str(env, "1.0.0"),
        &String::from_str(env, "https://example.com/schemas/kyc/1.0.0.json"),
    );
    id
}

fn submit_with_schema(
    env: &Env,
    client: &AnchorKitContractClient<'_>,
    issuer: &Address,
    keypair: &SigningKey,
    nonce: u8,
    schema: Option<Symbol>,
) -> u64 {
    let subject = Address::generate(env);
    let timestamp = env.ledger().timestamp();
    let hash = payload_hash(env, nonce);
    let signature = sign_attestation(
        env,
        keypair,
        &client.address,
        issuer,
        &subject,
        timestamp,
        &hash,
    );

    client.submit_attestation_with_schema(issuer, &subject, &timestamp, &hash, &signature, &schema)
}

#[test]
fn admin_can_register_read_and_remove_a_schema() {
    let env = make_env();
    let (client, _admin, _issuer, _keypair) = setup(&env);
    let id = schema_id(&env);

    assert!(client.get_attestation_schema(&id).is_none());

    client.register_attestation_schema(
        &id,
        &String::from_str(&env, "KYC Result"),
        &String::from_str(&env, "1.0.0"),
        &String::from_str(&env, "https://example.com/schemas/kyc/1.0.0.json"),
    );

    let stored = client
        .get_attestation_schema(&id)
        .expect("schema should be registered");
    assert_eq!(stored.name, String::from_str(&env, "KYC Result"));
    assert_eq!(stored.version, String::from_str(&env, "1.0.0"));
    assert_eq!(
        stored.uri,
        String::from_str(&env, "https://example.com/schemas/kyc/1.0.0.json")
    );

    client.remove_attestation_schema(&id);
    assert!(client.get_attestation_schema(&id).is_none());
}

#[test]
fn schema_registration_rejects_invalid_metadata() {
    let env = make_env();
    let (client, _admin, _issuer, _keypair) = setup(&env);

    // An empty name is not valid metadata.
    let result = client.try_register_attestation_schema(
        &schema_id(&env),
        &String::from_str(&env, ""),
        &String::from_str(&env, "1.0.0"),
        &String::from_str(&env, "https://example.com/schemas/kyc/1.0.0.json"),
    );
    assert_eq!(
        result.unwrap_err().unwrap(),
        crate::errors::ErrorCode::ValidationError.into()
    );
}

#[test]
fn schema_registration_rejects_overlong_metadata() {
    let env = make_env();
    let (client, _admin, _issuer, _keypair) = setup(&env);

    // MAX_SCHEMA_NAME_LEN is 128; 129 characters must be rejected.
    let too_long = "a".repeat(129);
    let result = client.try_register_attestation_schema(
        &schema_id(&env),
        &String::from_str(&env, &too_long),
        &String::from_str(&env, "1.0.0"),
        &String::from_str(&env, "https://example.com/schemas/kyc/1.0.0.json"),
    );
    assert_eq!(
        result.unwrap_err().unwrap(),
        crate::errors::ErrorCode::ValidationError.into()
    );
}

#[test]
fn plain_submission_stores_registered_schema_id() {
    let env = make_env();
    let (client, _admin, issuer, keypair) = setup(&env);
    let id = register_default_schema(&env, &client);

    let attestation_id = submit_with_schema(&env, &client, &issuer, &keypair, 1, Some(id.clone()));

    let attestation = client
        .get_attestation(&attestation_id)
        .expect("attestation should be stored");
    assert_eq!(attestation.schema_id, Some(id));
}

#[test]
fn legacy_submission_has_no_schema_id() {
    let env = make_env();
    let (client, _admin, issuer, keypair) = setup(&env);
    register_default_schema(&env, &client);

    let subject = Address::generate(&env);
    let timestamp = env.ledger().timestamp();
    let hash = payload_hash(&env, 2);
    let signature = sign_attestation(
        &env,
        &keypair,
        &client.address,
        &issuer,
        &subject,
        timestamp,
        &hash,
    );

    let attestation_id =
        client.submit_attestation(&issuer, &subject, &timestamp, &hash, &signature);

    let attestation = client
        .get_attestation(&attestation_id)
        .expect("attestation should be stored");
    assert_eq!(attestation.schema_id, None);
}

#[test]
fn submission_with_unregistered_schema_is_rejected() {
    let env = make_env();
    let (client, _admin, issuer, keypair) = setup(&env);

    // Nothing has been registered under this ID.
    let subject = Address::generate(&env);
    let timestamp = env.ledger().timestamp();
    let hash = payload_hash(&env, 3);
    let signature = sign_attestation(
        &env,
        &keypair,
        &client.address,
        &issuer,
        &subject,
        timestamp,
        &hash,
    );
    let result = client.try_submit_attestation_with_schema(
        &issuer,
        &subject,
        &timestamp,
        &hash,
        &signature,
        &Some(schema_id(&env)),
    );
    assert_eq!(
        result.unwrap_err().unwrap(),
        crate::errors::ErrorCode::SchemaNotFound.into()
    );
}

#[test]
fn removed_schema_cannot_be_used_by_new_submissions() {
    let env = make_env();
    let (client, _admin, issuer, keypair) = setup(&env);
    let id = register_default_schema(&env, &client);

    // Accepted while registered.
    submit_with_schema(&env, &client, &issuer, &keypair, 4, Some(id.clone()));

    client.remove_attestation_schema(&id);

    // A new submission referencing the removed schema must fail.
    let subject = Address::generate(&env);
    let timestamp = env.ledger().timestamp();
    let hash = payload_hash(&env, 5);
    let signature = sign_attestation(
        &env,
        &keypair,
        &client.address,
        &issuer,
        &subject,
        timestamp,
        &hash,
    );
    let result = client.try_submit_attestation_with_schema(
        &issuer,
        &subject,
        &timestamp,
        &hash,
        &signature,
        &Some(id),
    );
    assert_eq!(
        result.unwrap_err().unwrap(),
        crate::errors::ErrorCode::SchemaNotFound.into()
    );
}

#[test]
fn batch_submission_stores_schema_id() {
    let env = make_env();
    let (client, _admin, issuer, keypair) = setup(&env);
    let id = register_default_schema(&env, &client);

    let timestamp = env.ledger().timestamp();
    let mut inputs: Vec<AttestationInput> = Vec::new(&env);
    for nonce in 10u8..12 {
        let subject = Address::generate(&env);
        let hash = payload_hash(&env, nonce);
        let signature = sign_attestation(
            &env,
            &keypair,
            &client.address,
            &issuer,
            &subject,
            timestamp,
            &hash,
        );
        inputs.push_back(AttestationInput {
            subject,
            timestamp,
            payload_hash: hash,
            signature,
            schema_id: Some(id.clone()),
        });
    }

    let ids = client.submit_attestation_batch(&issuer, &inputs);
    assert_eq!(ids.len(), 2);

    for attestation_id in ids.iter() {
        let attestation = client
            .get_attestation(&attestation_id)
            .expect("batch attestation should be stored");
        assert_eq!(attestation.schema_id, Some(id.clone()));
    }
}
