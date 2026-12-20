#![cfg(test)]

mod is_initialized_tests {
    use soroban_sdk::{testutils::Address as _, Address, Env};

    use crate::contract::{AnchorKitContract, AnchorKitContractClient};
    use crate::storage::key_admin;

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env
    }

    #[test]
    fn returns_false_before_initialize() {
        let env = make_env();
        let contract_id = env.register_contract(None, AnchorKitContract);
        let client = AnchorKitContractClient::new(&env, &contract_id);

        assert!(!client.is_initialized());
    }

    #[test]
    fn returns_true_after_initialize() {
        let env = make_env();
        let contract_id = env.register_contract(None, AnchorKitContract);
        let client = AnchorKitContractClient::new(&env, &contract_id);

        // `initialize` requires an admin already present in instance storage.
        // No constructor in the current code writes it, so seed it directly.
        let admin = Address::generate(&env);
        env.as_contract(&contract_id, || {
            env.storage().instance().set(&key_admin(&env), &admin);
        });

        client.initialize(&100_u64, &None, &None);

        assert!(client.is_initialized());
    }
}
