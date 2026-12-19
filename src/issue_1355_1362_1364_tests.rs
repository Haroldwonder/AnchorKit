#![cfg(test)]

// Issue #1718 — regression coverage for the admin-gated validation paths
// touched by issues #1355, #1362 and #1364.

mod issue_1355_1362_1364_tests {
    use soroban_sdk::{testutils::Address as _, Address, Env, String};

    use crate::contract::{AnchorKitContract, AnchorKitContractClient};

    fn make_env() -> Env {
        let env = Env::default();
        env.mock_all_auths();
        env
    }

    fn setup(env: &Env) -> (AnchorKitContractClient, Address) {
        let contract_id = env.register_contract(None, AnchorKitContract);
        let client = AnchorKitContractClient::new(env, &contract_id);
        let admin = Address::generate(env);
        client.initialize(&admin, &100_u64, &None, &None);
        (client, admin)
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #15)")]
    fn set_anchor_metadata_rejects_scores_above_10000() {
        let env = make_env();
        let (client, _admin) = setup(&env);
        let anchor = Address::generate(&env);

        client.set_anchor_metadata(
            &anchor,
            &10_001u32,
            &300u64,
            &7500u32,
            &9900u32,
            &1_000_000u64,
            &None::<String>,
        );
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #15)")]
    fn update_health_status_rejects_availability_above_100() {
        let env = make_env();
        let (client, _admin) = setup(&env);
        let anchor = Address::generate(&env);

        client.update_health_status(&anchor, &100u64, &0u32, &101u32);
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #65)")]
    fn admin_operations_reject_a_session_created_by_another_user() {
        let env = make_env();
        let (client, _admin) = setup(&env);
        let other_user = Address::generate(&env);
        let attestor = Address::generate(&env);

        let session_id = client.create_session(&other_user);
        client.revoke_attestor_with_session(&session_id, &attestor);
    }
}
