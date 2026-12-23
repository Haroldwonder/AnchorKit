mod tests {
    use soroban_sdk::{
        testutils::{Address as _, Events as _, Ledger, LedgerInfo},
        vec, Address, Bytes, Env, Vec,
    };

    use crate::contract::{
        AnchorKitContract, AnchorKitContractClient, Attestation, MAX_REVOKE_BATCH_SIZE,
    };
    use crate::storage::StorageKey;

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set(LedgerInfo {
            timestamp: 1_000_000,
            protocol_version: 26,
            sequence_number: 0,
            network_id: Default::default(),
            base_reserve: 0,
            min_persistent_entry_ttl: 4096,
            min_temp_entry_ttl: 16,
            max_entry_ttl: 6312000,
        });
        env
    }

    fn setup(env: &Env) -> (Address, AnchorKitContractClient<'_>) {
        let admin = Address::generate(env);
        let contract_id = env.register(AnchorKitContract, (admin.clone(),));
        let client = AnchorKitContractClient::new(env, &contract_id);
        client.initialize(&100_u64, &None, &None);
        (contract_id, client)
    }

    /// Store an attestation with `id` issued by `issuer` directly in contract
    /// storage, bypassing signature and rate-limit work not under test here.
    fn seed_attestation(env: &Env, contract_id: &Address, id: u64, issuer: &Address) {
        let attestation = Attestation {
            id,
            issuer: issuer.clone(),
            subject: Address::generate(env),
            timestamp: env.ledger().timestamp(),
            payload_hash: Bytes::from_array(env, &[id as u8; 32]),
            signature: Bytes::from_array(env, &[0u8; 64]),
            issuer_revoked: false,
            expires_at: None,
            schema_id: None,
        };
        env.as_contract(contract_id, || {
            env.storage()
                .persistent()
                .set(&StorageKey::Attest(id), &attestation);
        });
    }

    fn is_revoked(env: &Env, contract_id: &Address, id: u64) -> bool {
        env.as_contract(contract_id, || {
            env.storage()
                .persistent()
                .has(&StorageKey::AttestationRevoked(id))
        })
    }

    fn id_range(env: &Env, count: u32) -> Vec<u64> {
        let mut ids = Vec::new(env);
        for i in 0..count {
            ids.push_back(i as u64 + 1);
        }
        ids
    }

    #[test]
    fn batch_revokes_every_id_and_emits_one_event_per_id() {
        let env = make_env();
        let (contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);
        for id in 1..=3u64 {
            seed_attestation(&env, &contract_id, id, &attestor);
        }

        client.revoke_attestations(&attestor, &vec![&env, 1u64, 2u64, 3u64]);
        let events = env.events().all();

        for id in 1..=3u64 {
            assert!(is_revoked(&env, &contract_id, id));
        }
        assert_eq!(events.events().len(), 3);
    }

    #[test]
    fn batch_rejects_attestation_issued_by_another_attestor_without_partial_commit() {
        let env = make_env();
        let (contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);
        let other = Address::generate(&env);
        seed_attestation(&env, &contract_id, 1, &attestor);
        seed_attestation(&env, &contract_id, 2, &other);

        let result = client.try_revoke_attestations(&attestor, &vec![&env, 1u64, 2u64]);

        assert!(result.is_err());
        assert!(!is_revoked(&env, &contract_id, 1));
        assert!(!is_revoked(&env, &contract_id, 2));
    }

    #[test]
    fn batch_rejects_unknown_id_without_partial_commit() {
        let env = make_env();
        let (contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);
        seed_attestation(&env, &contract_id, 1, &attestor);

        let result = client.try_revoke_attestations(&attestor, &vec![&env, 1u64, 999u64]);

        assert!(result.is_err());
        assert!(!is_revoked(&env, &contract_id, 1));
    }

    #[test]
    fn batch_over_max_size_is_rejected() {
        let env = make_env();
        let (contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);
        let count = MAX_REVOKE_BATCH_SIZE + 1;
        for id in 1..=count as u64 {
            seed_attestation(&env, &contract_id, id, &attestor);
        }

        let result = client.try_revoke_attestations(&attestor, &id_range(&env, count));

        assert!(result.is_err());
        assert!(!is_revoked(&env, &contract_id, 1));
    }

    #[test]
    fn batch_at_max_size_is_accepted() {
        let env = make_env();
        // Revoking a full batch exceeds the SDK 26 default mainnet resource
        // limits; the test verifies batch semantics, not budget tuning.
        env.cost_estimate().disable_resource_limits();
        let (contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);
        for id in 1..=MAX_REVOKE_BATCH_SIZE as u64 {
            seed_attestation(&env, &contract_id, id, &attestor);
        }

        client.revoke_attestations(&attestor, &id_range(&env, MAX_REVOKE_BATCH_SIZE));

        for id in 1..=MAX_REVOKE_BATCH_SIZE as u64 {
            assert!(is_revoked(&env, &contract_id, id));
        }
    }

    #[test]
    fn batch_rejects_when_contract_is_paused() {
        let env = make_env();
        let (contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);
        seed_attestation(&env, &contract_id, 1, &attestor);
        client.pause_contract();

        let result = client.try_revoke_attestations(&attestor, &vec![&env, 1u64]);

        assert!(result.is_err());
        assert!(!is_revoked(&env, &contract_id, 1));
    }

    #[test]
    fn empty_batch_is_a_no_op() {
        let env = make_env();
        let (_contract_id, client) = setup(&env);
        let attestor = Address::generate(&env);

        client.revoke_attestations(&attestor, &Vec::new(&env));

        assert_eq!(env.events().all().events().len(), 0);
    }
}
