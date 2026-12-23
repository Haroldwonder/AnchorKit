//! Transaction state tracking for off-chain SDK usage.
//!
//! This module provides [`TransactionStateTracker`], an **off-chain only** utility
//! that tracks transaction state transitions in memory. It is **not backed by
//! on-chain Soroban storage** and cannot be queried via contract methods.
//!
//! Use this tracker in your client SDK to maintain local state of transaction
//! lifecycle without storing state on the blockchain.

// The soroban `#[contracttype]` / `#[contracterror]` macros generate a sibling
// `impl` block with a public `spec_xdr()` function that rustc's `missing_docs`
// lint flags. That generated impl cannot carry a doc comment or an item-level
// `#[allow]` from user code, so this module opts out of `missing_docs` (scoped
// to this file only). All hand-written public items here remain documented.
#![allow(missing_docs)]
use soroban_sdk::{contracttype, Address, Env, String};

/// Transaction states for the state tracker
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum TransactionState {
    /// Transaction created but not yet started.
    Pending = 1,
    /// Transaction is being processed.
    InProgress = 2,
    /// Transaction finished successfully (terminal).
    Completed = 3,
    /// Transaction failed (terminal).
    Failed = 4,
    /// Unrecognized state string from a future or unknown protocol version
    Unknown = 5,
}

impl TransactionState {
    /// Lowercase string form of the state, as used in anchor responses.
    pub fn as_str(&self) -> &'static str {
        match self {
            TransactionState::Pending => "pending",
            TransactionState::InProgress => "in_progress",
            TransactionState::Completed => "completed",
            TransactionState::Failed => "failed",
            TransactionState::Unknown => "unknown",
        }
    }

    /// Parse a state string, falling back to [`TransactionState::Unknown`].
    ///
    /// Not [`core::str::FromStr`] on purpose: parsing is total and never fails.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "pending" => TransactionState::Pending,
            "in_progress" => TransactionState::InProgress,
            "completed" => TransactionState::Completed,
            "failed" => TransactionState::Failed,
            _ => TransactionState::Unknown,
        }
    }
}

/// Transaction state transition record
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StateTransition {
    /// State reached at this point in the lifecycle.
    pub state: TransactionState,
    /// Ledger timestamp in Unix seconds when the transition happened.
    pub timestamp: u64,
}

/// Transaction state record
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransactionStateRecord {
    /// Unique transaction identifier.
    pub transaction_id: u64,
    /// Current state of the transaction.
    pub state: TransactionState,
    /// Address that initiated the transaction.
    pub initiator: Address,
    /// Ledger timestamp in Unix seconds when the transaction was created.
    pub timestamp: u64,
    /// Ledger timestamp in Unix seconds of the most recent update.
    pub last_updated: u64,
    /// Error message set when the transaction failed.
    pub error_message: Option<String>,
    /// Ordered list of state transitions for this transaction.
    pub history: soroban_sdk::Vec<StateTransition>,
}

/// Off-chain transaction state tracker.
///
/// This type operates entirely in memory and is **not backed by on-chain storage**.
/// It is suitable for client-side SDK usage to track transaction state locally
/// during its lifecycle, but state is not persisted to or queryable from the
/// Soroban contract.
#[derive(Clone)]
pub struct TransactionStateTracker {
    cache: alloc::collections::BTreeMap<u64, TransactionStateRecord>,
    /// Maximum number of cached records; `None` means unbounded. When exceeded,
    /// the oldest terminal (Completed/Failed) records are evicted.
    capacity: Option<usize>,
    /// Per-state counters indexed by TransactionState discriminant (1-based).
    /// Index 0 is unused; indices 1-5 map to Pending/InProgress/Completed/Failed/Unknown.
    state_counts: [u64; 6],
}

impl Default for TransactionStateTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl TransactionStateTracker {
    /// Create a new transaction state tracker
    pub fn new() -> Self {
        TransactionStateTracker {
            cache: alloc::collections::BTreeMap::new(),
            capacity: None,
            state_counts: [0u64; 6],
        }
    }

    /// Create a tracker that evicts the oldest terminal records once more than
    /// `capacity` records are cached.
    pub fn with_capacity(capacity: usize) -> Self {
        let mut t = Self::new();
        t.capacity = Some(capacity);
        t
    }

    /// Remove a single record by ID, returning it if present.
    pub fn remove(&mut self, transaction_id: u64) -> Option<TransactionStateRecord> {
        let record = self.cache.remove(&transaction_id)?;
        let c = &mut self.state_counts[record.state as usize];
        *c = c.saturating_sub(1);
        Some(record)
    }

    fn evict_terminal(&mut self) {
        let Some(cap) = self.capacity else { return };
        while self.cache.len() > cap {
            let oldest = self
                .cache
                .values()
                .filter(|r| {
                    matches!(
                        r.state,
                        TransactionState::Completed | TransactionState::Failed
                    )
                })
                .min_by_key(|r| r.last_updated)
                .map(|r| r.transaction_id);
            match oldest {
                Some(id) => {
                    self.remove(id);
                }
                None => break,
            }
        }
    }

    /// Create a transaction with pending state
    pub fn create_transaction(
        &mut self,
        transaction_id: u64,
        initiator: Address,
        env: &Env,
    ) -> Result<TransactionStateRecord, String> {
        // #909: reject duplicate transaction IDs to prevent orphaned records
        if self.cache.contains_key(&transaction_id) {
            return Err(String::from_str(
                env,
                "Transaction with this ID already exists",
            ));
        }

        let current_time = env.ledger().timestamp();

        let record = TransactionStateRecord {
            transaction_id,
            state: TransactionState::Pending,
            initiator,
            timestamp: current_time,
            last_updated: current_time,
            error_message: None,
            history: {
                let mut h = soroban_sdk::Vec::new(env);
                h.push_back(StateTransition {
                    state: TransactionState::Pending,
                    timestamp: current_time,
                });
                h
            },
        };

        self.cache.insert(transaction_id, record.clone());
        self.state_counts[TransactionState::Pending as usize] += 1;
        self.evict_terminal();

        Ok(record)
    }

    /// Update transaction state to in-progress
    pub fn start_transaction(
        &mut self,
        transaction_id: u64,
        env: &Env,
    ) -> Result<TransactionStateRecord, String> {
        self.update_state(transaction_id, TransactionState::InProgress, None, env)
    }

    /// Mark transaction as completed
    pub fn complete_transaction(
        &mut self,
        transaction_id: u64,
        env: &Env,
    ) -> Result<TransactionStateRecord, String> {
        self.update_state(transaction_id, TransactionState::Completed, None, env)
    }

    /// Mark transaction as failed
    pub fn fail_transaction(
        &mut self,
        transaction_id: u64,
        error_message: String,
        env: &Env,
    ) -> Result<TransactionStateRecord, String> {
        self.update_state(
            transaction_id,
            TransactionState::Failed,
            Some(error_message),
            env,
        )
    }

    /// Check whether a state transition is valid according to the documented
    /// state machine:
    ///
    /// ```text
    /// Pending → InProgress → Completed (terminal)
    ///         ↘             ↘
    ///           Failed ←──────── (terminal)
    /// ```
    ///
    /// `Completed` and `Failed` are terminal states; no transitions out of
    /// them are permitted.  `Unknown` is never a valid target state.
    fn is_valid_transition(from: TransactionState, to: TransactionState) -> bool {
        match (from, to) {
            // Forward transitions
            (TransactionState::Pending, TransactionState::InProgress) => true,
            (TransactionState::Pending, TransactionState::Failed) => true,
            (TransactionState::InProgress, TransactionState::Completed) => true,
            (TransactionState::InProgress, TransactionState::Failed) => true,
            // Everything else — including any transition out of a terminal
            // state, backwards moves, and Unknown as a target — is invalid.
            _ => false,
        }
    }

    /// Update transaction state
    fn update_state(
        &mut self,
        transaction_id: u64,
        new_state: TransactionState,
        error_message: Option<String>,
        env: &Env,
    ) -> Result<TransactionStateRecord, String> {
        let current_time = env.ledger().timestamp();

        let Some(record) = self.cache.get_mut(&transaction_id) else {
            return Err(String::from_str(env, "Transaction not found in cache"));
        };
        let old_state = record.state;

        // Enforce the documented state machine.
        if !Self::is_valid_transition(old_state, new_state) {
            return Err(String::from_str(env, "Invalid state transition"));
        }

        record.state = new_state;
        record.last_updated = current_time;
        record.error_message = error_message;
        record.history.push_back(StateTransition {
            state: new_state,
            timestamp: current_time,
        });
        let result = record.clone();
        // Update state counts
        if self.state_counts[old_state as usize] > 0 {
            self.state_counts[old_state as usize] -= 1;
        }
        self.state_counts[new_state as usize] += 1;
        self.evict_terminal();
        Ok(result)
    }

    /// Get transaction state by ID
    pub fn get_transaction_state(
        &self,
        transaction_id: u64,
        _env: &Env,
    ) -> Result<Option<TransactionStateRecord>, String> {
        Ok(self.cache.get(&transaction_id).cloned())
    }

    /// Get transaction history by ID
    pub fn get_transaction_history(
        &self,
        transaction_id: u64,
        _env: &Env,
    ) -> Result<soroban_sdk::Vec<StateTransition>, String> {
        match self.cache.get(&transaction_id) {
            Some(record) => Ok(record.history.clone()),
            None => Err(String::from_str(_env, "Transaction not found")),
        }
    }

    /// Get all transactions in a specific state
    pub fn get_transactions_by_state(
        &self,
        state: TransactionState,
    ) -> Result<alloc::vec::Vec<TransactionStateRecord>, String> {
        let mut result = alloc::vec::Vec::new();
        for record in self.cache.values() {
            if record.state == state {
                result.push(record.clone());
            }
        }
        Ok(result)
    }

    /// Get all transactions
    pub fn get_all_transactions(&self) -> Result<alloc::vec::Vec<TransactionStateRecord>, String> {
        Ok(self.cache.values().cloned().collect())
    }

    /// Clear all cached transactions.
    /// Requires authorization from the initialized contract admin.
    pub fn clear_cache(&mut self, admin: &Address, env: &Env) -> Result<(), String> {
        let Some(expected_admin) = env
            .storage()
            .instance()
            .get::<_, Address>(&crate::storage::key_admin(env))
        else {
            return Err(String::from_str(env, "Contract admin is not configured"));
        };
        if admin != &expected_admin {
            return Err(String::from_str(
                env,
                "Only the contract admin can clear the cache",
            ));
        }
        admin.require_auth();
        self.cache = alloc::collections::BTreeMap::new();
        self.state_counts = [0u64; 6];
        Ok(())
    }

    /// Get cache size — O(1)
    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }

    /// Get the count of transactions in a given state — O(1).
    /// More efficient than `get_transactions_by_state(...).len()`.
    pub fn get_transaction_count_by_state(&self, state: TransactionState) -> u64 {
        self.state_counts[state as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::AnchorKitContract;
    use soroban_sdk::testutils::Address;
    use soroban_sdk::Env;

    fn with_contract<F, R>(f: F) -> R
    where
        F: FnOnce(Env, soroban_sdk::Address) -> R,
    {
        let env = Env::default();
        env.mock_all_auths();
        let admin = soroban_sdk::Address::generate(&env);
        let contract_id = env.register(AnchorKitContract, (admin.clone(),));
        env.as_contract(&contract_id, || f(env.clone(), admin))
    }

    #[test]
    fn test_create_transaction() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        let result = tracker.create_transaction(1, initiator.clone(), &env);
        assert!(result.is_ok());

        let record = result.unwrap();
        assert_eq!(record.transaction_id, 1);
        assert_eq!(record.state, TransactionState::Pending);
        assert_eq!(record.initiator, initiator);
    }

    #[test]
    fn test_start_transaction() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        let result = tracker.start_transaction(1, &env);

        assert!(result.is_ok());
        let record = result.unwrap();
        assert_eq!(record.state, TransactionState::InProgress);
    }

    #[test]
    fn test_complete_transaction() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        tracker.start_transaction(1, &env).ok();
        let result = tracker.complete_transaction(1, &env);

        assert!(result.is_ok());
        let record = result.unwrap();
        assert_eq!(record.state, TransactionState::Completed);
    }

    #[test]
    fn test_fail_transaction() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        let error_msg = String::from_str(&env, "Test error");
        let result = tracker.fail_transaction(1, error_msg, &env);

        assert!(result.is_ok());
        let record = result.unwrap();
        assert_eq!(record.state, TransactionState::Failed);
        assert!(record.error_message.is_some());
    }

    #[test]
    fn test_get_transaction_state() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        let result = tracker.get_transaction_state(1, &env);

        assert!(result.is_ok());
        let state = result.unwrap();
        assert!(state.is_some());
        assert_eq!(state.unwrap().state, TransactionState::Pending);
    }

    #[test]
    fn test_get_transactions_by_state() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        tracker.create_transaction(2, initiator.clone(), &env).ok();
        tracker.start_transaction(1, &env).ok();

        let result = tracker.get_transactions_by_state(TransactionState::Pending);
        assert!(result.is_ok());
        let transactions = result.unwrap();
        assert_eq!(transactions.len(), 1);
    }

    #[test]
    fn test_get_all_transactions() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        tracker.create_transaction(2, initiator.clone(), &env).ok();

        let result = tracker.get_all_transactions();
        assert!(result.is_ok());
        let transactions = result.unwrap();
        assert_eq!(transactions.len(), 2);
    }

    #[test]
    fn test_cache_size() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        tracker.create_transaction(2, initiator.clone(), &env).ok();

        assert_eq!(tracker.cache_size(), 2);
    }

    #[test]
    fn test_capacity_evicts_terminal_and_remove() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::with_capacity(2);
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker
            .create_transaction(1, initiator.clone(), &env)
            .unwrap();
        tracker
            .fail_transaction(1, String::from_str(&env, "e"), &env)
            .unwrap();
        tracker
            .create_transaction(2, initiator.clone(), &env)
            .unwrap();
        tracker
            .create_transaction(3, initiator.clone(), &env)
            .unwrap();

        assert_eq!(tracker.cache_size(), 2);
        assert!(tracker.get_transaction_state(1, &env).unwrap().is_none());
        assert_eq!(
            tracker.get_transaction_count_by_state(TransactionState::Failed),
            0
        );

        // Non-terminal records are never evicted.
        tracker.create_transaction(4, initiator, &env).unwrap();
        assert_eq!(tracker.cache_size(), 3);

        assert!(tracker.remove(2).is_some());
        assert!(tracker.remove(2).is_none());
        assert_eq!(tracker.cache_size(), 2);
    }

    #[test]
    fn test_clear_cache() {
        with_contract(|env, admin| {
            AnchorKitContract::initialize(env.clone(), 100, None, None).unwrap();
            let mut tracker = TransactionStateTracker::new();
            let initiator =
                <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

            tracker.create_transaction(1, initiator.clone(), &env).ok();
            let clear_result = tracker.clear_cache(&admin, &env);

            assert!(clear_result.is_ok());
            assert_eq!(tracker.cache_size(), 0);
        });
    }

    #[test]
    fn test_transaction_history_lifecycle() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator.clone(), &env).ok();
        tracker.start_transaction(1, &env).ok();
        tracker.complete_transaction(1, &env).ok();

        let result = tracker.get_transaction_history(1, &env);
        assert!(result.is_ok());
        let history = result.unwrap();

        assert_eq!(history.len(), 3);
        assert_eq!(history.get(0).unwrap().state, TransactionState::Pending);
        assert_eq!(history.get(1).unwrap().state, TransactionState::InProgress);
        assert_eq!(history.get(2).unwrap().state, TransactionState::Completed);
    }

    #[test]
    fn test_unknown_state_counter() {
        let _env = Env::default();
        let mut tracker = TransactionStateTracker::new();

        // Verify that Unknown state (index 5) is accessible without panic
        let count = tracker.get_transaction_count_by_state(TransactionState::Unknown);
        assert_eq!(count, 0);

        // Directly increment the Unknown state counter to simulate a transition
        // This verifies the array is large enough
        tracker.state_counts[TransactionState::Unknown as usize] = 1;
        assert_eq!(
            tracker.get_transaction_count_by_state(TransactionState::Unknown),
            1
        );
    }

    #[test]
    fn test_clear_cache_fails_closed_without_stored_admin() {
        let env = Env::default();
        env.mock_all_auths();
        let admin = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);
        let contract_id = env.register(AnchorKitContract, (admin.clone(),));
        // Drop the constructor-written admin to reproduce an uninitialized contract.
        env.as_contract(&contract_id, || {
            env.storage()
                .instance()
                .remove(&crate::storage::key_admin(&env));
        });
        let mut tracker = TransactionStateTracker::new();

        let result = env.as_contract(&contract_id, || tracker.clear_cache(&admin, &env));
        assert!(result.is_err());
    }

    #[test]
    fn test_clear_cache_rejects_self_authorized_non_admin() {
        with_contract(|env, admin| {
            let initiator =
                <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);
            let unprivileged_user =
                <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);
            AnchorKitContract::initialize(env.clone(), 100, None, None).unwrap();
            let mut tracker = TransactionStateTracker::new();

            tracker.create_transaction(1, initiator.clone(), &env).ok();
            assert_eq!(tracker.cache_size(), 1);

            let clear_result = tracker.clear_cache(&unprivileged_user, &env);
            assert!(clear_result.is_err());
            assert_eq!(tracker.cache_size(), 1);

            assert!(tracker.clear_cache(&admin, &env).is_ok());
            assert_eq!(tracker.cache_size(), 0);
        });
    }

    // -----------------------------------------------------------------------
    // State-machine transition validation tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_completed_is_terminal_rejects_start() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker.start_transaction(1, &env).unwrap();
        tracker.complete_transaction(1, &env).unwrap();

        // Attempting to restart a completed transaction must fail
        let err = tracker.start_transaction(1, &env);
        assert!(
            err.is_err(),
            "start_transaction on Completed should be rejected"
        );
    }

    #[test]
    fn test_completed_is_terminal_rejects_fail() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker.start_transaction(1, &env).unwrap();
        tracker.complete_transaction(1, &env).unwrap();

        let err = tracker.fail_transaction(1, String::from_str(&env, "late failure"), &env);
        assert!(
            err.is_err(),
            "fail_transaction on Completed should be rejected"
        );
    }

    #[test]
    fn test_completed_is_terminal_rejects_complete_again() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker.start_transaction(1, &env).unwrap();
        tracker.complete_transaction(1, &env).unwrap();

        let err = tracker.complete_transaction(1, &env);
        assert!(
            err.is_err(),
            "complete_transaction on Completed should be rejected"
        );
    }

    #[test]
    fn test_failed_is_terminal_rejects_start() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker
            .fail_transaction(1, String::from_str(&env, "error"), &env)
            .unwrap();

        let err = tracker.start_transaction(1, &env);
        assert!(
            err.is_err(),
            "start_transaction on Failed should be rejected"
        );
    }

    #[test]
    fn test_failed_is_terminal_rejects_complete() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker
            .fail_transaction(1, String::from_str(&env, "error"), &env)
            .unwrap();

        let err = tracker.complete_transaction(1, &env);
        assert!(
            err.is_err(),
            "complete_transaction on Failed should be rejected"
        );
    }

    #[test]
    fn test_failed_is_terminal_rejects_fail_again() {
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker
            .fail_transaction(1, String::from_str(&env, "first error"), &env)
            .unwrap();

        let err = tracker.fail_transaction(1, String::from_str(&env, "second error"), &env);
        assert!(
            err.is_err(),
            "fail_transaction on Failed should be rejected"
        );
    }

    #[test]
    fn test_cannot_skip_inprogress_to_complete() {
        // Pending → Completed is not a valid forward transition; InProgress is required.
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();

        let err = tracker.complete_transaction(1, &env);
        assert!(
            err.is_err(),
            "complete_transaction on Pending (skipping InProgress) should be rejected"
        );
    }

    #[test]
    fn test_valid_transition_pending_to_failed() {
        // Pending → Failed is allowed (e.g., validation failure before processing starts).
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        let result = tracker.fail_transaction(1, String::from_str(&env, "pre-flight error"), &env);
        assert!(result.is_ok(), "Pending → Failed should be allowed");
        assert_eq!(result.unwrap().state, TransactionState::Failed);
    }

    #[test]
    fn test_state_counts_stay_consistent_on_rejected_transition() {
        // After a rejected transition the counts must not change.
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker.start_transaction(1, &env).unwrap();
        tracker.complete_transaction(1, &env).unwrap();

        assert_eq!(
            tracker.get_transaction_count_by_state(TransactionState::Completed),
            1
        );
        assert_eq!(
            tracker.get_transaction_count_by_state(TransactionState::InProgress),
            0
        );

        // Rejected transition — counts must remain unchanged
        tracker.start_transaction(1, &env).ok();

        assert_eq!(
            tracker.get_transaction_count_by_state(TransactionState::Completed),
            1
        );
        assert_eq!(
            tracker.get_transaction_count_by_state(TransactionState::InProgress),
            0
        );
    }

    #[test]
    fn test_full_nonsensical_sequence_is_rejected() {
        // Reproduces the exact scenario from the issue report.
        let env = Env::default();
        let mut tracker = TransactionStateTracker::new();
        let initiator = <soroban_sdk::Address as soroban_sdk::testutils::Address>::generate(&env);

        tracker.create_transaction(1, initiator, &env).unwrap();
        tracker.complete_transaction(1, &env).unwrap_err(); // Pending → Completed invalid
        tracker.start_transaction(1, &env).unwrap(); // Pending → InProgress OK
        tracker.complete_transaction(1, &env).unwrap(); // InProgress → Completed OK

        // All further transitions must be rejected
        assert!(tracker.start_transaction(1, &env).is_err());
        assert!(tracker
            .fail_transaction(1, String::from_str(&env, "msg"), &env)
            .is_err());
        assert!(tracker.complete_transaction(1, &env).is_err());
    }

    #[test]
    fn test_from_str_parses_valid_states() {
        assert_eq!(
            TransactionState::from_str("pending"),
            TransactionState::Pending
        );
        assert_eq!(
            TransactionState::from_str("in_progress"),
            TransactionState::InProgress
        );
        assert_eq!(
            TransactionState::from_str("completed"),
            TransactionState::Completed
        );
        assert_eq!(
            TransactionState::from_str("failed"),
            TransactionState::Failed
        );
    }

    #[test]
    fn test_from_str_unknown_state_fallback() {
        assert_eq!(
            TransactionState::from_str("unknown"),
            TransactionState::Unknown
        );
        assert_eq!(
            TransactionState::from_str("invalid"),
            TransactionState::Unknown
        );
        assert_eq!(TransactionState::from_str(""), TransactionState::Unknown);
    }

    #[test]
    fn test_from_str_returns_self_not_option() {
        // Verify that from_str now returns Self directly, allowing direct use
        let state = TransactionState::from_str("completed");
        assert_eq!(state, TransactionState::Completed);
        // This would not compile if from_str returned Option<Self>
        let _: TransactionState = state;
    }
}
