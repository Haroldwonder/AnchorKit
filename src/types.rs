// The soroban `#[contracttype]` / `#[contracterror]` macros generate a sibling
// `impl` block with a public `spec_xdr()` function that rustc's `missing_docs`
// lint flags. That generated impl cannot carry a doc comment or an item-level
// `#[allow]` from user code, so this module opts out of `missing_docs` (scoped
// to this file only). All hand-written public items here remain documented.
#![allow(missing_docs)]
use crate::rate_limiter::RateLimitConfig;
use soroban_sdk::{contracttype, Address, Bytes, String, Symbol, Vec};
extern crate alloc;
use alloc::string::String as AllocString;

// ---------------------------------------------------------------------------
// SEP-6 Response types (canonical, merged from sep6.rs and response_validator.rs)
// ---------------------------------------------------------------------------

/// Normalized status values across all SEP-6 anchors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransactionStatus {
    /// Transaction accepted but not yet processed.
    Pending,
    /// Anchor is waiting for more information from the user.
    Incomplete,
    /// Waiting on an external system (e.g. the bank) outside the anchor.
    PendingExternal,
    /// Anchor itself is processing the transaction.
    PendingAnchor,
    /// Waiting for the user to establish a Stellar trustline.
    PendingTrust,
    /// Waiting for an action from the user.
    PendingUser,
    /// Waiting for the user's transfer to be started.
    PendingUserTransferStart,
    /// Transaction settled successfully.
    Completed,
    /// Funds were returned to the sender.
    Refunded,
    /// Transaction window closed without completion.
    Expired,
    /// Unrecoverable anchor-side failure.
    Error,
    /// Status string not recognised by this enum, kept verbatim.
    Unknown(AllocString),
}

impl TransactionStatus {
    /// Parses a SEP-6 status string, falling back to [`TransactionStatus::Unknown`].
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "pending_external" => Self::PendingExternal,
            "pending_anchor" => Self::PendingAnchor,
            "pending_trust" => Self::PendingTrust,
            "pending_user" => Self::PendingUser,
            "pending_user_transfer_start" => Self::PendingUserTransferStart,
            "completed" => Self::Completed,
            "refunded" => Self::Refunded,
            "expired" => Self::Expired,
            "incomplete" => Self::Incomplete,
            "pending" => Self::Pending,
            "error" => Self::Error,
            _ => Self::Unknown(AllocString::from(s)),
        }
    }

    /// Returns the canonical SEP-6 string for this status.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Pending => "pending",
            Self::Incomplete => "incomplete",
            Self::PendingExternal => "pending_external",
            Self::PendingAnchor => "pending_anchor",
            Self::PendingTrust => "pending_trust",
            Self::PendingUser => "pending_user",
            Self::PendingUserTransferStart => "pending_user_transfer_start",
            Self::Completed => "completed",
            Self::Refunded => "refunded",
            Self::Expired => "expired",
            Self::Error => "error",
            Self::Unknown(s) => s.as_str(),
        }
    }

    /// Returns `true` if this status represents a terminal (non-retryable) state.
    ///
    /// Terminal statuses are those where no further state transitions are expected:
    /// - `Completed` — transaction settled successfully
    /// - `Refunded`  — funds returned to sender
    /// - `Expired`   — transaction window closed
    /// - `Error`     — unrecoverable anchor-side failure
    ///
    /// All pending and incomplete variants return `false` since they may still
    /// progress to a final state.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Refunded | Self::Expired | Self::Error
        )
    }
}

/// Canonical merged DepositResponse combining fields from sep6 normalization and response validation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DepositResponse {
    /// Unique transaction ID assigned by the anchor.
    pub transaction_id: AllocString,
    /// How the user should send funds (from sep6 normalization).
    pub how: Option<AllocString>,
    /// Optional extra instructions from the anchor (from sep6 normalization).
    pub extra_info: Option<AllocString>,
    /// Deposit address provided by the anchor (from response validation).
    pub deposit_address: Option<AllocString>,
    /// Minimum deposit amount (in asset units), if provided.
    pub min_amount: Option<u64>,
    /// Maximum deposit amount (in asset units), if provided.
    pub max_amount: Option<u64>,
    /// Fee charged for the deposit, if provided.
    pub fee_fixed: Option<u64>,
    /// Percentage fee charged for the deposit in basis points.
    pub fee_percent: Option<u32>,
    /// Expiration time of the deposit address (from response validation).
    pub expires_at: Option<u64>,
    /// Current status of the transaction.
    pub status: TransactionStatus,
}

/// Canonical merged WithdrawalResponse combining fields from sep6 normalization and response validation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalResponse {
    /// Unique transaction ID assigned by the anchor.
    pub transaction_id: AllocString,
    /// Stellar account the user should send funds to.
    pub account_id: Option<AllocString>,
    /// Destination bank/wallet account for the off-chain withdrawal, if provided.
    pub dest_account_id: Option<AllocString>,
    /// Optional memo to attach to the Stellar payment.
    pub memo: Option<AllocString>,
    /// Optional memo type (`text`, `id`, `hash`).
    pub memo_type: Option<AllocString>,
    /// Minimum withdrawal amount (in asset units), if provided.
    pub min_amount: Option<u64>,
    /// Maximum withdrawal amount (in asset units), if provided.
    pub max_amount: Option<u64>,
    /// Fee charged for the withdrawal, if provided.
    pub fee_fixed: Option<u64>,
    /// Percentage fee charged for the withdrawal in basis points.
    pub fee_percent: Option<u32>,
    /// Estimated completion time (from response validation).
    pub estimated_completion: Option<u64>,
    /// Current status of the transaction.
    pub status: TransactionStatus,
}

// ---------------------------------------------------------------------------
// Service constants
// ---------------------------------------------------------------------------

pub const SERVICE_DEPOSITS: u32 = 1;
pub const SERVICE_WITHDRAWALS: u32 = 2;
pub const SERVICE_QUOTES: u32 = 3;
pub const SERVICE_KYC: u32 = 4;
pub const SERVICE_EXCHANGE_QUOTES: u32 = 5;

/// Typed representation of a service capability an anchor can support.
///
/// Each variant maps to a stable `u32` discriminant stored on-chain.
/// Use [`ServiceType::as_u32`] to convert before passing to contract functions.
///
/// Only exercised by tests today, so it is allowed to look unused in normal builds.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, PartialEq)]
pub enum ServiceType {
    Deposits,
    Withdrawals,
    Quotes,
    // Acronym kept as-is because out-of-scope tests refer to `ServiceType::KYC`.
    #[allow(clippy::upper_case_acronyms)]
    KYC,
    ExchangeQuotes,
}

#[cfg_attr(not(test), allow(dead_code))]
impl ServiceType {
    /// Maps the variant to its on-chain `u32` discriminant.
    pub fn as_u32(&self) -> u32 {
        match self {
            ServiceType::Deposits => SERVICE_DEPOSITS,
            ServiceType::Withdrawals => SERVICE_WITHDRAWALS,
            ServiceType::Quotes => SERVICE_QUOTES,
            ServiceType::KYC => SERVICE_KYC,
            ServiceType::ExchangeQuotes => SERVICE_EXCHANGE_QUOTES,
        }
    }
}

// ---------------------------------------------------------------------------
// Core types
// ---------------------------------------------------------------------------

/// A stateful SDK session that groups related operations under one id.
#[contracttype]
#[derive(Clone)]
pub struct Session {
    /// Monotonic identifier assigned when the session is opened.
    pub session_id: u64,
    /// Account that opened the session.
    pub initiator: Address,
    /// Ledger timestamp (seconds) at which the session was opened.
    pub created_at: u64,
    // NOTE: No per-session nonce field. Replay protection for attestations is
    // provided by the payload-hash Used marker in the attestation flow, which
    // is entirely independent of sessions. Adding a nonce here without a
    // corresponding "echo-back and increment" check on every session-scoped
    // call would be decorative and misleading, so the field is intentionally
    // absent.
    /// Number of operations recorded under this session.
    pub operation_count: u64,
    /// Ledger timestamp (seconds) after which the session is no longer valid.
    pub expires_at: u64,
}

/// An anchor price quote for a currency pair.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    /// Unique identifier for this quote.
    pub quote_id: u64,
    /// Anchor that issued the quote.
    pub anchor: Address,
    /// Asset being sold, as a Stellar asset code.
    pub base_asset: String,
    /// Asset being bought, as a Stellar asset code.
    pub quote_asset: String,
    /// Exchange rate between `base_asset` and `quote_asset`.
    pub rate: u64,
    /// Fee in basis points (bps), where 10,000 bps equals 100%.
    pub fee_percentage: u32,
    /// Minimum amount accepted for this quote.
    pub minimum_amount: u64,
    /// Maximum amount accepted for this quote.
    pub maximum_amount: u64,
    /// Unix timestamp (seconds) after which the quote is no longer valid.
    pub valid_until: u64,
}

/// A single recorded SDK operation within a session.
#[contracttype]
#[derive(Clone)]
pub struct OperationContext {
    /// Session this operation belongs to.
    pub session_id: u64,
    /// Zero-based index of the operation within its session.
    pub operation_index: u64,
    /// Operation kind, e.g. `"attestation"` or `"deposit"`.
    pub operation_type: String,
    /// Ledger timestamp (seconds) at which the operation ran.
    pub timestamp: u64,
    /// Operation status string, e.g. `"success"` or `"failed"`.
    pub status: String,
    /// Human-readable outcome, e.g. `"attestation_id=42"`.
    pub result_summary: String,
    /// Error code captured for failed operations; `None` on success.
    pub error_code: Option<u32>,
    /// Number of retry attempts before success (0 for first attempt success).
    pub attempt_number: u32,
}

#[contracttype]
#[derive(Clone)]
pub struct AuditLog {
    /// Monotonic identifier assigned to each audit entry.
    pub log_id: u64,
    /// Session the logged operation belongs to.
    pub session_id: u64,
    /// Account that performed the operation.
    pub actor: Address,
    /// Details of the operation that was recorded.
    pub operation: OperationContext,
}

#[contracttype]
#[derive(Clone)]
pub struct RequestId {
    /// Unique request identifier bytes.
    pub id: Bytes,
    /// Ledger timestamp (seconds) when the request was created.
    pub created_at: u64,
}

/// Metadata for a registered attestation payload schema (#1514).
///
/// The registry maps a short `schema_id` to the human-readable name, version
/// and URI of the schema that describes the bytes behind `payload_hash`.
#[contracttype]
#[derive(Clone)]
pub struct AttestationSchema {
    /// Human-readable schema name.
    pub name: String,
    /// Schema version string.
    pub version: String,
    /// URI pointing to the schema definition.
    pub uri: String,
}

/// A signed attestation recorded on-chain by an attestor.
#[contracttype]
#[derive(Clone)]
pub struct Attestation {
    /// Monotonic attestation identifier.
    pub id: u64,
    /// Attestor that issued the attestation.
    pub issuer: Address,
    /// Account the attestation is about.
    pub subject: Address,
    /// Ledger timestamp (seconds) when the attestation was recorded.
    pub timestamp: u64,
    /// Hash of the attested payload.
    pub payload_hash: Bytes,
    /// Issuer signature over `payload_hash`.
    pub signature: Bytes,
    /// Set to `true` when the issuer attestor has been revoked after this
    /// attestation was submitted. Historical attestations are preserved for
    /// audit purposes; callers should treat `issuer_revoked = true` as a
    /// signal that the issuer's authority has been withdrawn.
    pub issuer_revoked: bool,
    /// Optional Unix timestamp (seconds) after which this attestation is
    /// considered expired. `None` means no expiry.
    pub expires_at: Option<u64>,
    /// Optional ID of the registered schema describing the payload. `None`
    /// means the attestation was submitted without schema metadata.
    pub schema_id: Option<Symbol>,
}

/// One page of subject attestations (#1563). `next_cursor` indexes the
/// subject's attestation-ID index and may be passed back as `offset` to fetch
/// the next page, even when revoked/expired entries were skipped.
#[contracttype]
#[derive(Clone)]
pub struct AttestationPage {
    /// Attestations in this page.
    pub attestations: Vec<Attestation>,
    /// Cursor to pass back as `offset` for the next page.
    pub next_cursor: u64,
    /// Whether more attestations exist after this page.
    pub has_more: bool,
}

#[contracttype]
#[derive(Clone)]
pub struct TracingSpan {
    /// Request identifier this span belongs to.
    pub request_id: RequestId,
    /// Operation being traced.
    pub operation: String,
    /// Account that triggered the operation.
    pub actor: Address,
    /// Ledger timestamp (seconds) when the span started.
    pub started_at: u64,
    /// Ledger timestamp (seconds) when the span completed.
    pub completed_at: u64,
    /// Final status of the traced operation.
    pub status: String,
}

#[contracttype]
#[derive(Clone)]
pub struct AnchorServices {
    /// Anchor these services belong to.
    pub anchor: Address,
    /// Service capability discriminants the anchor advertises.
    pub services: Vec<u32>,
}

// ---------------------------------------------------------------------------
// Routing types
// ---------------------------------------------------------------------------

/// Assets and amount submitted for routing.
#[contracttype]
#[derive(Clone)]
pub struct RoutingRequest {
    /// Asset being sold, as a Stellar asset code.
    pub base_asset: String,
    /// Asset being bought, as a Stellar asset code.
    pub quote_asset: String,
    /// Amount to route.
    pub amount: u64,
    /// Operation type discriminant (e.g. `SERVICE_QUOTES`).
    pub operation_type: u32,
}

/// One entry in the ranked list returned by `route_candidates`.
///
/// `score` is higher-is-better for the selected strategy; excluded anchors
/// receive `i64::MIN`. `reason` is `"Eligible"` or names the filter that
/// excluded the anchor (e.g. `"Inactive"`, `"LowReputation"`).
#[contracttype]
#[derive(Clone)]
pub struct RouteCandidate {
    /// Anchor evaluated for routing.
    pub anchor: Address,
    /// Strategy score; higher is better, `i64::MIN` when excluded.
    pub score: i64,
    /// `"Eligible"` or the name of the filter that excluded the anchor.
    pub reason: String,
}

/// Options passed to `route_transaction` to control anchor selection.
///
/// # Strategy
///
/// The `strategy` field is a single-element `Vec<Symbol>` that selects how the
/// best anchor is chosen from all valid candidates. Valid strategy symbols:
///
/// | Symbol                | Behaviour                                                  |
/// |-----------------------|------------------------------------------------------------|
/// | `"LowestFee"`         | Selects the anchor with the lowest `fee_percentage`.       |
/// | `"LowestTotalCost"`   | Lowest percentage fee plus the anchor's fixed SEP-6 fee for the requested amount. |
/// | `"FastestSettlement"` | Selects the anchor with the lowest `average_settlement_time`. |
/// | `"HighestReputation"` | Selects the anchor with the highest `reputation_score`.    |
/// | `"Balanced"`          | Composite scoring: (40_000/fee) + (30_000/time) + (reputation*3000/10000). |
/// | `"Weighted"`          | Selects anchors proportionally based on health score.     |
///
/// **Validation:** `strategy` is required and must contain exactly one symbol.
/// - Passing an empty `Vec` causes the call to panic with `InvalidStrategy`,
///   before any anchor storage is read.
/// - An unrecognised symbol causes the call to panic with `InvalidStrategy`.
///
/// # Other fields
///
/// - `min_reputation` — anchors with a `reputation_score` strictly below this
///   value are excluded before strategy selection. When `min_reputation = 0`,
///   reputation filtering is disabled and all anchors are included regardless
///   of their reputation score.
/// - `max_anchors` — every eligible anchor is ranked by the strategy, so
///   registration order never biases the result. It only narrows the randomised
///   `Weighted` pool to the N healthiest anchors. `0` means no limit.
/// - `require_kyc` — when `true`, only anchors that advertise `SERVICE_KYC`
///   are eligible.
/// - `jurisdiction` — when `Some`, only anchors registered in that region
///   (via `set_anchor_jurisdiction`) are eligible. `None` disables geographic
///   filtering.
/// - `fallback_chain` — ordered list of registered anchors to try if no anchor
///   qualifies in the main pass. Fallback anchors are evaluated with
///   `min_reputation` relaxed (ignored); all other filters still apply and the
///   first qualifying anchor is used. When empty, no fallback is used.
#[contracttype]
#[derive(Clone)]
pub struct RoutingOptions {
    /// Assets and amount to route.
    pub request: RoutingRequest,
    /// Selection strategy; exactly one symbol (see the type docs).
    pub strategy: Vec<soroban_sdk::Symbol>,
    /// Minimum anchor reputation score; `0` disables the filter.
    pub min_reputation: u32,
    /// Maximum anchors to keep in the randomised `Weighted` pool; `0` means no limit.
    pub max_anchors: u32,
    /// When `true`, only anchors advertising `SERVICE_KYC` are eligible.
    pub require_kyc: bool,
    /// When `Some`, only anchors registered in that region are eligible.
    pub jurisdiction: Option<String>,
    /// Registered anchors to try when the main pass yields no candidate.
    pub fallback_chain: Vec<Address>,
}

/// Returns whether an anchor is eligible under the requested jurisdiction filter.
///
/// When `required` is `None`, all anchors pass. Otherwise the anchor must have
/// a stored jurisdiction that exactly matches `required` (case-sensitive ISO code).
pub fn anchor_matches_jurisdiction(
    required: &Option<String>,
    anchor_jurisdiction: &Option<String>,
) -> bool {
    match required {
        None => true,
        Some(req) => anchor_jurisdiction.as_ref().is_some_and(|j| j == req),
    }
}

#[cfg(test)]
mod transaction_status_tests {
    use super::*;

    #[test]
    fn terminal_statuses_are_detected() {
        assert!(TransactionStatus::Completed.is_terminal());
        assert!(TransactionStatus::Refunded.is_terminal());
        assert!(TransactionStatus::Expired.is_terminal());
        assert!(TransactionStatus::Error.is_terminal());
    }

    #[test]
    fn non_terminal_statuses_are_not_terminal() {
        assert!(!TransactionStatus::Pending.is_terminal());
        assert!(!TransactionStatus::Incomplete.is_terminal());
        assert!(!TransactionStatus::PendingExternal.is_terminal());
        assert!(!TransactionStatus::PendingAnchor.is_terminal());
        assert!(!TransactionStatus::PendingTrust.is_terminal());
        assert!(!TransactionStatus::PendingUser.is_terminal());
        assert!(!TransactionStatus::Unknown(alloc::string::String::from("custom")).is_terminal());
    }

    #[test]
    fn roundtrip_from_str_as_str() {
        let cases = [
            "pending",
            "incomplete",
            "pending_external",
            "pending_anchor",
            "pending_trust",
            "pending_user",
            "completed",
            "refunded",
            "expired",
            "error",
        ];
        for s in cases {
            assert_eq!(TransactionStatus::from_str(s).as_str(), s);
        }
    }
}

#[cfg(test)]
mod merged_response_type_tests {
    use super::*;

    #[test]
    fn canonical_response_types_include_merged_fields() {
        let deposit = DepositResponse {
            transaction_id: alloc::string::String::from("txn-123"),
            how: Some(alloc::string::String::from("bank_transfer")),
            extra_info: Some(alloc::string::String::from("follow instructions")),
            deposit_address: Some(alloc::string::String::from("GDEPOSIT...")),
            min_amount: Some(10),
            max_amount: Some(1000),
            fee_fixed: Some(2),
            fee_percent: Some(150),
            expires_at: Some(42),
            status: TransactionStatus::Pending,
        };

        assert_eq!(
            deposit.how,
            Some(alloc::string::String::from("bank_transfer"))
        );
        assert_eq!(
            deposit.deposit_address,
            Some(alloc::string::String::from("GDEPOSIT..."))
        );
        assert_eq!(deposit.expires_at, Some(42));

        let withdrawal = WithdrawalResponse {
            transaction_id: alloc::string::String::from("txn-456"),
            account_id: Some(alloc::string::String::from("GDEST...")),
            dest_account_id: Some(alloc::string::String::from("bank-account-99")),
            memo: Some(alloc::string::String::from("memo-1")),
            memo_type: Some(alloc::string::String::from("id")),
            min_amount: Some(5),
            max_amount: Some(500),
            fee_fixed: Some(1),
            fee_percent: Some(50),
            estimated_completion: Some(99),
            status: TransactionStatus::Completed,
        };

        assert_eq!(
            withdrawal.account_id,
            Some(alloc::string::String::from("GDEST..."))
        );
        assert_eq!(withdrawal.estimated_completion, Some(99));
    }
}

#[cfg(test)]
mod jurisdiction_filter_tests {
    use super::*;
    use soroban_sdk::String;

    fn s(env: &soroban_sdk::Env, v: &str) -> String {
        String::from_str(env, v)
    }

    #[test]
    fn no_filter_accepts_any_anchor_jurisdiction() {
        let env = soroban_sdk::Env::default();
        assert!(anchor_matches_jurisdiction(&None, &None));
        assert!(anchor_matches_jurisdiction(&None, &Some(s(&env, "USA")),));
    }

    #[test]
    fn filter_requires_exact_match() {
        let env = soroban_sdk::Env::default();
        let required = Some(s(&env, "USA"));
        assert!(anchor_matches_jurisdiction(
            &required,
            &Some(s(&env, "USA")),
        ));
        assert!(!anchor_matches_jurisdiction(
            &required,
            &Some(s(&env, "GBR")),
        ));
    }

    #[test]
    fn filter_excludes_anchor_without_jurisdiction() {
        let env = soroban_sdk::Env::default();
        let required = Some(s(&env, "USA"));
        assert!(!anchor_matches_jurisdiction(&required, &None));
    }

    #[test]
    fn filter_is_case_sensitive() {
        let env = soroban_sdk::Env::default();
        let required = Some(s(&env, "USA"));
        assert!(!anchor_matches_jurisdiction(
            &required,
            &Some(s(&env, "usa")),
        ));
    }
}

// ---------------------------------------------------------------------------
// Metadata cache types
// ---------------------------------------------------------------------------

/// Cached metadata and reputation figures for an anchor.
#[contracttype]
#[derive(Clone)]
pub struct AnchorMetadata {
    /// Anchor this metadata describes.
    pub anchor: Address,
    /// Anchor reputation score (higher is better).
    pub reputation_score: u32,
    /// Anchor liquidity score (higher is better).
    pub liquidity_score: u32,
    /// Observed uptime as a percentage (0–100).
    pub uptime_percentage: u32,
    /// Total volume processed, in the anchor's base asset units.
    pub total_volume: u64,
    /// Average settlement time in seconds.
    pub average_settlement_time: u64,
    /// Whether the anchor is currently active.
    pub is_active: bool,
    /// Optional public homepage URL for the anchor (e.g. "https://anchor.example.com").
    pub homepage_url: Option<String>,
}

#[contracttype]
#[derive(Clone)]
pub struct MetadataCache {
    /// Cached anchor metadata.
    pub metadata: AnchorMetadata,
    /// Ledger timestamp (seconds) when the entry was cached.
    pub cached_at: u64,
    /// Time-to-live in seconds before the entry is stale.
    pub ttl_seconds: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct CapabilitiesCache {
    /// URL of the stellar.toml the capabilities were parsed from.
    pub toml_url: String,
    /// Advertised service capability discriminants.
    pub capabilities: Vec<u32>,
    /// Ledger timestamp (seconds) when the entry was cached.
    pub cached_at: u64,
    /// Time-to-live in seconds before the entry is stale.
    pub ttl_seconds: u64,
}

// ---------------------------------------------------------------------------
// Anchor Info Discovery types
// ---------------------------------------------------------------------------

#[contracttype]
#[derive(Clone)]
pub struct AssetInfo {
    /// Asset code (e.g. `"USDC"`).
    pub code: String,
    /// Issuer account of the asset.
    pub issuer: String,
    /// Whether deposits of this asset are enabled.
    pub deposit_enabled: bool,
    /// Whether withdrawals of this asset are enabled.
    pub withdrawal_enabled: bool,
    /// Fixed deposit fee in asset units.
    pub deposit_fee_fixed: u64,
    /// Deposit fee as a percentage.
    pub deposit_fee_percent: u32,
    /// Fixed withdrawal fee in asset units.
    pub withdrawal_fee_fixed: u64,
    /// Withdrawal fee as a percentage.
    pub withdrawal_fee_percent: u32,
    /// Minimum deposit amount.
    pub deposit_min_amount: u64,
    /// Maximum deposit amount.
    pub deposit_max_amount: u64,
    /// Minimum withdrawal amount.
    pub withdrawal_min_amount: u64,
    /// Maximum withdrawal amount.
    pub withdrawal_max_amount: u64,
    /// Number of decimal places for the asset (e.g. 7 for USDC on Stellar).
    /// Parsed from the `significant_decimals` field of stellar.toml; defaults to 7.
    pub decimals: u32,
}

/// Represents a fiat currency supported by an anchor (e.g. USD, EUR).
#[contracttype]
#[derive(Clone)]
pub struct FiatCurrency {
    /// ISO 4217 currency code (e.g. `"USD"`).
    pub code: String,
    /// Human-readable currency name.
    pub name: String,
    /// Whether deposits of this currency are enabled.
    pub deposit_enabled: bool,
    /// Whether withdrawals of this currency are enabled.
    pub withdrawal_enabled: bool,
    /// ISO 3166-1 alpha-3 country code (e.g. "USA", "GBR"). From stellar.toml / SEP-6.
    pub country_code: Option<String>,
    /// Human-readable description of the currency.
    pub desc: Option<String>,
    /// Preferred number of decimal places to display (0–7).
    pub display_decimals: Option<u32>,
}

#[contracttype]
#[derive(Clone)]
pub struct StellarToml {
    /// stellar.toml format version.
    pub version: String,
    /// Stellar network passphrase the anchor operates on.
    pub network_passphrase: String,
    /// Accounts published by the anchor.
    pub accounts: Vec<String>,
    /// The SIGNING_KEY from stellar.toml, used for SEP-10 verification.
    /// `None` when the anchor does not publish a signing key.
    pub signing_key: Option<String>,
    /// Assets supported by this anchor.
    pub currencies: Vec<AssetInfo>,
    /// Fiat currencies supported by this anchor (USD, EUR, etc.).
    pub fiat_currencies: Vec<FiatCurrency>,
    /// SEP-6 transfer server endpoint URL.
    pub transfer_server: String,
    /// SEP-24 interactive transfer server endpoint URL.
    pub transfer_server_sep0024: String,
    /// SEP-12 KYC server endpoint URL.
    pub kyc_server: String,
    /// SEP-10 web authentication endpoint URL.
    pub web_auth_endpoint: String,
    /// Whether the anchor supports claimable balances as a deposit destination.
    /// Sourced from the `CLAIMABLE_BALANCE_SUPPORTED` flag in stellar.toml.
    pub claimable_balance_supported: bool,
}

#[contracttype]
#[derive(Clone)]
pub struct CachedToml {
    /// Cached stellar.toml contents.
    pub toml: StellarToml,
    /// Ledger timestamp (seconds) when the entry was cached.
    pub cached_at: u64,
    /// Time-to-live in seconds before the entry is stale.
    pub ttl_seconds: u64,
}

// ---------------------------------------------------------------------------
// Health monitoring types
// ---------------------------------------------------------------------------

/// A point-in-time health sample for an anchor.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct HealthStatus {
    /// Anchor this health sample is for.
    pub anchor: Address,
    /// Most recent request latency in milliseconds.
    pub latency_ms: u64,
    /// Number of consecutive failed requests.
    pub failure_count: u32,
    /// Observed availability as a percentage (0–100).
    pub availability_percent: u32,
}

// ---------------------------------------------------------------------------
// Credential management types
// ---------------------------------------------------------------------------

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CredentialPolicy {
    pub attestor: Address,
    pub rotation_interval_seconds: u64,
    pub require_encryption: bool,
    pub last_rotated: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredCredential {
    pub attestor: Address,
    pub credential_type: Symbol,
    pub encrypted_value: String,
    pub expires_at: u64,
    pub updated_at: u64,
}

/// Cheap read-only snapshot for uptime checks and the CLI `doctor` command (#1568).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractHealth {
    pub initialized: bool,
    pub paused: bool,
    /// The admin address, or `None` on a contract deployed before the
    /// constructor wrote it (or one whose admin key was removed).
    pub admin: Option<Address>,
    pub attestor_count: u64,
    pub attestation_counter: u64,
    pub session_counter: u64,
    pub contract_version: String,
}

/// All admin-tunable settings in one view, used by the CLI `doctor` (#1567).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractConfig {
    pub max_page_size: u32,
    pub replay_window_seconds: u64,
    pub clock_skew_seconds: u64,
    pub health_failure_threshold: u32,
    pub rate_limit_config: RateLimitConfig,
    pub audit_log_max_size: u64,
    pub attestor_cap: u64,
    pub paused: bool,
}
