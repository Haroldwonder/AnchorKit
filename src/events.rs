// The soroban `#[contracttype]` macro generates a sibling `impl` block with a
// public `spec_xdr()` function that rustc's `missing_docs` lint flags. That
// generated impl cannot carry a doc comment or an item-level `#[allow]` from
// user code, so this module opts out of `missing_docs` (scoped to this file
// only). All hand-written public items here remain documented.
#![allow(missing_docs)]

use soroban_sdk::{
    contracttype, events::Event, Address, Bytes, BytesN, Env, IntoVal, String, Symbol, Topics, Val,
};

/// Typed event wrapper that keeps the exact topics/data encoding of the old
/// `env.events().publish(topics, data)` calls while using the non-deprecated
/// `publish_event` API.
///
/// `topics` here is the full tuple of topic values (including any id that also
/// appears inside `data`), and `data` is encoded exactly like the old API.
pub struct AnchorEvent<T, D> {
    topics: T,
    data: D,
}

impl<T, D> AnchorEvent<T, D> {
    /// Builds an event from its topic tuple and data payload.
    pub fn new(topics: T, data: D) -> Self {
        Self { topics, data }
    }
}

impl<T, D> Event for AnchorEvent<T, D>
where
    T: Topics,
    D: IntoVal<Env, Val>,
{
    /// Returns the event's topics, encoded as XDR values.
    fn topics(&self, env: &Env) -> soroban_sdk::Vec<Val> {
        self.topics.into_val(env)
    }

    /// Returns the event's data payload, encoded as an XDR value.
    fn data(&self, env: &Env) -> Val {
        self.data.into_val(env)
    }
}

#[contracttype]
#[derive(Clone)]
pub struct SessionCreatedEvent {
    pub session_id: u64,
    pub initiator: Address,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct QuoteCancelledEvent {
    pub quote_id: u64,
    pub anchor: Address,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct QuoteSubmitEvent {
    pub quote_id: u64,
    pub anchor: Address,
    pub base_asset: String,
    pub quote_asset: String,
    pub rate: u64,
    pub valid_until: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct QuoteReceivedEvent {
    pub quote_id: u64,
    pub receiver: Address,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct AuditLogEvent {
    pub log_id: u64,
    pub session_id: u64,
    pub operation_index: u64,
    pub operation_type: String,
    pub status: String,
}

#[contracttype]
#[derive(Clone)]
pub struct AttestEvent {
    pub subject: Address,
    pub payload_hash: Bytes,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct AuditLogPruned {
    pub pruned_count: u64,
    pub new_offset: u64,
}

/// Emitted when an attestor's endpoint is updated by the admin.
#[contracttype]
#[derive(Clone)]
pub struct EndpointUpdated {
    /// The attestor whose endpoint changed.
    pub attestor: Address,
    /// New endpoint URL for the attestor.
    pub endpoint: String,
}

/// Emitted when an anchor is deactivated due to repeated endpoint failures.
#[contracttype]
#[derive(Clone)]
pub struct AnchorDeactivated {
    /// The anchor that was deactivated.
    pub anchor: Address,
    /// Number of consecutive endpoint failures observed.
    pub failure_count: u32,
    /// Configured failure threshold that triggered deactivation.
    pub threshold: u32,
}

/// Emitted when an admin resets an attestor's rate limit counters.
#[contracttype]
#[derive(Clone)]
pub struct RateLimitReset {
    /// The attestor whose rate limits were reset.
    pub attestor: Address,
    /// The admin who performed the reset.
    pub admin: Address,
    /// Ledger timestamp when the reset occurred.
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct RateLimitWindowReset {
    pub attestor: Address,
    pub window_start: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct RoutingDecisionEvent {
    pub anchor: Address,
    pub strategy: String,
    pub quote_id: u64,
    pub ledger_sequence: u32,
}

#[contracttype]
#[derive(Clone)]
pub struct QuoteExpiredEvent {
    pub anchor: Address,
    pub quote_id: u64,
    pub valid_until: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct AttestationRevoked {
    pub attestation_id: u64,
    pub issuer: Address,
    pub timestamp: u64,
}

/// Emitted when the issuing attestor extends an attestation's expiry (#1513).
#[contracttype]
#[derive(Clone)]
pub struct AttestationExpiryExtended {
    pub attestation_id: u64,
    pub issuer: Address,
    pub old_expires_at: Option<u64>,
    pub new_expires_at: u64,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct AdminTransferred {
    pub old_admin: Address,
    pub new_admin: Address,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct AdminTransferCancelled {
    pub admin: Address,
    pub cancelled_proposed: Address,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct ContractPaused {
    pub admin: Address,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct ContractUnpaused {
    pub admin: Address,
    pub timestamp: u64,
}

// ---------------------------------------------------------------------------
// #1361 – Admin governance events (previously silent)
// ---------------------------------------------------------------------------

/// Emitted by `suspend_attestor` (#1570).
#[contracttype]
#[derive(Clone)]
pub struct AttestorSuspended {
    pub attestor: Address,
    pub admin: Address,
    pub timestamp: u64,
}

/// Emitted by `unsuspend_attestor` (#1570).
#[contracttype]
#[derive(Clone)]
pub struct AttestorUnsuspended {
    pub attestor: Address,
    pub admin: Address,
    pub timestamp: u64,
}

/// Emitted by `set_health_failure_threshold`.
#[contracttype]
#[derive(Clone)]
pub struct HealthThresholdSet {
    pub threshold: u32,
    pub timestamp: u64,
}

/// Emitted by `update_health_status` on every update (the deactivation path
/// additionally emits `AnchorDeactivated`).
#[contracttype]
#[derive(Clone)]
pub struct HealthStatusUpdated {
    pub anchor: Address,
    pub latency_ms: u64,
    pub failure_count: u32,
    pub availability_percent: u32,
    pub timestamp: u64,
}

/// Emitted by `set_anchor_metadata`.
#[contracttype]
#[derive(Clone)]
pub struct AnchorMetadataSet {
    pub anchor: Address,
    pub reputation_score: u32,
    pub uptime_percentage: u32,
    pub is_active: bool,
    pub timestamp: u64,
}

/// Emitted by `upgrade` after the contract WASM has been replaced.
#[contracttype]
#[derive(Clone)]
pub struct ContractUpgraded {
    /// Contract version before the upgrade.
    pub old_version: u32,
    /// Contract version after the upgrade (`old_version + 1`).
    pub new_version: u32,
    /// Hash of the installed WASM the contract now runs.
    pub new_wasm_hash: BytesN<32>,
    pub timestamp: u64,
}

/// Emitted by `set_anchor_jurisdiction`.
#[contracttype]
#[derive(Clone)]
pub struct AnchorJurisdictionSet {
    pub anchor: Address,
    /// `None` means the jurisdiction was cleared.
    pub jurisdiction: Option<String>,
    pub timestamp: u64,
}

/// Emitted by `cache_metadata`.
#[contracttype]
#[derive(Clone)]
pub struct MetadataCached {
    pub anchor: Address,
    pub ttl_seconds: u64,
    pub timestamp: u64,
}

/// Emitted by `cache_capabilities`.
#[contracttype]
#[derive(Clone)]
pub struct CapabilitiesCached {
    pub anchor: Address,
    pub ttl_seconds: u64,
    pub timestamp: u64,
}

/// Emitted by `upsert_sep10_verifying_key` and `add_sep10_verifying_key`.
#[contracttype]
#[derive(Clone)]
pub struct Sep10KeyAdded {
    pub issuer: Address,
    pub timestamp: u64,
}

/// Emitted by `remove_sep10_verifying_key`.
#[contracttype]
#[derive(Clone)]
pub struct Sep10KeyRemoved {
    pub issuer: Address,
    pub timestamp: u64,
}

/// Emitted by `set_credential_policy`.
#[contracttype]
#[derive(Clone)]
pub struct CredentialPolicySet {
    pub attestor: Address,
    pub rotation_interval_seconds: u64,
    pub require_encryption: bool,
    pub timestamp: u64,
}

/// Emitted by `store_encrypted_credential`.
#[contracttype]
#[derive(Clone)]
pub struct CredentialStored {
    pub attestor: Address,
    pub credential_type: Symbol,
    pub expires_at: u64,
    pub timestamp: u64,
}

/// Emitted by `rotate_credential`.
#[contracttype]
#[derive(Clone)]
pub struct CredentialRotated {
    pub attestor: Address,
    pub credential_type: Symbol,
    pub expires_at: u64,
    pub timestamp: u64,
}

/// Emitted by `update_rate_limit_config` (global config change).
#[contracttype]
#[derive(Clone)]
pub struct RateLimitConfigUpdated {
    pub timestamp: u64,
}

/// Emitted by `set_attestor_rate_limit` (per-attestor override).
#[contracttype]
#[derive(Clone)]
pub struct AttestorRateLimitSet {
    pub attestor: Address,
    pub timestamp: u64,
}

// ---------------------------------------------------------------------------
// #1514 – Attestation payload schema registry events
// ---------------------------------------------------------------------------

/// Emitted when an admin registers or updates a payload schema.
#[contracttype]
#[derive(Clone)]
pub struct SchemaRegistered {
    pub schema_id: Symbol,
    pub admin: Address,
    pub timestamp: u64,
}

/// Emitted when an admin removes a payload schema from the registry.
#[contracttype]
#[derive(Clone)]
pub struct SchemaRemoved {
    pub schema_id: Symbol,
    pub admin: Address,
    pub timestamp: u64,
}

/// Emitted by the admin config setters (#1566) so monitors can see the
/// previous value alongside the new one.
#[contracttype]
#[derive(Clone)]
pub struct MaxPageSizeUpdated {
    pub old: u32,
    pub new: u32,
    pub admin: Address,
}

#[contracttype]
#[derive(Clone)]
pub struct ReplayWindowUpdated {
    pub old: u64,
    pub new: u64,
    pub admin: Address,
}

#[contracttype]
#[derive(Clone)]
pub struct ClockSkewUpdated {
    pub old: u64,
    pub new: u64,
    pub admin: Address,
}

/// Emitted by `reactivate_anchor` (#1564).
#[contracttype]
#[derive(Clone)]
pub struct AnchorReactivated {
    pub anchor: Address,
    pub timestamp: u64,
}

/// Emitted by `remove_anchor` (#1564/#1565).
#[contracttype]
#[derive(Clone)]
pub struct AnchorRemoved {
    pub anchor: Address,
    pub timestamp: u64,
}
