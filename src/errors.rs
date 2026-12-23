//! Error types for AnchorKit
//!
//! All errors are represented as [`AnchorKitError`], a unified base error type
//! carrying a [`code`](AnchorKitError::code), [`message`](AnchorKitError::message),
//! and optional [`context`](AnchorKitError::context).
//!
//! The [`ErrorCode`] enum enumerates every distinct error kind. Use the
//! provided constructor helpers (e.g. [`AnchorKitError::already_initialized`])
//! to build errors without touching raw codes.
//!
//! ## no-std / WASM builds
//!
//! When compiled without the `std` feature (e.g. for Soroban WASM), heap
//! allocation via `alloc::string::String` is unavailable on the hot path.
//! In that case `AnchorKitError` stores only an `ErrorCode` discriminant and
//! a `&'static str` message slice — no heap allocation required.
//! The full `String`-based struct is only compiled when `feature = "std"` is
//! active (the default for host-side / test builds).

// The soroban `#[contracttype]` / `#[contracterror]` macros generate a sibling
// `impl` block with a public `spec_xdr()` function that rustc's `missing_docs`
// lint flags. That generated impl cannot carry a doc comment or an item-level
// `#[allow]` from user code, so this module opts out of `missing_docs` (scoped
// to this file only). All hand-written public items here remain documented.
#![allow(missing_docs)]
use soroban_sdk::contracterror;

#[cfg(feature = "std")]
extern crate alloc;
#[cfg(feature = "std")]
use alloc::string::String;

// ---------------------------------------------------------------------------
// ErrorCode — the canonical list of all error kinds (replaces the old Error enum)
// ---------------------------------------------------------------------------

/// Numeric error codes for every AnchorKit error kind.
///
/// The `#[contracterror]` attribute keeps Soroban on-chain compatibility.
///
/// Error codes are non-contiguous. The values are assigned as follows:
///
/// | Code | Name                        |
/// |------|-----------------------------|
/// | 1    | AlreadyInitialized          |
/// | 2    | AttestorAlreadyRegistered   |
/// | 3    | AttestorNotRegistered       |
/// | 4    | UnauthorizedAttestor        |
/// | 5    | InvalidTimestamp            |
/// | 6    | ReplayAttack                |
/// | 7    | InvalidQuote                |
/// | 8    | InvalidServiceType          |
/// | 9    | InvalidTransactionIntent    |
/// | 10   | StaleQuote                  |
/// | 11   | ComplianceNotMet            |
/// | 12   | InvalidEndpointFormat       |
/// | 13   | NoQuotesAvailable           |
/// | 14   | ServicesNotConfigured       |
/// | 15   | ValidationError             |
/// | 16   | RateLimitExceeded           |
/// | 17   | AttestationNotFound         |
/// | 18   | InvalidSep10Token           |
/// | 19   | StorageCorrupted            |
/// | 26   | NotInitialized              |
/// | 48   | CacheExpired                |
/// | 49   | CacheNotFound               |
/// | 51   | AuditLogMaxSizeInvalid      |
/// | 52   | PendingAdminAlreadyExists   |
/// | 53   | NoPendingAdmin              |
/// | 54   | NotPendingAdmin             |
/// | 55   | SessionNotFound             |
/// | 56   | SessionExpired              |
/// | 57   | MissingSigningKey           |
/// | 58   | UnauthorizedProposeAdmin    |
/// | 59   | InvalidStrategy             |
/// | 60   | AttestationLimitReached     |
/// | 61   | AttestorCapExceeded         |
/// | 62   | PathTraversalDetected       |
/// | 63   | InvalidAmount               |
/// | 64   | AttestationRevoked          |
/// | 65   | UnauthorizedSession         |
/// | 121  | AttestationExpired          |
/// | 122  | ContractPaused              |
/// | 123  | AdminTransferPending        |
/// | 124  | ServerError                 |
/// | 125  | TransportTimeout            |
/// | 126  | TransactionNotFound         |
/// | 127  | QuoteNotFound               |
/// | 128  | EndpointNotSet              |
/// | 129  | AuditLogNotFound            |
/// | 130  | SchemaNotFound              |
/// | 131  | EndpointFailure             |
/// | 132  | QuoteCancelled              |
/// | 133  | AnchorNotFound              |
/// | 134  | AttestorSuspended           |
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ErrorCode {
    /// Contract is already initialized.
    AlreadyInitialized = 1,
    /// Attestor is already registered.
    AttestorAlreadyRegistered = 2,
    /// Attestor is not registered.
    AttestorNotRegistered = 3,
    /// Attestor is not authorized.
    UnauthorizedAttestor = 4,
    /// Timestamp is invalid.
    InvalidTimestamp = 5,
    /// Replay attack detected.
    ReplayAttack = 6,
    /// Quote is invalid.
    InvalidQuote = 7,
    /// Service type is invalid.
    InvalidServiceType = 8,
    /// Transaction intent is invalid.
    InvalidTransactionIntent = 9,
    /// Quote has expired.
    StaleQuote = 10,
    /// Compliance requirements not met.
    ComplianceNotMet = 11,
    /// Endpoint format is invalid.
    InvalidEndpointFormat = 12,
    /// No quotes are available.
    NoQuotesAvailable = 13,
    /// Services are not configured.
    ServicesNotConfigured = 14,
    /// Input validation failed.
    ValidationError = 15,
    /// Rate limit exceeded.
    RateLimitExceeded = 16,
    /// Attestation not found.
    AttestationNotFound = 17,
    /// SEP-10 JWT is missing, expired, or invalid.
    InvalidSep10Token = 18,
    /// On-chain storage entry is corrupted or unreadable.
    StorageCorrupted = 19,
    /// Cache entry has expired.
    CacheExpired = 48,
    /// Cache entry not found.
    CacheNotFound = 49,
    /// `max_audit_log_size` must be at least 1.
    AuditLogMaxSizeInvalid = 51,
    /// An admin transfer is already pending.
    PendingAdminAlreadyExists = 52,
    /// No pending admin transfer found.
    NoPendingAdmin = 53,
    /// Caller is not the pending admin.
    NotPendingAdmin = 54,
    /// Only admin can propose new admin.
    UnauthorizedProposeAdmin = 58,
    /// Session not found.
    SessionNotFound = 55,
    /// Session has expired.
    SessionExpired = 56,
    /// No SEP-10 verifying key registered for issuer.
    MissingSigningKey = 57,
    /// Routing strategy symbol is not recognized.
    InvalidStrategy = 59,
    /// Contract is not initialized.
    NotInitialized = 26,
    /// Attestation ID counter has reached its maximum value.
    AttestationLimitReached = 60,
    /// Maximum number of attestors has been reached.
    AttestorCapExceeded = 61,
    /// URL contains a path traversal sequence.
    PathTraversalDetected = 62,
    /// Amount is outside the allowed min/max range for this asset.
    InvalidAmount = 63,
    /// Attestation has been revoked.
    AttestationRevoked = 64,
    /// Session was not initiated by the current admin.
    UnauthorizedSession = 65,
    /// Attestation has expired.
    AttestationExpired = 121,
    /// Contract is paused.
    ContractPaused = 122,
    /// Admin transfer is already pending.
    AdminTransferPending = 123,
    /// Server error.
    ServerError = 124,
    /// Transport timeout.
    TransportTimeout = 125,
    /// Transaction not found.
    TransactionNotFound = 126,
    /// Quote not found.
    QuoteNotFound = 127,
    /// Attestor has no endpoint configured.
    EndpointNotSet = 128,
    /// Audit log entry not found.
    AuditLogNotFound = 129,
    /// Attestation schema is not registered.
    SchemaNotFound = 130,
    /// The anchor endpoint returned an error.
    EndpointFailure = 131,
    /// The quote was cancelled before it was consumed.
    QuoteCancelled = 132,
    /// No anchor matched the requested asset or service.
    AnchorNotFound = 133,
    /// The attestor is suspended and cannot act.
    AttestorSuspended = 134,
}

impl ErrorCode {
    /// Returns the canonical human-readable message for this error code.
    pub fn default_message(&self) -> &'static str {
        match self {
            ErrorCode::AlreadyInitialized => "Contract is already initialized",
            ErrorCode::AttestorAlreadyRegistered => "Attestor is already registered",
            ErrorCode::AttestorNotRegistered => "Attestor is not registered",
            ErrorCode::UnauthorizedAttestor => "Attestor is not authorized",
            ErrorCode::InvalidTimestamp => "Timestamp is invalid",
            ErrorCode::ReplayAttack => "Replay attack detected",
            ErrorCode::InvalidQuote => "Quote is invalid",
            ErrorCode::InvalidServiceType => "Service type is invalid",
            ErrorCode::InvalidTransactionIntent => "Transaction intent is invalid",
            ErrorCode::StaleQuote => "Quote has expired",
            ErrorCode::ComplianceNotMet => "Compliance requirements not met",
            ErrorCode::InvalidEndpointFormat => "Endpoint format is invalid",
            ErrorCode::NoQuotesAvailable => "No quotes are available",
            ErrorCode::ServicesNotConfigured => "Services are not configured",
            ErrorCode::ValidationError => "Input validation failed",
            ErrorCode::RateLimitExceeded => "Rate limit exceeded",
            ErrorCode::AttestationNotFound => "Attestation not found",
            ErrorCode::InvalidSep10Token => "SEP-10 JWT is missing, expired, or invalid",
            ErrorCode::StorageCorrupted => "On-chain storage entry is corrupted or unreadable",
            ErrorCode::CacheExpired => "Cache entry has expired",
            ErrorCode::CacheNotFound => "Cache entry not found",
            ErrorCode::AuditLogMaxSizeInvalid => "max_audit_log_size must be at least 1",
            ErrorCode::PendingAdminAlreadyExists => "An admin transfer is already pending",
            ErrorCode::NoPendingAdmin => "No pending admin transfer found",
            ErrorCode::NotPendingAdmin => "Caller is not the pending admin",
            ErrorCode::UnauthorizedProposeAdmin => "Only admin can propose new admin",
            ErrorCode::SessionNotFound => "Session not found",
            ErrorCode::SessionExpired => "Session has expired",
            ErrorCode::MissingSigningKey => "No SEP-10 verifying key registered for issuer",
            ErrorCode::InvalidStrategy => "Routing strategy symbol is not recognized",
            ErrorCode::AttestationLimitReached => {
                "Attestation ID counter has reached its maximum value"
            }
            ErrorCode::AttestorCapExceeded => "Maximum number of attestors has been reached",
            ErrorCode::PathTraversalDetected => "URL contains a path traversal sequence",
            ErrorCode::InvalidAmount => {
                "Amount is outside the allowed min/max range for this asset"
            }
            ErrorCode::AttestationRevoked => "Attestation has been revoked",
            ErrorCode::UnauthorizedSession => "Session was not initiated by the current admin",
            ErrorCode::AttestationExpired => "Attestation has expired",
            ErrorCode::ContractPaused => "Contract is paused",
            ErrorCode::AdminTransferPending => "Admin transfer is already pending",
            ErrorCode::ServerError => "Server error",
            ErrorCode::TransportTimeout => "Transport timeout",
            ErrorCode::TransactionNotFound => "Transaction not found",
            ErrorCode::QuoteNotFound => "Quote not found",
            ErrorCode::EndpointNotSet => "Attestor has no endpoint configured",
            ErrorCode::AuditLogNotFound => "Audit log entry not found",
            ErrorCode::SchemaNotFound => "Attestation schema is not registered",
            ErrorCode::EndpointFailure => "Endpoint request failed",
            ErrorCode::QuoteCancelled => "Quote has been cancelled",
            ErrorCode::AnchorNotFound => "Anchor not found",
            ErrorCode::AttestorSuspended => "Attestor is suspended",
            ErrorCode::NotInitialized => "Contract is not initialized",
        }
    }
}

// ---------------------------------------------------------------------------
// AnchorKitError — the unified base error type
//
// std build  : full struct with heap-allocated String fields (message + context)
// no-std/WASM: thin wrapper around ErrorCode + &'static str — zero heap alloc
// ---------------------------------------------------------------------------

/// The base error type for all AnchorKit errors.
///
/// **std builds** (default): carries a heap-allocated `message` and optional
/// `context` string for rich diagnostics.
///
/// **no-std / WASM builds** (`wasm` feature, no `std`): stores only the
/// [`ErrorCode`] discriminant and a `&'static str` message slice so that no
/// heap allocation is required on the hot path inside a Soroban contract.
#[cfg(feature = "std")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnchorKitError {
    /// Stable numeric code identifying the error kind.
    pub code: ErrorCode,
    /// Human-readable description of the error.
    pub message: String,
    /// Optional extra detail (for example the failing field) for diagnostics.
    pub context: Option<String>,
}

/// Thin no-std / WASM variant — no heap allocation.
#[cfg(not(feature = "std"))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnchorKitError {
    /// Stable numeric code identifying the error kind.
    pub code: ErrorCode,
    /// Static human-readable description taken from [`ErrorCode::default_message`].
    pub message: &'static str,
    /// Optional static extra detail for diagnostics.
    pub context: Option<&'static str>,
}

// ---------------------------------------------------------------------------
// std implementation
// ---------------------------------------------------------------------------

#[cfg(feature = "std")]
impl AnchorKitError {
    /// Create a new error with a custom message and no context.
    pub fn new(code: ErrorCode, message: &str) -> Self {
        AnchorKitError {
            code,
            message: String::from(message),
            context: None,
        }
    }

    /// Create a new error with a custom message and context detail.
    pub fn with_context(code: ErrorCode, message: &str, context: &str) -> Self {
        AnchorKitError {
            code,
            message: String::from(message),
            context: Some(String::from(context)),
        }
    }

    /// Create an error using the default message for the given code.
    pub fn from_code(code: ErrorCode) -> Self {
        let message = code.default_message();
        AnchorKitError::new(code, message)
    }

    /// Error for an already-initialized contract.
    pub fn already_initialized() -> Self {
        Self::from_code(ErrorCode::AlreadyInitialized)
    }
    /// Error for an attestor that is already registered.
    pub fn attestor_already_registered() -> Self {
        Self::from_code(ErrorCode::AttestorAlreadyRegistered)
    }
    /// Error for an attestor that is not registered.
    pub fn attestor_not_registered() -> Self {
        Self::from_code(ErrorCode::AttestorNotRegistered)
    }
    /// Error for an attestor that is not authorized.
    pub fn unauthorized_attestor() -> Self {
        Self::from_code(ErrorCode::UnauthorizedAttestor)
    }
    /// Error for an invalid timestamp.
    pub fn invalid_timestamp() -> Self {
        Self::from_code(ErrorCode::InvalidTimestamp)
    }
    /// Error for a detected replay attack.
    pub fn replay_attack() -> Self {
        Self::from_code(ErrorCode::ReplayAttack)
    }
    /// Error for an invalid quote.
    pub fn invalid_quote() -> Self {
        Self::from_code(ErrorCode::InvalidQuote)
    }
    /// Error for an invalid service type.
    pub fn invalid_service_type() -> Self {
        Self::from_code(ErrorCode::InvalidServiceType)
    }
    /// Error for an invalid transaction intent.
    pub fn invalid_transaction_intent() -> Self {
        Self::from_code(ErrorCode::InvalidTransactionIntent)
    }
    /// Error for an expired quote.
    pub fn stale_quote() -> Self {
        Self::from_code(ErrorCode::StaleQuote)
    }
    /// Error for unmet compliance requirements.
    pub fn compliance_not_met() -> Self {
        Self::from_code(ErrorCode::ComplianceNotMet)
    }
    /// Error for an invalid endpoint format.
    pub fn invalid_endpoint_format() -> Self {
        Self::from_code(ErrorCode::InvalidEndpointFormat)
    }
    /// Error for when no quotes are available.
    pub fn no_quotes_available() -> Self {
        Self::from_code(ErrorCode::NoQuotesAvailable)
    }
    /// Error for unconfigured services.
    pub fn services_not_configured() -> Self {
        Self::from_code(ErrorCode::ServicesNotConfigured)
    }
    /// Error for an uninitialized contract.
    pub fn not_initialized() -> Self {
        Self::from_code(ErrorCode::NotInitialized)
    }
    /// Error for a missing attestation.
    pub fn attestation_not_found() -> Self {
        Self::from_code(ErrorCode::AttestationNotFound)
    }
    /// Error for a missing, expired, or invalid SEP-10 JWT.
    pub fn invalid_sep10_token() -> Self {
        Self::from_code(ErrorCode::InvalidSep10Token)
    }
    /// Error for an exceeded rate limit.
    pub fn rate_limit_exceeded() -> Self {
        Self::from_code(ErrorCode::RateLimitExceeded)
    }
    /// Error for corrupted on-chain storage.
    pub fn storage_corrupted() -> Self {
        Self::from_code(ErrorCode::StorageCorrupted)
    }
    /// Error for an expired cache entry.
    pub fn cache_expired() -> Self {
        Self::from_code(ErrorCode::CacheExpired)
    }
    /// Error for a missing cache entry.
    pub fn cache_not_found() -> Self {
        Self::from_code(ErrorCode::CacheNotFound)
    }
    /// Error for a missing SEP-10 signing key.
    pub fn missing_signing_key() -> Self {
        Self::from_code(ErrorCode::MissingSigningKey)
    }
    /// Error when the caller is not the pending admin.
    pub fn not_pending_admin() -> Self {
        Self::from_code(ErrorCode::NotPendingAdmin)
    }
    /// Error when a non-admin tries to propose a new admin.
    pub fn unauthorized_propose_admin() -> Self {
        Self::from_code(ErrorCode::UnauthorizedProposeAdmin)
    }
    /// Error for an invalid max audit log size.
    pub fn audit_log_max_size_invalid() -> Self {
        Self::from_code(ErrorCode::AuditLogMaxSizeInvalid)
    }
    /// Error when there is no pending admin transfer.
    pub fn no_pending_admin() -> Self {
        Self::from_code(ErrorCode::NoPendingAdmin)
    }
    /// Error for a detected path traversal sequence.
    pub fn path_traversal_detected() -> Self {
        Self::from_code(ErrorCode::PathTraversalDetected)
    }
    /// Error for an expired attestation.
    pub fn attestation_expired() -> Self {
        Self::from_code(ErrorCode::AttestationExpired)
    }
    /// Error for a paused contract.
    pub fn contract_paused() -> Self {
        Self::from_code(ErrorCode::ContractPaused)
    }
    /// Error for a pending admin transfer.
    pub fn admin_transfer_pending() -> Self {
        Self::from_code(ErrorCode::AdminTransferPending)
    }
    /// Error for a missing schema registration.
    pub fn schema_not_found() -> Self {
        Self::from_code(ErrorCode::SchemaNotFound)
    }

    /// Error for an amount outside the allowed range.
    pub fn invalid_amount() -> Self {
        Self::from_code(ErrorCode::InvalidAmount)
    }

    /// Validation error carrying the offending field or reason as context.
    pub fn validation_error(context: &str) -> Self {
        Self::with_context(
            ErrorCode::ValidationError,
            ErrorCode::ValidationError.default_message(),
            context,
        )
    }

    /// Error for an invalid SDK configuration.
    pub fn invalid_config() -> Self {
        Self::with_context(
            ErrorCode::ValidationError,
            "Invalid SDK configuration",
            "config",
        )
    }

    /// Error for a missing anchor endpoint.
    pub fn endpoint_not_found() -> Self {
        Self::with_context(
            ErrorCode::ServicesNotConfigured,
            "Endpoint not found",
            "endpoint",
        )
    }

    /// Error for a transport request that timed out.
    pub fn transport_timeout() -> Self {
        Self::with_context(
            ErrorCode::TransportTimeout,
            "Transport request timed out",
            "timeout",
        )
    }
}

#[cfg(feature = "std")]
impl core::fmt::Display for AnchorKitError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match &self.context {
            Some(ctx) => write!(f, "[E{}] {} ({})", self.code as u32, self.message, ctx),
            None => write!(f, "[E{}] {}", self.code as u32, self.message),
        }
    }
}

// ---------------------------------------------------------------------------
// no-std / WASM implementation — zero heap allocation
// ---------------------------------------------------------------------------

#[cfg(not(feature = "std"))]
impl AnchorKitError {
    /// Create an error using the default message for the given code.
    pub fn from_code(code: ErrorCode) -> Self {
        AnchorKitError {
            code,
            message: code.default_message(),
            context: None,
        }
    }

    /// Error for an already-initialized contract.
    pub fn already_initialized() -> Self {
        Self::from_code(ErrorCode::AlreadyInitialized)
    }
    /// Error for an attestor that is already registered.
    pub fn attestor_already_registered() -> Self {
        Self::from_code(ErrorCode::AttestorAlreadyRegistered)
    }
    /// Error for an attestor that is not registered.
    pub fn attestor_not_registered() -> Self {
        Self::from_code(ErrorCode::AttestorNotRegistered)
    }
    /// Error for an attestor that is not authorized.
    pub fn unauthorized_attestor() -> Self {
        Self::from_code(ErrorCode::UnauthorizedAttestor)
    }
    /// Error for an invalid timestamp.
    pub fn invalid_timestamp() -> Self {
        Self::from_code(ErrorCode::InvalidTimestamp)
    }
    /// Error for a detected replay attack.
    pub fn replay_attack() -> Self {
        Self::from_code(ErrorCode::ReplayAttack)
    }
    /// Error for an invalid quote.
    pub fn invalid_quote() -> Self {
        Self::from_code(ErrorCode::InvalidQuote)
    }
    /// Error for an invalid service type.
    pub fn invalid_service_type() -> Self {
        Self::from_code(ErrorCode::InvalidServiceType)
    }
    /// Error for an invalid transaction intent.
    pub fn invalid_transaction_intent() -> Self {
        Self::from_code(ErrorCode::InvalidTransactionIntent)
    }
    /// Error for an expired quote.
    pub fn stale_quote() -> Self {
        Self::from_code(ErrorCode::StaleQuote)
    }
    /// Error for unmet compliance requirements.
    pub fn compliance_not_met() -> Self {
        Self::from_code(ErrorCode::ComplianceNotMet)
    }
    /// Error for an invalid endpoint format.
    pub fn invalid_endpoint_format() -> Self {
        Self::from_code(ErrorCode::InvalidEndpointFormat)
    }
    /// Error for when no quotes are available.
    pub fn no_quotes_available() -> Self {
        Self::from_code(ErrorCode::NoQuotesAvailable)
    }
    /// Error for unconfigured services.
    pub fn services_not_configured() -> Self {
        Self::from_code(ErrorCode::ServicesNotConfigured)
    }
    /// Error for an uninitialized contract.
    pub fn not_initialized() -> Self {
        Self::from_code(ErrorCode::NotInitialized)
    }
    /// Error for a missing attestation.
    pub fn attestation_not_found() -> Self {
        Self::from_code(ErrorCode::AttestationNotFound)
    }
    /// Error for a missing, expired, or invalid SEP-10 JWT.
    pub fn invalid_sep10_token() -> Self {
        Self::from_code(ErrorCode::InvalidSep10Token)
    }
    /// Error for an exceeded rate limit.
    pub fn rate_limit_exceeded() -> Self {
        Self::from_code(ErrorCode::RateLimitExceeded)
    }
    /// Error for corrupted on-chain storage.
    pub fn storage_corrupted() -> Self {
        Self::from_code(ErrorCode::StorageCorrupted)
    }
    /// Error for an expired cache entry.
    pub fn cache_expired() -> Self {
        Self::from_code(ErrorCode::CacheExpired)
    }
    /// Error for a missing cache entry.
    pub fn cache_not_found() -> Self {
        Self::from_code(ErrorCode::CacheNotFound)
    }
    /// Error for a missing SEP-10 signing key.
    pub fn missing_signing_key() -> Self {
        Self::from_code(ErrorCode::MissingSigningKey)
    }
    /// Error when the caller is not the pending admin.
    pub fn not_pending_admin() -> Self {
        Self::from_code(ErrorCode::NotPendingAdmin)
    }
    /// Error when a non-admin tries to propose a new admin.
    pub fn unauthorized_propose_admin() -> Self {
        Self::from_code(ErrorCode::UnauthorizedProposeAdmin)
    }
    /// Error for an invalid max audit log size.
    pub fn audit_log_max_size_invalid() -> Self {
        Self::from_code(ErrorCode::AuditLogMaxSizeInvalid)
    }
    /// Error when there is no pending admin transfer.
    pub fn no_pending_admin() -> Self {
        Self::from_code(ErrorCode::NoPendingAdmin)
    }
    /// Error for a detected path traversal sequence.
    pub fn path_traversal_detected() -> Self {
        Self::from_code(ErrorCode::PathTraversalDetected)
    }
    /// Error for an expired attestation.
    pub fn attestation_expired() -> Self {
        Self::from_code(ErrorCode::AttestationExpired)
    }
    /// Error for a paused contract.
    pub fn contract_paused() -> Self {
        Self::from_code(ErrorCode::ContractPaused)
    }
    /// Error for a pending admin transfer.
    pub fn admin_transfer_pending() -> Self {
        Self::from_code(ErrorCode::AdminTransferPending)
    }
    /// Error for a missing schema registration.
    pub fn schema_not_found() -> Self {
        Self::from_code(ErrorCode::SchemaNotFound)
    }
    /// Error for an amount outside the allowed range.
    pub fn invalid_amount() -> Self {
        Self::from_code(ErrorCode::InvalidAmount)
    }
    /// Validation error; context is unavailable in no-std builds.
    pub fn validation_error(_context: &str) -> Self {
        Self::from_code(ErrorCode::ValidationError)
    }
}

#[cfg(not(feature = "std"))]
impl core::fmt::Display for AnchorKitError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "[E{}] {}", self.code as u32, self.message)
    }
}

// ---------------------------------------------------------------------------
// Backward-compat type alias so existing code using `Error` still compiles
// ---------------------------------------------------------------------------

/// Backward-compatible alias. Prefer [`AnchorKitError`] for new code.
pub type Error = AnchorKitError;

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    #[test]
    fn test_from_code_sets_message() {
        let err = AnchorKitError::from_code(ErrorCode::AlreadyInitialized);
        assert_eq!(err.code, ErrorCode::AlreadyInitialized);
        assert_eq!(err.message, "Contract is already initialized");
        assert!(err.context.is_none());
    }

    #[test]
    fn test_new_custom_message() {
        let err = AnchorKitError::new(ErrorCode::InvalidQuote, "Quote amount is zero");
        assert_eq!(err.code, ErrorCode::InvalidQuote);
        assert_eq!(err.message, "Quote amount is zero");
        assert!(err.context.is_none());
    }

    #[test]
    fn test_with_context() {
        let err = AnchorKitError::with_context(
            ErrorCode::ValidationError,
            "Schema mismatch",
            "field: transaction_id",
        );
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.message, "Schema mismatch");
        assert_eq!(err.context, Some(String::from("field: transaction_id")));
    }

    #[test]
    fn test_named_constructors() {
        assert_eq!(
            AnchorKitError::already_initialized().code,
            ErrorCode::AlreadyInitialized
        );
        assert_eq!(
            AnchorKitError::attestor_already_registered().code,
            ErrorCode::AttestorAlreadyRegistered
        );
        assert_eq!(
            AnchorKitError::attestor_not_registered().code,
            ErrorCode::AttestorNotRegistered
        );
        assert_eq!(
            AnchorKitError::unauthorized_attestor().code,
            ErrorCode::UnauthorizedAttestor
        );
        assert_eq!(
            AnchorKitError::invalid_timestamp().code,
            ErrorCode::InvalidTimestamp
        );
        assert_eq!(
            AnchorKitError::replay_attack().code,
            ErrorCode::ReplayAttack
        );
        assert_eq!(
            AnchorKitError::invalid_quote().code,
            ErrorCode::InvalidQuote
        );
        assert_eq!(
            AnchorKitError::invalid_service_type().code,
            ErrorCode::InvalidServiceType
        );
        assert_eq!(
            AnchorKitError::invalid_transaction_intent().code,
            ErrorCode::InvalidTransactionIntent
        );
        assert_eq!(AnchorKitError::stale_quote().code, ErrorCode::StaleQuote);
        assert_eq!(
            AnchorKitError::compliance_not_met().code,
            ErrorCode::ComplianceNotMet
        );
        assert_eq!(
            AnchorKitError::invalid_endpoint_format().code,
            ErrorCode::InvalidEndpointFormat
        );
        assert_eq!(
            AnchorKitError::no_quotes_available().code,
            ErrorCode::NoQuotesAvailable
        );
        assert_eq!(
            AnchorKitError::services_not_configured().code,
            ErrorCode::ServicesNotConfigured
        );
        assert_eq!(
            AnchorKitError::invalid_sep10_token().code,
            ErrorCode::InvalidSep10Token
        );
        assert_eq!(
            AnchorKitError::cache_expired().code,
            ErrorCode::CacheExpired
        );
        assert_eq!(
            AnchorKitError::cache_not_found().code,
            ErrorCode::CacheNotFound
        );
        assert_eq!(
            AnchorKitError::audit_log_max_size_invalid().code,
            ErrorCode::AuditLogMaxSizeInvalid
        );
        assert_eq!(
            AnchorKitError::unauthorized_propose_admin().code,
            ErrorCode::UnauthorizedProposeAdmin
        );
        assert_eq!(
            AnchorKitError::no_pending_admin().code,
            ErrorCode::NoPendingAdmin
        );
        assert_eq!(
            AnchorKitError::not_pending_admin().code,
            ErrorCode::NotPendingAdmin
        );
    }

    #[test]
    fn test_validation_error_has_context() {
        let err = AnchorKitError::validation_error("missing field: status");
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.context, Some(String::from("missing field: status")));
    }

    #[test]
    fn test_error_code_default_messages_are_non_empty() {
        let codes = [
            ErrorCode::AlreadyInitialized,
            ErrorCode::PendingAdminAlreadyExists,
            ErrorCode::NoPendingAdmin,
            ErrorCode::NotPendingAdmin,
            ErrorCode::InvalidStrategy,
            ErrorCode::AttestorAlreadyRegistered,
            ErrorCode::AttestorNotRegistered,
            ErrorCode::UnauthorizedAttestor,
            ErrorCode::InvalidTimestamp,
            ErrorCode::ReplayAttack,
            ErrorCode::InvalidQuote,
            ErrorCode::InvalidServiceType,
            ErrorCode::InvalidTransactionIntent,
            ErrorCode::StaleQuote,
            ErrorCode::ComplianceNotMet,
            ErrorCode::InvalidEndpointFormat,
            ErrorCode::NoQuotesAvailable,
            ErrorCode::ServicesNotConfigured,
            ErrorCode::ValidationError,
            ErrorCode::RateLimitExceeded,
            ErrorCode::NotInitialized,
            ErrorCode::AttestationNotFound,
            ErrorCode::InvalidSep10Token,
            ErrorCode::StorageCorrupted,
            ErrorCode::CacheExpired,
            ErrorCode::CacheNotFound,
            ErrorCode::SessionNotFound,
            ErrorCode::SessionExpired,
            ErrorCode::MissingSigningKey,
            ErrorCode::UnauthorizedProposeAdmin,
            ErrorCode::AttestationLimitReached,
            ErrorCode::AttestorCapExceeded,
            ErrorCode::PathTraversalDetected,
            ErrorCode::InvalidAmount,
            ErrorCode::AttestationRevoked,
            ErrorCode::AttestationExpired,
            ErrorCode::ContractPaused,
            ErrorCode::AdminTransferPending,
            ErrorCode::AuditLogMaxSizeInvalid,
            ErrorCode::QuoteNotFound,
            ErrorCode::EndpointNotSet,
            ErrorCode::AuditLogNotFound,
            ErrorCode::SchemaNotFound,
        ];
        for code in codes {
            assert!(!code.default_message().is_empty());
        }
    }

    #[test]
    fn test_type_alias_error_works() {
        // Ensure backward-compat alias compiles and behaves identically
        let err: Error = AnchorKitError::from_code(ErrorCode::InvalidEndpointFormat);
        assert_eq!(err.code, ErrorCode::InvalidEndpointFormat);
    }

    #[test]
    fn test_errors_are_cloneable_and_comparable() {
        let a = AnchorKitError::from_code(ErrorCode::StaleQuote);
        let b = a.clone();
        assert_eq!(a, b);
    }

    #[test]
    fn test_display_format_without_context() {
        let err = AnchorKitError::new(ErrorCode::RateLimitExceeded, "Rate limit exceeded");
        let formatted = alloc::format!("{}", err);
        assert_eq!(formatted, "[E16] Rate limit exceeded");
    }

    #[test]
    fn test_display_format_with_context() {
        let err = AnchorKitError::with_context(
            ErrorCode::ValidationError,
            "Schema mismatch",
            "field: transaction_id",
        );
        let formatted = alloc::format!("{}", err);
        assert_eq!(formatted, "[E15] Schema mismatch (field: transaction_id)");
    }
}
