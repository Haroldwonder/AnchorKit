mod tests {
    use soroban_sdk::{testutils::Address as _, Address, Env};

    use crate::contract::{AnchorKitContract, AnchorKitContractClient};

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env
    }

    #[test]
    fn returns_false_before_initialize() {
        let env = make_env();
        let admin = Address::generate(&env);
        let contract_id = env.register(AnchorKitContract, (admin,));
        let client = AnchorKitContractClient::new(&env, &contract_id);

        // The constructor wrote the admin, but `initialize` has not run yet.
        assert!(!client.is_initialized());
    }

    #[test]
    fn returns_true_after_initialize() {
        let env = make_env();
        let admin = Address::generate(&env);
        let contract_id = env.register(AnchorKitContract, (admin,));
        let client = AnchorKitContractClient::new(&env, &contract_id);

        client.initialize(&100_u64, &None, &None);

        assert!(client.is_initialized());
    }
}
