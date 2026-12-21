#![cfg(test)]

//! Audit-record integrity for admin-forced (privileged) mutations.
//!
//! The contract has no dedicated "forced transfer" entry point; the closest
//! admin-forced, session-bound operation is `revoke_attestor_with_session`,
//! which forcibly removes an attestor and must append exactly one audit record.

mod forced_transfer_audit_tests {
    use soroban_sdk::{
        testutils::{Address as _, Ledger, LedgerInfo},
        Address, Bytes, Env,
    };

    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;

    use crate::contract::{AnchorKitContract, AnchorKitContractClient};
    use crate::sep10_test_util::build_sep10_jwt;

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set(LedgerInfo {
            timestamp: 1_000_000,
            protocol_version: 21,
            sequence_number: 0,
            network_id: Default::default(),
            base_reserve: 0,
            min_persistent_entry_ttl: 4096,
            min_temp_entry_ttl: 16,
            max_entry_ttl: 6312000,
        });
        env
    }

    fn setup(env: &Env) -> (AnchorKitContractClient<'_>, Address) {
        let contract_id = env.register_contract(None, AnchorKitContract);
        let client = AnchorKitContractClient::new(env, &contract_id);
        let admin = Address::generate(env);
        client.initialize(&admin, &100_u64, &None, &None);
        (client, admin)
    }

    fn register(env: &Env, client: &AnchorKitContractClient) -> Address {
        let sk = SigningKey::generate(&mut OsRng);
        let attestor = Address::generate(env);
        let issuer = attestor.clone();
        let pk = Bytes::from_slice(env, sk.verifying_key().as_bytes());
        client.set_sep10_jwt_verifying_key(&issuer, &pk);
        client.add_attestation_key(&issuer, &pk);

        let sub = attestor.to_string();
        let mut buf = [0u8; 128];
        let len = core::cmp::min(sub.len() as usize, 128);
        sub.copy_into_slice(&mut buf[..len]);
        let sub_str = core::str::from_utf8(&buf[..len]).unwrap_or("");
        let exp = env.ledger().timestamp().saturating_add(86_400);
        let jwt = build_sep10_jwt(&sk, sub_str, exp);
        let token = soroban_sdk::String::from_str(env, jwt.as_str());
        client.register_attestor(&attestor, &token, &issuer);
        attestor
    }

    fn audit_count(client: &AnchorKitContractClient) -> u32 {
        client.get_audit_log_range(&0u64, &50u64).len()
    }

    #[test]
    fn test_successful_forced_transfer_appends_exactly_one_audit_record() {
        let env = make_env();
        let (client, admin) = setup(&env);
        let attestor = register(&env, &client);
        let session_id = client.create_session(&admin);

        let before = audit_count(&client);
        client.revoke_attestor_with_session(&session_id, &attestor);
        let after = audit_count(&client);

        assert_eq!(after, before + 1);
    }

    #[test]
    fn test_rejected_forced_transfer_does_not_append_audit_record() {
        let env = make_env();
        let (client, admin) = setup(&env);
        let session_id = client.create_session(&admin);
        // Never registered, so the forced operation must be rejected.
        let unknown = Address::generate(&env);

        let before = audit_count(&client);
        let result = client.try_revoke_attestor_with_session(&session_id, &unknown);
        let after = audit_count(&client);

        assert!(result.is_err());
        assert_eq!(after, before);
    }

    #[test]
    fn test_two_forced_transfers_append_two_independent_audit_records() {
        let env = make_env();
        let (client, admin) = setup(&env);
        let a = register(&env, &client);
        let b = register(&env, &client);
        let session_id = client.create_session(&admin);

        let before = audit_count(&client);
        client.revoke_attestor_with_session(&session_id, &a);
        client.revoke_attestor_with_session(&session_id, &b);
        let after = audit_count(&client);

        assert_eq!(after, before + 2);

        let logs = client.get_audit_log_range(&0u64, &50u64);
        let first = logs.get(before).unwrap();
        let second = logs.get(before + 1).unwrap();
        assert_ne!(first.log_id, second.log_id);
        assert_eq!(first.session_id, session_id);
        assert_eq!(second.session_id, session_id);
    }
}
