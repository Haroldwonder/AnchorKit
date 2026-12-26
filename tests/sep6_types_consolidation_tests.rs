use anchorkit::sep6::TransactionStatus;

#[test]
fn sep6_transaction_status_round_trips_known_and_unknown_variants() {
    assert_eq!(TransactionStatus::from_str("completed"), TransactionStatus::Completed);
    assert_eq!(TransactionStatus::from_str("pending_user"), TransactionStatus::PendingUser);
    assert_eq!(
        TransactionStatus::from_str("pending_user_transfer_start"),
        TransactionStatus::PendingUserTransferStart
    );
    assert_eq!(
        TransactionStatus::from_str("custom_anchor_state"),
        TransactionStatus::Unknown(String::from("custom_anchor_state"))
    );
}

#[test]
fn sep6_requires_user_action_flags_interactive_states_only() {
    assert!(TransactionStatus::PendingUser.requires_user_action());
    assert!(TransactionStatus::PendingTrust.requires_user_action());
    assert!(TransactionStatus::PendingCustomerInfoUpdate.requires_user_action());
    assert!(!TransactionStatus::Completed.requires_user_action());
    assert!(!TransactionStatus::PendingExternal.requires_user_action());
}
