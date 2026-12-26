//! AnchorKit: a Soroban attestation ledger plus off-chain anchor (SEP) helpers.
//!
//! The on-chain contract records attestations, manages attestors and enforces
//! SEP-10 JWT checks, rate limits and admin controls. The off-chain SDK layer
//! talks to Stellar anchors over SEP-6/12/31/38 with typed responses,
//! validation, retry/backoff and transaction-state tracking.
#![no_std]
#![warn(missing_docs)]

extern crate alloc;

/// Soroban contract implementing the AnchorKit attestation ledger.
///
/// Provides attestation recording, attestor registration/revocation,
/// SEP-10 JWT verification, rate limiting, replay-window protection and
/// admin/pause controls.
mod contract;
/// Deterministic payload hashing for attestation signatures.
mod deterministic_hash;
/// Anchor domain and endpoint URL validation.
mod domain_validator;
/// Error types for AnchorKit.
///
/// All errors are represented as [`AnchorKitError`], a unified base error type
/// carrying a [`code`](AnchorKitError::code), [`message`](AnchorKitError::message),
/// and optional [`context`](AnchorKitError::context).
///
/// The [`ErrorCode`] enum enumerates every distinct error kind. Use the
/// provided constructor helpers (e.g. [`AnchorKitError::already_initialized`])
/// to build errors without touching raw codes.
///
/// ## no-std / WASM builds
///
/// When compiled without the `std` feature (e.g. for Soroban WASM), heap
/// allocation via `alloc::string::String` is unavailable on the hot path.
/// In that case `AnchorKitError` stores only an `ErrorCode` discriminant and
/// a static message, and falls back to a code-only representation.
mod errors;
/// Contract events emitted by `AnchorKitContract`.
///
/// Events are published through `env.events().publish(...)` and mirror every
/// state mutation so off-chain indexers can react to attestation, session,
/// rate-limit and admin changes.
mod events;
/// Per-attestor rate limiting for attestation submissions.
///
/// Implements sliding-window counters stored in contract persistent storage
/// so the same window is observed across transactions.
mod rate_limiter;
/// Response schema validation for AnchorKit API responses.
///
/// Validates that anchor API responses contain all required fields before
/// returning them to the SDK consumer. Throws [`Error::ValidationError`] on mismatch.
mod response_validator;
/// Retry configuration for off-chain anchor requests.
///
/// Implements exponential backoff with a cap, jitter and a retryable-error
/// predicate used by the transport layer.
mod retry;
/// SDK configuration (network, timeout, retries, default anchor).
#[cfg(feature = "std")]
mod sdk_config;
/// SEP-10 JWT verification. `no_std`-compatible: the contract depends on it.
mod sep10_jwt;
/// SEP-12 KYC customer client.
#[cfg(feature = "std")]
mod sep12;
/// SEP-31 cross-border payment client.
#[cfg(feature = "std")]
mod sep31;
/// SEP-38 quote client.
#[cfg(feature = "std")]
mod sep38;
/// SEP-6 deposit/withdrawal client.
#[cfg(feature = "std")]
mod sep6;
/// Typed storage keys for all contract state.
///
/// Using an enum prevents typos in raw string literals and makes every
/// storage access site self-documenting.
mod storage;
/// Transaction state tracking for long-lived flows.
mod transaction_state_tracker;
/// Transport abstraction for anchor communication, with a mock implementation.
#[cfg(feature = "std")]
pub mod transport;
/// SEP-6 response types and canonical helpers.
///
/// Merges the raw SEP-6 response shapes with the validated, SDK-friendly
/// types re-exported from this crate.
mod types;
/// Signature verification for SEP-6/24/31 anchor callbacks.
#[cfg(feature = "std")]
mod webhook;

/// Unified error type for AnchorKit.
///
/// Every error carries a stable [`ErrorCode`](AnchorKitError::code), a human
/// readable message and optional context. Prefer the constructor helpers
/// over building errors directly.
pub use errors::{AnchorKitError, ErrorCode};

/// Lower-level error wrapper used by the off-chain SDK layer.
pub use errors::Error;

/// Per-attestor rate limiter with sliding-window counters.
pub use rate_limiter::{RateLimitConfig, RateLimitState, RateLimitStatus, RateLimiter};

/// Validators for anchor API responses.
pub use response_validator::{
    validate_anchor_info_response, validate_deposit_response, validate_quote_response,
    validate_withdraw_response, AnchorInfoResponse, QuoteResponse,
};

/// Retry-with-backoff helpers for transient anchor API failures.
pub use retry::{is_retryable, retry_with_backoff, RetryConfig, RetryErrorCode};

/// Deterministic payload hashing for attestation signatures.
pub use deterministic_hash::{compute_payload_hash, verify_payload_hash};

/// Stellar.toml / SEP-1 domain validation.
pub use domain_validator::{validate_anchor_domain, validate_anchor_domain_batch};

pub use sep10_jwt::base64url_decode;

#[cfg(feature = "std")]
pub use sep12::{
    CustomerField, CustomerResponse, CustomerStatus, MockSep12Transport, RawCustomerResponse,
    Sep10Auth, Sep12Client, Sep12Request, Sep12Response, Sep12Transport,
};
#[cfg(feature = "std")]
pub use sep31::{
    get_sep31_info, get_sep31_transaction, handle_sep31_http_status, initiate_sep31_transaction,
    set_sep31_callback, update_sep31_transaction, RawSep31Asset, RawSep31CallbackRequest,
    RawSep31Field, RawSep31InfoResponse, RawSep31TransactionRequest, RawSep31TransactionResponse,
    RawSep31TransactionStatusResponse, RawSep31UpdateRequest, Sep31Asset, Sep31Field,
    Sep31InfoResponse, Sep31TransactionResponse, Sep31TransactionStatus,
    Sep31TransactionStatusResponse,
};
#[cfg(feature = "std")]
pub use sep38::{
    get_sep38_info, get_sep38_price, get_sep38_prices, handle_sep38_http_status, post_sep38_quote,
    sep38_quote_to_contract_quote, RawDeliveryMethod, RawFeeDetail, RawSep38Asset, RawSep38Fee,
    RawSep38InfoResponse, RawSep38Price, RawSep38PriceResponse, RawSep38PricesResponse,
    RawSep38QuoteResponse, Sep38Asset, Sep38DeliveryMethod, Sep38Fee, Sep38FeeDetail,
    Sep38InfoResponse, Sep38Price, Sep38PriceResponse, Sep38PricesResponse, Sep38QuoteResponse,
};
/// SEP-6 deposit/withdrawal exchange helpers.
#[cfg(feature = "std")]
pub use sep6::{
    deposit_exchange,
    fetch_transaction_status,
    get_fee_estimate,
    get_transaction_status,
    get_transactions,
    initiate_deposit,
    initiate_withdrawal,
    list_transactions,
    signing_key_bytes,
    validate_amount,
    withdraw_exchange,
    AnchorFeeData,
    AssetLimits,
    DepositExchangeResponse,
    DepositResponse as Sep6DepositResponse,
    FeeEstimate,
    FeeOperation,
    FeeSchedule,
    RawDepositExchangeRequest,
    RawDepositResponse,
    RawSep6AssetEntry,
    RawSep6DepositInfo,
    RawSep6Field,
    RawSep6InfoResponse,
    RawSep6WithdrawInfo,
    RawTransactionListRequest,
    RawTransactionResponse,
    RawWithdrawExchangeResponse,
    RawWithdrawalResponse,
    Sep6AssetInfo,
    Sep6Field,
    Sep6InfoResponse,
    Sep6OperationFields,
    TransactionFilters,
    TransactionKind,
    // SEP-6 responses use their own status enum (includes anchor-specific
    // states such as `PendingStellar`), so expose it under a distinct name
    // instead of clashing with the canonical `types::TransactionStatus`.
    TransactionStatus as Sep6TransactionStatus,
    TransactionStatusResponse,
};

/// Anchor transport trait, its request/response types and the mock transport.
#[cfg(feature = "std")]
pub use transport::{AnchorTransport, MockTransport, TransportRequest, TransportResponse};

/// Payload types carried by [`TransportResponse`].
#[cfg(feature = "std")]
pub use types::{HealthStatus, Quote};

/// Anchor callback (webhook) signature verification.
#[cfg(feature = "std")]
pub use webhook::{verify_anchor_callback, verify_anchor_callback_at, CallbackError};

/// SDK configuration types.
#[cfg(feature = "std")]
pub use sdk_config::{Network, SdkConfig};

/// Canonical SEP-6 response types.
pub use types::{DepositResponse, TransactionStatus, WithdrawalResponse};

/// Stateful session used by the off-chain SDK.
pub use types::Session;

pub use contract::{
    attestation_signing_digest, get_admin, get_attestation_count, get_endpoint, set_endpoint,
    AnchorKitContract, Attestation, AttestationInput, AttestationSchema,
};
pub use events::EndpointUpdated;
/// Anchor metadata and routing request types.
pub use types::{AnchorMetadata, RoutingOptions, RoutingRequest};

/// Transaction state tracking for long-lived off-chain flows.
pub use transaction_state_tracker::{
    StateTransition, TransactionState, TransactionStateRecord, TransactionStateTracker,
};

// Generated contract client, re-exported for the criterion benchmark suite
// (`benches/`, issue #738) which drives the contract through the Soroban test
// harness as an external consumer of this crate.
pub use contract::AnchorKitContractClient;

#[cfg(test)]
mod request_id_tests;

#[cfg(test)]
mod tracing_span_tests;

#[cfg(test)]
mod webhook_middleware_tests;

#[cfg(test)]
mod session_tests;

#[cfg(test)]
mod contract_tests;

#[cfg(test)]
mod is_initialized_tests;

#[cfg(test)]
mod close_session_tests;

#[cfg(test)]
mod pause_tests;

#[cfg(test)]
mod anchor_info_discovery_tests;

#[cfg(test)]
mod sep10_test_util;

#[cfg(test)]
mod sep10_contract_tests;

#[cfg(test)]
mod routing_tests;

#[cfg(test)]
mod attestor_suspension_tests;
#[cfg(test)]
mod get_attestation_tests;
#[cfg(test)]
mod quote_lifecycle_tests;
#[cfg(all(test, feature = "proptest-tests"))]
mod routing_property_tests;
#[cfg(test)]
mod routing_score_tests;

#[cfg(test)]
mod deterministic_hash_snapshot_tests {
    // Snapshot tests live inside deterministic_hash module itself.
    // This module exists to satisfy the test_snapshots/deterministic_hash_tests path.
}

// Snapshot path note: anchor_info_discovery_tests uses an inner module of the
// same name, so Soroban writes snapshots to
//   test_snapshots/anchor_info_discovery_tests/anchor_info_discovery_tests/
// The previously existing test_snapshots/anchor_info_discovery/tests/ directory
// was generated under an older module layout and has been removed.

#[cfg(test)]
mod capability_detection_tests;

// Issue #1513 – issuer-only attestation expiry extension.
#[cfg(test)]
mod extend_expiry_tests;

// Issue #1512 — batch revocation parity with the single-attestation path.
#[cfg(test)]
mod batch_revoke_tests;

#[cfg(test)]
mod anchor_health_score_tests;

#[cfg(test)]
mod metadata_cache_tests;

#[cfg(test)]
mod audit_log_offset_tests;

#[cfg(test)]
mod contract_config_tests;

#[cfg(test)]
mod payload_hash_vectors_tests;

#[cfg(test)]
mod attestor_endpoint_tests;

#[cfg(test)]
mod contract_health_tests;

#[cfg(test)]
mod new_features_tests;

#[cfg(test)]
mod issue_1355_1362_1364_tests;

#[cfg(test)]
mod compute_payload_hash_tests;

#[cfg(test)]
mod credential_storage_tests;

#[cfg(test)]
mod replay_window_tests;

#[cfg(all(test, feature = "std"))]
mod sdk_config_tests;

#[cfg(test)]
mod schema_registry_tests;

#[cfg(test)]
mod attestor_cap_batch_tests;

#[cfg(test)]
mod transaction_state_tracker_tests;

#[cfg(test)]
mod streaming_flow_tests;

#[cfg(test)]
mod typed_distribution_separation_tests;

#[cfg(test)]
mod session_expiry_error_tests;

#[cfg(test)]
mod attestation_pagination_tests;

// Issue #959 – Holder pagination edge cases (empty, exact, partial, out-of-range).
#[cfg(test)]
mod holder_pagination_tests;

// Issue #958 – Forced-transfer audit record integrity.
#[cfg(test)]
mod forced_transfer_audit_tests;

// Issue #956 – Rent vs capital claim separation regression.
