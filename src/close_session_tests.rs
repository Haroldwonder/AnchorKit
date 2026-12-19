#![cfg(test)]

// Tests for `AnchorKitContract::close_session` (#1428).
//
// The contract's `__constructor` (which writes the admin at deploy time, #1346)
// is not present in this checkout, so `get_admin` would panic with
// `NotInitialized`. The `bootstrap_admin` helper writes the admin key directly
// via `storage::key_admin` inside `as_contract`, which is the same storage slot
// the constructor would have written.

mod close_session_tests {
    use soroban_sdk::{
        testutils::{Address as _, Ledger, LedgerInfo},
        Address, Env,
    };

    use crate::contract::{AnchorKitContract, AnchorKitContractClient};
    use crate::storage::key_admin;

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env
    }

    fn setup_ledger(env: &Env) {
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
    }

    /// Deploy the contract and store `admin` as its admin (see module comment).
    fn setup(env: &Env) -> (AnchorKitContractClient<'_>, Address, Address) {
        let contract_id = env.register_contract(None, AnchorKitContract);
        let admin = Address::generate(env);
        env.as_contract(&contract_id, || {
            env.storage().instance().set(&key_admin(env), &admin);
        });
        let client = AnchorKitContractClient::new(env, &contract_id);
        (client, admin, contract_id)
    }

    #[test]
    fn initiator_can_close_session_and_further_ops_are_rejected() {
        let env = make_env();
        setup_ledger(&env);
        let (client, _admin, _) = setup(&env);

        let initiator = Address::generate(&env);
        let attestor = Address::generate(&env);
        let session_id = client.create_session(&initiator);

        client.close_session(&session_id, &initiator);

        // Closing sets expires_at to the current ledger time.
        let session = client.get_session(&session_id);
        assert_eq!(session.expires_at, env.ledger().timestamp());

        // Session-linked operations now fail with SessionExpired (#56).
        assert!(client.get_session_operation_count(&session_id).is_none());
        let result = client.try_revoke_attestor_with_session(&session_id, &attestor);
        assert!(result.is_err());
    }

    #[test]
    fn admin_can_close_another_initiators_session() {
        let env = make_env();
        setup_ledger(&env);
        let (client, admin, _) = setup(&env);

        let initiator = Address::generate(&env);
        let session_id = client.create_session(&initiator);

        client.close_session(&session_id, &admin);

        let session = client.get_session(&session_id);
        assert_eq!(session.expires_at, env.ledger().timestamp());
        assert_eq!(session.initiator, initiator);
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #65)")]
    fn stranger_cannot_close_session() {
        let env = make_env();
        setup_ledger(&env);
        let (client, _admin, _) = setup(&env);

        let initiator = Address::generate(&env);
        let stranger = Address::generate(&env);
        let session_id = client.create_session(&initiator);

        // UnauthorizedSession (#65): neither initiator nor admin.
        client.close_session(&session_id, &stranger);
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #56)")]
    fn closing_twice_fails_with_session_expired() {
        let env = make_env();
        setup_ledger(&env);
        let (client, _admin, _) = setup(&env);

        let initiator = Address::generate(&env);
        let session_id = client.create_session(&initiator);

        client.close_session(&session_id, &initiator);
        // SessionExpired (#56): the session is already closed.
        client.close_session(&session_id, &initiator);
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #55)")]
    fn closing_unknown_session_fails() {
        let env = make_env();
        setup_ledger(&env);
        let (client, admin, _) = setup(&env);

        // SessionNotFound (#55): no session with this id exists.
        client.close_session(&999_u64, &admin);
    }
}
