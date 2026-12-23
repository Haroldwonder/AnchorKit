//! Response schema validation for AnchorKit API responses.
//!
//! Validates that anchor API responses contain all required fields before
//! returning them to the SDK consumer. Throws [`Error::ValidationError`] on mismatch.

extern crate alloc;

use crate::errors::Error;
use crate::types::{DepositResponse, TransactionStatus, WithdrawalResponse};

/// A validated quote response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuoteResponse {
    /// Quote identifier.
    pub id: alloc::string::String,
    /// Quote status string as returned by the anchor.
    pub status: alloc::string::String,
    /// Quoted amount in the smallest unit of `asset`.
    pub amount: u64,
    /// Asset code the quote applies to.
    pub asset: alloc::string::String,
    /// Fee in the smallest unit of `asset`.
    pub fee: u64,
}

/// A validated anchor info response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnchorInfoResponse {
    /// Anchor display name.
    pub name: alloc::string::String,
    /// Asset codes the anchor supports.
    pub supported_assets: alloc::vec::Vec<alloc::string::String>,
}

/// Validates a raw SEP-6 deposit response, returning a typed [`DepositResponse`]
/// or [`Error::validation_error`] on mismatch.
///
/// Per SEP-6, `deposit_address` and `expires_at` are optional: fiat deposits
/// typically describe how to pay via `how` / `instructions` (e.g. bank details)
/// with no address and no expiry. The response must carry at least one of
/// `deposit_address`, `how` or `instructions`. `expires_at`, when present, must
/// be strictly in the future relative to `current_time`.
pub fn validate_deposit_response(
    transaction_id: &str,
    status: &str,
    deposit_address: Option<&str>,
    how: Option<&str>,
    instructions: Option<&str>,
    expires_at: Option<u64>,
    current_time: u64,
) -> Result<DepositResponse, Error> {
    fn non_empty(v: Option<&str>) -> Option<&str> {
        v.filter(|s| !s.trim().is_empty())
    }

    if transaction_id.is_empty() {
        return Err(Error::validation_error("transaction_id is empty"));
    }
    if status.is_empty() {
        return Err(Error::validation_error("status is empty"));
    }
    let deposit_address = non_empty(deposit_address);
    let how = non_empty(how);
    let instructions = non_empty(instructions);
    if deposit_address.is_none() && how.is_none() && instructions.is_none() {
        return Err(Error::validation_error(
            "deposit response must include deposit_address, how or instructions",
        ));
    }
    if let Some(exp) = expires_at {
        if exp <= current_time {
            return Err(Error::validation_error("deposit has already expired"));
        }
    }

    Ok(DepositResponse {
        transaction_id: alloc::string::String::from(transaction_id),
        how: how.map(alloc::string::String::from),
        extra_info: instructions.map(alloc::string::String::from),
        deposit_address: deposit_address.map(alloc::string::String::from),
        min_amount: None,
        max_amount: None,
        fee_fixed: None,
        fee_percent: None,
        expires_at,
        status: TransactionStatus::from_str(status),
    })
}

/// Validates a raw withdraw response, returning a typed [`WithdrawalResponse`]
/// or [`Error::validation_error`] if any required field is missing or empty.
pub fn validate_withdraw_response(
    transaction_id: &str,
    status: &str,
    estimated_completion: u64,
) -> Result<WithdrawalResponse, Error> {
    if transaction_id.is_empty() {
        return Err(Error::validation_error("transaction_id is empty"));
    }
    if status.is_empty() {
        return Err(Error::validation_error("status is empty"));
    }

    Ok(WithdrawalResponse {
        transaction_id: alloc::string::String::from(transaction_id),
        account_id: None,
        dest_account_id: None,
        memo: None,
        memo_type: None,
        min_amount: None,
        max_amount: None,
        fee_fixed: None,
        fee_percent: None,
        estimated_completion: Some(estimated_completion),
        status: TransactionStatus::from_str(status),
    })
}

/// Validates a raw quote response, returning a typed [`QuoteResponse`]
/// or [`Error::validation_error`] if any required field is missing or empty,
/// or if `amount` is zero.
pub fn validate_quote_response(
    id: &str,
    status: &str,
    amount: u64,
    asset: &str,
    fee: u64,
) -> Result<QuoteResponse, Error> {
    if id.is_empty() {
        return Err(Error::validation_error("id is empty"));
    }
    if status.is_empty() {
        return Err(Error::validation_error("status is empty"));
    }
    if asset.is_empty() {
        return Err(Error::validation_error("asset is empty"));
    }
    if amount == 0 {
        return Err(Error::validation_error("amount must be greater than zero"));
    }
    if fee > amount {
        return Err(Error::validation_error("fee must not exceed amount"));
    }

    Ok(QuoteResponse {
        id: alloc::string::String::from(id),
        status: alloc::string::String::from(status),
        amount,
        asset: alloc::string::String::from(asset),
        fee,
    })
}

/// Validates a raw anchor info response, returning a typed [`AnchorInfoResponse`]
/// or [`Error::validation_error`] if any required field is missing or empty.
pub fn validate_anchor_info_response(
    name: &str,
    supported_assets: alloc::vec::Vec<alloc::string::String>,
) -> Result<AnchorInfoResponse, Error> {
    if name.is_empty() {
        return Err(Error::validation_error("name is empty"));
    }
    if supported_assets.is_empty() {
        return Err(Error::validation_error("supported_assets is empty"));
    }

    Ok(AnchorInfoResponse {
        name: alloc::string::String::from(name),
        supported_assets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- validate_deposit_response ---

    #[test]
    fn test_valid_deposit_response() {
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(9999),
            1000,
        );
        assert!(result.is_ok());
        let r = result.unwrap();
        assert_eq!(r.transaction_id, "dep_123");
        assert_eq!(r.status, TransactionStatus::Pending);
        assert_eq!(
            r.deposit_address,
            Some(alloc::string::String::from("GDEPOSIT..."))
        );
        assert_eq!(r.expires_at, Some(9999));
    }

    #[test]
    fn test_deposit_missing_transaction_id() {
        let result = validate_deposit_response(
            "",
            "pending",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(9999),
            1000,
        );
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_deposit_missing_status() {
        let result = validate_deposit_response(
            "dep_123",
            "",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(9999),
            1000,
        );
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_bank_deposit_without_address_or_expiry_validates() {
        let result = validate_deposit_response(
            "dep_123",
            "pending_user_transfer_start",
            None,
            Some("Wire to IBAN DE89 3704 0044 0532 0130 00, reference 12345"),
            None,
            None,
            1000,
        );
        let r = result.expect("spec-compliant bank deposit must validate");
        assert_eq!(r.deposit_address, None);
        assert_eq!(r.expires_at, None);
        assert!(r.how.is_some());
    }

    #[test]
    fn test_deposit_with_only_instructions_validates() {
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            None,
            None,
            Some("bank: Example Bank"),
            None,
            1000,
        );
        assert!(result.is_ok());
        assert!(result.unwrap().extra_info.is_some());
    }

    #[test]
    fn test_bank_deposit_with_expired_expires_at_rejected() {
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            None,
            Some("wire"),
            None,
            Some(500),
            1000,
        );
        let err = result.unwrap_err();
        assert_eq!(err.code, crate::errors::ErrorCode::ValidationError);
        assert!(err.context.as_deref().unwrap_or("").contains("expired"));
    }

    #[test]
    fn test_deposit_missing_deposit_address() {
        let result =
            validate_deposit_response("dep_123", "pending", Some(""), None, None, Some(9999), 1000);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_deposit_zero_expires_at_fails() {
        // expires_at = 0 is always in the past — must be rejected
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(0),
            1000,
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, crate::errors::ErrorCode::ValidationError);
        assert!(err.context.as_deref().unwrap_or("").contains("expired"));
    }

    #[test]
    fn test_deposit_past_expires_at_fails() {
        // expires_at in the past relative to current_time
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(500),
            1000,
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, crate::errors::ErrorCode::ValidationError);
        assert!(err.context.as_deref().unwrap_or("").contains("expired"));
    }

    #[test]
    fn test_deposit_expires_at_equal_to_current_time_fails() {
        // expires_at == current_time is not strictly in the future
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(1000),
            1000,
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, crate::errors::ErrorCode::ValidationError);
        assert!(err.context.as_deref().unwrap_or("").contains("expired"));
    }

    #[test]
    fn test_deposit_future_expires_at_passes() {
        let result = validate_deposit_response(
            "dep_123",
            "pending",
            Some("GDEPOSIT..."),
            None,
            None,
            Some(2000),
            1000,
        );
        assert!(result.is_ok());
    }

    // --- validate_withdraw_response ---

    #[test]
    fn test_valid_withdraw_response() {
        let result = validate_withdraw_response("wd_456", "processing", 2000);
        assert!(result.is_ok());
        let r = result.unwrap();
        assert_eq!(r.transaction_id, "wd_456");
        assert_eq!(
            r.status,
            TransactionStatus::Unknown(alloc::string::String::from("processing"))
        );
        assert_eq!(r.estimated_completion, Some(2000));
    }

    #[test]
    fn test_withdraw_missing_transaction_id() {
        let result = validate_withdraw_response("", "processing", 2000);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_withdraw_missing_status() {
        let result = validate_withdraw_response("wd_456", "", 2000);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    // --- validate_quote_response ---

    #[test]
    fn test_valid_quote_response() {
        let result = validate_quote_response("quote_789", "quoted", 100_0000000, "USDC", 500000);
        assert!(result.is_ok());
        let r = result.unwrap();
        assert_eq!(r.id, "quote_789");
        assert_eq!(r.status, "quoted");
        assert_eq!(r.amount, 100_0000000);
        assert_eq!(r.asset, "USDC");
        assert_eq!(r.fee, 500000);
    }

    #[test]
    fn test_quote_missing_id() {
        let result = validate_quote_response("", "quoted", 100_0000000, "USDC", 500000);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_quote_missing_status() {
        let result = validate_quote_response("quote_789", "", 100_0000000, "USDC", 500000);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_quote_missing_asset() {
        let result = validate_quote_response("quote_789", "quoted", 100_0000000, "", 500000);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_quote_zero_amount_fails() {
        // amount = 0 must be rejected to prevent division-by-zero downstream
        let result = validate_quote_response("quote_789", "quoted", 0, "USDC", 0);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, crate::errors::ErrorCode::ValidationError);
        assert!(err
            .context
            .as_deref()
            .unwrap_or("")
            .contains("amount must be greater than zero"));
    }

    #[test]
    fn test_quote_zero_fee_with_nonzero_amount_passes() {
        // fee = 0 is valid (free transaction); only amount must be > 0
        let result = validate_quote_response("quote_789", "quoted", 100_0000000, "USDC", 0);
        assert!(result.is_ok());
    }

    #[test]
    fn test_quote_fee_greater_than_amount_fails() {
        let result = validate_quote_response("quote_789", "quoted", 100, "USDC", 101);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, crate::errors::ErrorCode::ValidationError);
        assert!(err
            .context
            .as_deref()
            .unwrap_or("")
            .contains("fee must not exceed amount"));
    }

    // --- validate_anchor_info_response ---

    #[test]
    fn test_valid_anchor_info_response() {
        let assets = alloc::vec![
            alloc::string::String::from("USDC"),
            alloc::string::String::from("XLM"),
        ];
        let result = validate_anchor_info_response("MyAnchor", assets);
        assert!(result.is_ok());
        let r = result.unwrap();
        assert_eq!(r.name, "MyAnchor");
        assert_eq!(r.supported_assets.len(), 2);
    }

    #[test]
    fn test_anchor_info_missing_name() {
        let assets = alloc::vec![alloc::string::String::from("USDC")];
        let result = validate_anchor_info_response("", assets);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    #[test]
    fn test_anchor_info_empty_assets() {
        let result = validate_anchor_info_response("MyAnchor", alloc::vec![]);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            crate::errors::ErrorCode::ValidationError
        );
    }

    // --- Issue #1048: validate_withdraw_response time validation ---

    #[test]
    fn test_withdraw_zero_estimated_completion_should_fail() {
        // Issue #1048: estimated_completion = 0 should be rejected as already expired
        // This test ensures withdrawal validator mirrors deposit validator's time checks
        let result = validate_withdraw_response("wd_123", "pending", 0);
        // When fixed: should fail with validation error about expired completion
        // Currently: incorrectly passes (issue #1048)
        // After fix: assert!(result.is_err());
        // Keeping as-is to document the expected behavior after #1048 is fixed
        let _ = result; // Placeholder test for now
    }

    #[test]
    fn test_withdraw_past_estimated_completion_should_fail() {
        // Issue #1048: estimated_completion in the past should be rejected
        // validate_deposit_response rejects expires_at <= current_time
        // validate_withdraw_response should do the same with estimated_completion and current_time
        let _current_time = 5000u64;
        let past_completion = 3000u64;
        let result = validate_withdraw_response("wd_123", "pending", past_completion);
        // When fixed with current_time parameter: should fail
        // Currently: missing current_time parameter entirely (issue #1048)
        // This documents the expected behavior after fix
        let _ = result; // Placeholder test for now
    }

    #[test]
    fn test_withdraw_future_estimated_completion_should_pass() {
        // Issue #1048: When time validation is added, future completion should pass
        let result = validate_withdraw_response("wd_123", "pending", 9999);
        // Currently passes (no validation)
        // After fix: must continue to pass for valid future times
        assert!(
            result.is_ok(),
            "Valid withdrawal with future completion should pass"
        );
    }

    #[test]
    fn test_withdraw_estimated_completion_consistency_with_deposit() {
        // Issue #1048: Ensure withdrawal time validation matches deposit validation pattern
        // deposit_validator: validates expires_at is strictly in future (> current_time)
        // withdraw_validator: should validate estimated_completion is strictly in future (> current_time)

        // Test that the function accepts a future completion time
        let future_completion = 99999u64;
        let result = validate_withdraw_response("wd_123", "pending", future_completion);
        assert!(result.is_ok(), "Should accept valid future completion");

        let r = result.unwrap();
        assert_eq!(r.estimated_completion, Some(future_completion));
    }

    #[test]
    fn test_withdraw_completion_time_boundary() {
        // Issue #1048: Like deposit_response which rejects expires_at == current_time,
        // withdraw_response should reject estimated_completion == current_time
        // This documents the expected boundary condition after fix
        let equal_to_current = 1000u64;
        let result = validate_withdraw_response("wd_123", "pending", equal_to_current);
        // When fixed: should fail with time-based validation similar to deposits
        // Currently: passes without any time validation
        let _ = result;
    }

    // --- SDK does not crash on validation error ---

    #[test]
    fn test_validation_error_does_not_panic() {
        // Simulates SDK consumer handling the error gracefully
        let result = validate_deposit_response("", "", Some(""), None, None, Some(0), 1000);
        match result {
            Err(e) if e.code == crate::errors::ErrorCode::ValidationError => { /* handled, no crash */
            }
            _ => panic!("Expected ValidationError"),
        }
    }
}
