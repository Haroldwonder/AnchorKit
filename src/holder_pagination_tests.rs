#![cfg(test)]

// Issue #959 — holder pagination edge cases for the attestor registry.
// Exercises `AnchorKitContract::get_all_attestors(offset, limit)` against the
// current contract: empty registry, exact full page, partial last page,
// out-of-range offset and zero limit.

mod holder_pagination_tests {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

    use ed25519_dalek::SigningKey;

    use crate::contract::{AnchorKitContract, AnchorKitContractClient};
    use crate::sep10_test_util::register_attestor_with_sep10;

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env
    }

    fn setup_client(env: &Env) -> AnchorKitContractClient<'_> {
        let contract_id = env.register_contract(None, AnchorKitContract);
        let client = AnchorKitContractClient::new(env, &contract_id);
        client.initialize(&Address::generate(env), &100_u64, &None, &None);
        client
    }

    /// Register `count` attestors under one SEP-10 issuer and return them in
    /// registration order.
    fn register_attestors(
        env: &Env,
        client: &AnchorKitContractClient,
        count: u32,
    ) -> Vec<Address> {
        let issuer = Address::generate(env);
        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let mut attestors = Vec::new(env);
        for _ in 0..count {
            let attestor = Address::generate(env);
            register_attestor_with_sep10(env, client, &attestor, &issuer, &signing_key);
            attestors.push_back(attestor);
        }
        attestors
    }

    #[test]
    fn test_holders_empty_registry_returns_empty_page() {
        let env = make_env();
        let client = setup_client(&env);

        let page = client.get_all_attestors(&0_u64, &10_u32);
        assert_eq!(page.len(), 0);
    }

    #[test]
    fn test_holders_exact_full_page_no_duplicates_no_omissions() {
        let env = make_env();
        let client = setup_client(&env);
        let attestors = register_attestors(&env, &client, 4);

        let first = client.get_all_attestors(&0_u64, &2_u32);
        let second = client.get_all_attestors(&2_u64, &2_u32);

        assert_eq!(first.len(), 2);
        assert_eq!(second.len(), 2);
        for i in 0..2u32 {
            assert_eq!(first.get(i), attestors.get(i));
            assert_eq!(second.get(i), attestors.get(i + 2));
        }
    }

    #[test]
    fn test_holders_partial_last_page_returns_correct_tail() {
        let env = make_env();
        let client = setup_client(&env);
        let attestors = register_attestors(&env, &client, 5);

        let tail = client.get_all_attestors(&4_u64, &2_u32);

        assert_eq!(tail.len(), 1);
        assert_eq!(tail.get(0), attestors.get(4));
    }

    #[test]
    fn test_holders_offset_beyond_end_returns_empty() {
        let env = make_env();
        let client = setup_client(&env);
        register_attestors(&env, &client, 3);

        let at_end = client.get_all_attestors(&3_u64, &2_u32);
        let far_beyond = client.get_all_attestors(&u64::MAX, &2_u32);

        assert_eq!(at_end.len(), 0);
        assert_eq!(far_beyond.len(), 0);
    }

    #[test]
    fn test_holders_zero_limit_returns_empty() {
        let env = make_env();
        let client = setup_client(&env);
        register_attestors(&env, &client, 3);

        let page = client.get_all_attestors(&0_u64, &0_u32);
        assert_eq!(page.len(), 0);
    }
}
