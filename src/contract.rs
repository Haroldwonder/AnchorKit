//! Soroban contract implementation for AnchorKit.
//!
//! This module hosts the `AnchorKitContract` entry point and all of its
//! associated types, storage helpers and free functions. It is intentionally
//! private to the crate so the public API surface is the re-exports in
//! [`crate::lib`]; the generated Soroban client is re-exported publicly for
//! downstream consumers.

// The soroban `#[contracttype]` / `#[contracterror]` macros generate a sibling
// `impl` block with a public `spec_xdr()` function that rustc's `missing_docs`
// lint flags. That generated impl cannot carry a doc comment or an item-level
// `#[allow]` from user code, so this module opts out of `missing_docs` (scoped
// to this file only). All hand-written public items here remain documented.
#![allow(missing_docs)]
#![allow(clippy::too_many_arguments)]

use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, symbol_short, Address, Bytes, BytesN,
    Env, String, Symbol, Vec,
};

use crate::deterministic_hash::{compute_payload_hash, verify_payload_hash};
use crate::domain_validator::validate_anchor_domain;
use crate::errors::ErrorCode;
use crate::sep10_jwt;
use crate::storage::{
    key_admin, key_anchor_list, key_attestor_count, key_attestor_list, key_audit_counter,
    key_audit_log_offset, key_clock_skew, key_counter, key_health_threshold, key_quote_counter,
    key_replay_window, key_session_counter, key_total_count, StorageKey,
};

// ---------------------------------------------------------------------------
// Types (re-exported from types module)
// ---------------------------------------------------------------------------

pub use crate::types::{
    AnchorMetadata, AnchorServices, AssetInfo, Attestation, AttestationPage, AttestationSchema,
    AuditLog, CachedToml, CapabilitiesCache, ContractConfig, ContractHealth, CredentialPolicy,
    FiatCurrency, HealthStatus, MetadataCache, OperationContext, Quote, RequestId, RouteCandidate,
    RoutingOptions, RoutingRequest, Session, StellarToml, StoredCredential, TracingSpan,
    SERVICE_DEPOSITS, SERVICE_EXCHANGE_QUOTES, SERVICE_KYC, SERVICE_QUOTES, SERVICE_WITHDRAWALS,
};

/// One attestation payload within a batch submission.
#[contracttype]
#[derive(Clone)]
pub struct AttestationInput {
    /// The subject (issuer) of the attestation.
    pub subject: Address,
    /// Ledger timestamp when the attestation was created.
    pub timestamp: u64,
    /// Hash of the attested payload (32 bytes).
    pub payload_hash: Bytes,
    /// Ed25519 signature over the payload by the attestor.
    pub signature: Bytes,
    /// Optional ID of a registered payload schema (#1514).
    pub schema_id: Option<Symbol>,
}

// ---------------------------------------------------------------------------
// Routing types
// ---------------------------------------------------------------------------

#[contracttype]
#[derive(Clone)]
pub struct RoutingAnchorMeta {
    pub anchor: Address,
    pub reputation_score: u32,
    pub average_settlement_time: u64,
    pub liquidity_score: u32,
    pub uptime_percentage: u32,
    pub total_volume: u64,
    pub is_active: bool,
}

const MIN_TEMP_TTL: u32 = 15; // min_temp_entry_ttl - 1

use crate::events::{
    AdminTransferCancelled,
    AdminTransferred,
    AnchorDeactivated,
    // #1361 – new admin governance events
    AnchorJurisdictionSet,
    AnchorMetadataSet,
    AnchorReactivated,
    AnchorRemoved,
    AttestEvent,
    AttestationExpiryExtended,
    AttestationRevoked,
    AttestorRateLimitSet,
    AttestorSuspended,
    AttestorUnsuspended,
    AuditLogEvent,
    AuditLogPruned,
    CapabilitiesCached,
    ClockSkewUpdated,
    ContractPaused,
    ContractUnpaused,
    ContractUpgraded,
    CredentialPolicySet,
    CredentialRotated,
    CredentialStored,
    EndpointUpdated,
    HealthStatusUpdated,
    HealthThresholdSet,
    MaxPageSizeUpdated,
    MetadataCached,
    QuoteCancelledEvent,
    QuoteReceivedEvent,
    QuoteSubmitEvent,
    RateLimitConfigUpdated,
    ReplayWindowUpdated,
    SchemaRegistered,
    SchemaRemoved,
    Sep10KeyAdded,
    SessionCreatedEvent,
};

// ---------------------------------------------------------------------------
// Contract-local event structs (not shared with events.rs)
// ---------------------------------------------------------------------------

#[contracttype]
#[derive(Clone)]
struct SessionExpired {
    session_id: u64,
    expired_at: u64,
}

#[contracttype]
#[derive(Clone)]
struct SessionClosed {
    session_id: u64,
    closed_by: Address,
    closed_at: u64,
}

#[contracttype]
#[derive(Clone)]
struct AdminTransferProposed {
    current_admin: Address,
    new_admin: Address,
}

#[contracttype]
#[derive(Clone)]
struct AttestorRegistered(Address);

#[contracttype]
#[derive(Clone)]
struct AttestorRevoked(Address);

/// Self-service key rotation overlap window (#1569).
#[contracttype]
#[derive(Clone)]
struct AttestationKeyRotation {
    old_key: Bytes,
    valid_until: u64,
}

#[contracttype]
#[derive(Clone)]
struct AttestationKeyRotated {
    attestor: Address,
    old_key: Bytes,
    new_key: Bytes,
    overlap_secs: u64,
    valid_until: u64,
    timestamp: u64,
}

// ---------------------------------------------------------------------------
// TTLs (in ledgers)
//
// Stellar/Soroban ledgers close roughly every 5 seconds on mainnet and the
// public testnet, so the ledger counts below are sized as follows:
//   PERSISTENT_TTL = 1_555_200 ledgers ≈ 7_776_000 s ≈ 90 days
//   INSTANCE_TTL   =   518_400 ledgers ≈ 2_592_000 s ≈ 30 days
//   SPAN_TTL       =    17_280 ledgers ≈    86_400 s ≈ 24 hours
// If you deploy against a network with a different ledger close time, scale
// these constants accordingly (or override them per-network in a fork).
// ---------------------------------------------------------------------------
/// Persistent-storage TTL: ~90 days at 5 s/ledger.
const PERSISTENT_TTL: u32 = 1_555_200;
/// Temporary-storage TTL for tracing spans: ~24 hours at 5 s/ledger.
const SPAN_TTL: u32 = 17_280;
/// Instance-storage TTL: ~30 days at 5 s/ledger.
const INSTANCE_TTL: u32 = 518_400;

/// Contract version reported before the first `upgrade` call.
const INITIAL_CONTRACT_VERSION: u32 = 1;
/// Session TTL in seconds (~24 hours).
const SESSION_TTL: u64 = 86_400;
/// Minimum configurable session lifetime (matches `sessions.session_timeout_seconds`).
const MIN_SESSION_TIMEOUT_SECONDS: u64 = 60;
/// Maximum configurable session lifetime (matches `sessions.session_timeout_seconds`).
const MAX_SESSION_TIMEOUT_SECONDS: u64 = 86_400;
/// Session storage TTL in ledgers (~24 hours at 5s/ledger).
const SESSION_LEDGER_TTL: u32 = 17_280;
/// Maximum caller-supplied TTL for cached entries (~136 years). Prevents u64
/// TTL values from truncating during storage TTL conversion and, together with
/// saturating expiry arithmetic, keeps all cache getters safe at the boundary.
const MAX_TTL_SECONDS: u64 = u32::MAX as u64;

/// Contract version reported by `health()` for monitoring (#1568).
pub const CONTRACT_VERSION: &str = "0.1.0";

/// Maximum number of attestors that can be registered simultaneously.
pub const MAX_ATTESTORS: u64 = 100;

/// Maximum number of anchors kept in the cached-anchor list (`CANCHORS`).
pub const MAX_CACHED_ANCHORS: u32 = (MAX_ATTESTORS * 2) as u32;

/// Maximum number of attestation IDs accepted by `revoke_attestations`.
pub const MAX_REVOKE_BATCH_SIZE: u32 = 50;

/// Hard ceiling for the configurable page size used by paginated reads such
/// as `list_attestations`. Values above this would make a single call read
/// thousands of entries and exceed the host budget (#1429).
pub const MAX_PAGE_SIZE: u32 = 200;

/// Maximum accepted clock skew (in seconds) for SEP-10 JWT expiry drift.
/// A larger skew would effectively disable JWT expiry (#1430).
pub const MAX_CLOCK_SKEW_SECONDS: u64 = 300;

/// Maximum accepted replay window (in seconds) for timestamp validation.
/// Defaults to one day; larger windows accept arbitrarily old timestamps (#1430).
pub const MAX_REPLAY_WINDOW_SECONDS: u64 = 86_400;

/// Bounds for the admin-managed payload schema registry (#1514). Keeping these
/// small avoids bloating the host budget when a registry entry is read during
/// attestation submission.
pub const MAX_SCHEMA_NAME_LEN: u32 = 128;
pub const MAX_SCHEMA_VERSION_LEN: u32 = 64;
pub const MAX_SCHEMA_URI_LEN: u32 = 512;

fn pending_admin_key(env: &Env) -> soroban_sdk::Vec<soroban_sdk::Symbol> {
    soroban_sdk::vec![env, symbol_short!("PADMIN")]
}

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------

/// Main contract entry point. All public methods are exposed via the
/// `#[contractimpl]` impl below.
#[contract]
pub struct AnchorKitContract;

#[contractimpl]
#[allow(clippy::too_many_arguments)]
impl AnchorKitContract {
    /// Deploy-time constructor: writes the admin atomically with deployment.
    ///
    /// Doing this here (instead of inside `initialize`) closes the front-run
    /// window where someone else could call `initialize` first and claim the
    /// admin slot (#1346). `initialize` then reads the admin back and finishes
    /// the remaining setup.
    #[allow(clippy::too_many_arguments)]
    pub fn __constructor(env: Env, admin: Address) {
        if admin == env.current_contract_address() {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        admin.require_auth();
        let inst = env.storage().instance();
        inst.set(&key_admin(&env), &admin);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
    }

    pub fn get_attestation_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&key_total_count(&env))
            .unwrap_or(0)
    }

    /// Number of non-revoked attestations recorded for a subject.
    ///
    /// `SubjectCount` remains the append-only pagination index, so this
    /// separate counter is safe to decrement when an attestation is revoked.
    pub fn get_subject_attestation_count(env: Env, subject: Address) -> u64 {
        env.storage()
            .persistent()
            .get::<_, u64>(&StorageKey::SubjectActiveCount(subject))
            .unwrap_or(0)
    }
    // -----------------------------------------------------------------------
    // Initialization
    // -----------------------------------------------------------------------

    /// Initialise the contract.
    ///
    /// `replay_window_seconds` sets the tolerance window for timestamp-based
    /// replay attack detection.  Attestations whose timestamp falls outside
    /// `[now - window, now]` are rejected: timestamps in the future are never
    /// accepted, so an off-chain signer whose clock runs ahead of the ledger
    /// will get `ErrorCode::InvalidTimestamp`.
    ///
    /// `clock_skew_seconds` sets the tolerance for SEP-10 JWT expiry drift
    /// between the anchor's clock and the Soroban ledger timestamp.
    /// Tokens whose `exp` falls within `now + clock_skew_seconds` of the
    /// current ledger time are still accepted.
    ///
    /// Defaults to **300 seconds** (5 minutes) for `replay_window_seconds`
    /// and **60 seconds** for `clock_skew_seconds` when `None` is supplied.
    ///
    /// Returns `Err(ErrorCode::AlreadyInitialized)` instead of panicking when
    /// called a second time, so callers can handle re-initialization
    /// attempts gracefully (#628).
    pub fn initialize(
        env: Env,
        max_audit_log_size: u64,
        replay_window_seconds: Option<u64>,
        clock_skew_seconds: Option<u64>,
    ) -> Result<(), ErrorCode> {
        // Admin was written atomically by __constructor at deploy time (#1346).
        // Require its auth to ensure only the legitimate deployer can finish setup.
        let admin = Self::get_admin(env.clone());
        admin.require_auth();
        if max_audit_log_size == 0 {
            return Err(ErrorCode::AuditLogMaxSizeInvalid);
        }
        let inst = env.storage().instance();
        // Guard against being called more than once (AuditLogMaxSize is only
        // written here, so its presence is a reliable "already initialised" sentinel).
        if inst.has(&StorageKey::AuditLogMaxSize) {
            return Err(ErrorCode::AlreadyInitialized);
        }
        inst.set(&StorageKey::AuditLogMaxSize, &max_audit_log_size);
        inst.set(&StorageKey::MaxPageSize, &50u32);
        // Default replay window: 300 seconds (5 minutes).
        let window = replay_window_seconds.unwrap_or(300u64);
        if window > MAX_REPLAY_WINDOW_SECONDS {
            return Err(ErrorCode::ValidationError);
        }
        inst.set(&key_replay_window(&env), &window);
        // Default clock skew tolerance: 60 seconds.
        let skew = clock_skew_seconds.unwrap_or(60u64);
        if skew > MAX_CLOCK_SKEW_SECONDS {
            return Err(ErrorCode::ValidationError);
        }
        inst.set(&key_clock_skew(&env), &skew);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        Ok(())
    }

    /// Propose new admin (current admin only). Sets pending_admin in instance storage.
    pub fn propose_admin(env: Env, new_admin: Address) {
        Self::require_admin(&env);
        let inst = env.storage().instance();
        if inst.has(&pending_admin_key(&env)) {
            panic_with_error!(&env, ErrorCode::PendingAdminAlreadyExists);
        }
        if new_admin == env.current_contract_address() {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        inst.set(&pending_admin_key(&env), &new_admin);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        let current = Self::get_admin(env.clone());
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("proposed")),
            AdminTransferProposed {
                current_admin: current,
                new_admin,
            },
        ));
    }

    /// Accept admin transfer (pending admin only). Updates admin, clears pending.
    pub fn accept_admin(env: Env) {
        let inst = env.storage().instance();
        let pending: Address = inst
            .get(&pending_admin_key(&env))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::NoPendingAdmin));
        pending.require_auth();
        let old_admin = Self::get_admin(env.clone());
        let timestamp = env.ledger().timestamp();
        inst.set(&key_admin(&env), &pending);
        inst.remove(&pending_admin_key(&env));
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("transf")),
            AdminTransferred {
                old_admin,
                new_admin: pending,
                timestamp,
            },
        ));
    }

    /// Cancel a pending admin proposal (current admin only).
    ///
    /// Removes the pending admin entry so that `propose_admin` can be called
    /// again — for example to correct a mistyped address (#1345). Panics with
    /// `NoPendingAdmin` when there is nothing to cancel.
    pub fn cancel_admin_proposal(env: Env) {
        Self::require_admin(&env);
        let inst = env.storage().instance();
        let cancelled: Address = inst
            .get(&pending_admin_key(&env))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::NoPendingAdmin));
        inst.remove(&pending_admin_key(&env));
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        let admin = Self::get_admin(env.clone());
        let timestamp = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("cancel")),
            AdminTransferCancelled {
                admin,
                cancelled_proposed: cancelled,
                timestamp,
            },
        ));
    }

    pub fn get_admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get::<_, Address>(&key_admin(&env))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::NotInitialized))
    }

    pub fn get_max_page_size(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<_, u32>(&StorageKey::MaxPageSize)
            .unwrap_or(50u32)
    }

    /// Set the maximum page size used by paginated reads (admin only).
    ///
    /// Must be in `1..=MAX_PAGE_SIZE` (200). Larger values are rejected so a
    /// single pagination call cannot exceed the host budget (#1429).
    pub fn set_max_page_size(env: Env, max_page_size: u32) {
        Self::require_admin(&env);
        if max_page_size == 0 || max_page_size > MAX_PAGE_SIZE {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let old = Self::get_max_page_size(env.clone());
        let admin = Self::get_admin(env.clone());
        env.storage()
            .instance()
            .set(&StorageKey::MaxPageSize, &max_page_size);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("pagesize"), symbol_short!("updated")),
            MaxPageSizeUpdated {
                old,
                new: max_page_size,
                admin,
            },
        ));
    }

    /// Update the replay window (admin only).
    ///
    /// Must be `<= MAX_REPLAY_WINDOW_SECONDS` (1 day) (#1430).
    pub fn set_replay_window_seconds(env: Env, seconds: u64) {
        Self::require_admin(&env);
        if seconds > MAX_REPLAY_WINDOW_SECONDS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let old = env
            .storage()
            .instance()
            .get::<_, u64>(&key_replay_window(&env))
            .unwrap_or(300u64);
        let admin = Self::get_admin(env.clone());
        let inst = env.storage().instance();
        inst.set(&key_replay_window(&env), &seconds);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("replay"), symbol_short!("updated")),
            ReplayWindowUpdated {
                old,
                new: seconds,
                admin,
            },
        ));
    }

    /// Update the SEP-10 clock skew tolerance (admin only).
    ///
    /// Must be `<= MAX_CLOCK_SKEW_SECONDS` (300 s) (#1430).
    pub fn set_clock_skew_seconds(env: Env, seconds: u64) {
        Self::require_admin(&env);
        if seconds > MAX_CLOCK_SKEW_SECONDS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let old = env
            .storage()
            .instance()
            .get::<_, u64>(&key_clock_skew(&env))
            .unwrap_or(60u64);
        let admin = Self::get_admin(env.clone());
        let inst = env.storage().instance();
        inst.set(&key_clock_skew(&env), &seconds);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("clockskew"), symbol_short!("updated")),
            ClockSkewUpdated {
                old,
                new: seconds,
                admin,
            },
        ));
    }

    /// Set the session lifetime in seconds (admin only).
    ///
    /// Mirrors the `sessions.session_timeout_seconds` config setting and must be
    /// in `60..=86_400`. Applies to sessions created after the call (#1427).
    pub fn set_session_timeout_seconds(env: Env, seconds: u64) {
        Self::require_admin(&env);
        if !(MIN_SESSION_TIMEOUT_SECONDS..=MAX_SESSION_TIMEOUT_SECONDS).contains(&seconds) {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let inst = env.storage().instance();
        inst.set(&StorageKey::SessionTtlSeconds, &seconds);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("sesttl"), symbol_short!("updated")),
            seconds,
        ));
    }

    /// Read the admin-configured session lifetime in seconds (defaults to 1 day).
    pub fn get_session_timeout_seconds(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&StorageKey::SessionTtlSeconds)
            .unwrap_or(SESSION_TTL)
    }

    // -----------------------------------------------------------------------
    // Attestation payload schema registry (#1514)
    // -----------------------------------------------------------------------

    /// Register or update the schema describing a class of attestation
    /// payloads. Admin-only; `schema_id` is the key used on submission.
    pub fn register_attestation_schema(
        env: Env,
        schema_id: Symbol,
        name: String,
        version: String,
        uri: String,
    ) {
        Self::require_admin(&env);
        Self::validate_schema_registration(&env, &name, &version, &uri);

        let key = StorageKey::AttestationSchema(schema_id.clone());
        env.storage()
            .persistent()
            .set(&key, &AttestationSchema { name, version, uri });
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);

        let admin = Self::get_admin(env.clone());
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("schema"), symbol_short!("set")),
            SchemaRegistered {
                schema_id,
                admin,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    /// Remove a schema from the registry. Existing attestations keep their
    /// `schema_id`; only *new* submissions are prevented from using the ID.
    pub fn remove_attestation_schema(env: Env, schema_id: Symbol) {
        Self::require_admin(&env);
        env.storage()
            .persistent()
            .remove(&StorageKey::AttestationSchema(schema_id.clone()));

        let admin = Self::get_admin(env.clone());
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("schema"), symbol_short!("rm")),
            SchemaRemoved {
                schema_id,
                admin,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    /// Look up schema metadata. Returns `None` for an unregistered ID.
    pub fn get_attestation_schema(env: Env, schema_id: Symbol) -> Option<AttestationSchema> {
        let key = StorageKey::AttestationSchema(schema_id);
        let record = env
            .storage()
            .persistent()
            .get::<_, AttestationSchema>(&key)?;
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        Some(record)
    }

    /// Pause the contract (admin only).
    pub fn pause_contract(env: Env) {
        Self::require_admin(&env);
        let inst = env.storage().instance();
        inst.set(&StorageKey::IsPaused, &true);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        let admin = Self::get_admin(env.clone());
        let timestamp = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("contract"), symbol_short!("paused")),
            ContractPaused { admin, timestamp },
        ));
    }

    /// Unpause the contract (admin only).
    pub fn unpause_contract(env: Env) {
        Self::require_admin(&env);
        let inst = env.storage().instance();
        inst.set(&StorageKey::IsPaused, &false);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        let admin = Self::get_admin(env.clone());
        let timestamp = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("contract"), symbol_short!("unpaused")),
            ContractUnpaused { admin, timestamp },
        ));
    }

    /// Returns `true` if the contract has been initialized, `false` otherwise.
    /// Safe to call at any time — never panics.
    ///
    /// The admin key is written by `__constructor` at deploy time, so it no
    /// longer distinguishes "deployed" from "initialized". `AuditLogMaxSize`
    /// is only written by `initialize`, making it the reliable sentinel.
    pub fn is_initialized(env: Env) -> bool {
        env.storage().instance().has(&StorageKey::AuditLogMaxSize)
    }

    /// Returns `true` if the contract is paused, `false` otherwise.
    pub fn is_paused(env: Env) -> bool {
        env.storage()
            .instance()
            .get::<_, bool>(&StorageKey::IsPaused)
            .unwrap_or(false)
    }

    /// All admin-tunable settings in a single read for operators/`doctor` (#1567).
    pub fn get_config(env: Env) -> ContractConfig {
        let inst = env.storage().instance();
        ContractConfig {
            max_page_size: Self::get_max_page_size(env.clone()),
            replay_window_seconds: inst.get::<_, u64>(&key_replay_window(&env)).unwrap_or(300),
            clock_skew_seconds: inst.get::<_, u64>(&key_clock_skew(&env)).unwrap_or(60),
            health_failure_threshold: inst.get::<_, u32>(&key_health_threshold(&env)).unwrap_or(0),
            rate_limit_config: crate::rate_limiter::RateLimiter::get_config(env.clone()),
            audit_log_max_size: inst
                .get::<_, u64>(&StorageKey::AuditLogMaxSize)
                .unwrap_or(0),
            attestor_cap: MAX_ATTESTORS,
            paused: Self::is_paused(env.clone()),
        }
    }

    /// Cheap, non-panicking health snapshot for uptime checks and `doctor` (#1568).
    pub fn health(env: Env) -> ContractHealth {
        let inst = env.storage().instance();
        ContractHealth {
            initialized: Self::is_initialized(env.clone()),
            paused: Self::is_paused(env.clone()),
            // Read as `Option` so a missing admin key can't panic this
            // supposedly non-panicking probe.
            admin: inst
                .get::<_, Address>(&key_admin(&env))
                .map(Some)
                .unwrap_or(None),
            attestor_count: inst.get::<_, u64>(&key_attestor_count(&env)).unwrap_or(0),
            attestation_counter: Self::get_attestation_count(env.clone()),
            session_counter: inst.get::<_, u64>(&key_session_counter(&env)).unwrap_or(0),
            contract_version: String::from_str(&env, CONTRACT_VERSION),
        }
    }

    // -----------------------------------------------------------------------
    // Request ID generation
    // -----------------------------------------------------------------------

    pub fn generate_request_id(env: Env) -> RequestId {
        let ts = env.ledger().timestamp();
        let seq = env.ledger().sequence();

        let mut input = Bytes::new(&env);
        for b in ts.to_be_bytes().iter() {
            input.push_back(*b);
        }
        for b in seq.to_be_bytes().iter() {
            input.push_back(*b);
        }

        let hash = env.crypto().sha256(&input);
        let id = Bytes::from_array(&env, &hash.into());

        RequestId { id, created_at: ts }
    }

    // -----------------------------------------------------------------------
    // Attestor management
    // -----------------------------------------------------------------------

    pub fn upsert_sep10_verifying_key(env: Env, issuer: Address, public_key: Bytes) {
        Self::require_admin(&env);
        if public_key.len() != 32 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let storage_key = StorageKey::Sep10Key(issuer.clone());
        let mut keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&storage_key)
            .unwrap_or_else(|| Vec::new(&env));
        // Replace in-place if the key already exists; otherwise append.
        let mut found = false;
        for i in 0..keys.len() {
            if keys.get(i).unwrap() == public_key {
                keys.set(i, public_key.clone());
                found = true;
                break;
            }
        }
        if !found {
            if keys.len() >= sep10_jwt::MAX_VERIFYING_KEYS {
                panic_with_error!(&env, ErrorCode::ValidationError);
            }
            keys.push_back(public_key);
        }
        env.storage().persistent().set(&storage_key, &keys);
        env.storage()
            .persistent()
            .extend_ttl(&storage_key, PERSISTENT_TTL, PERSISTENT_TTL);
        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("s10add")),
            Sep10KeyAdded {
                issuer,
                timestamp: now,
            },
        ));
    }

    /// Deprecated alias kept for backward compatibility. Use `upsert_sep10_verifying_key` instead.
    pub fn set_sep10_jwt_verifying_key(env: Env, issuer: Address, public_key: Bytes) {
        Self::upsert_sep10_verifying_key(env, issuer, public_key);
    }

    pub fn add_sep10_verifying_key(env: Env, issuer: Address, public_key: Bytes) {
        Self::require_admin(&env);
        if public_key.len() != 32 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let storage_key = StorageKey::Sep10Key(issuer.clone());
        let mut keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&storage_key)
            .unwrap_or_else(|| Vec::new(&env));
        if keys.len() >= sep10_jwt::MAX_VERIFYING_KEYS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        keys.push_back(public_key);
        env.storage().persistent().set(&storage_key, &keys);
        env.storage()
            .persistent()
            .extend_ttl(&storage_key, PERSISTENT_TTL, PERSISTENT_TTL);
        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("s10add")),
            Sep10KeyAdded {
                issuer,
                timestamp: now,
            },
        ));
    }

    pub fn remove_sep10_verifying_key(
        env: Env,
        issuer: Address,
        public_key: Bytes,
    ) -> Result<(), ErrorCode> {
        Self::require_admin(&env);
        let storage_key = StorageKey::Sep10Key(issuer.clone());
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&storage_key)
            .unwrap_or_else(|| Vec::new(&env));
        let mut new_keys: Vec<Bytes> = Vec::new(&env);
        for i in 0..keys.len() {
            let k = keys.get(i).unwrap();
            if k != public_key {
                new_keys.push_back(k);
            }
        }
        if new_keys.len() == keys.len() {
            return Err(ErrorCode::ValidationError);
        }
        if new_keys.is_empty() {
            env.storage().persistent().remove(&storage_key);
        } else {
            env.storage().persistent().set(&storage_key, &new_keys);
            env.storage()
                .persistent()
                .extend_ttl(&storage_key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Attestation signing keys (#1378)
    //
    // Attestation signatures are verified against `StorageKey::AttestationKey`,
    // a key set that is independent of the SEP-10 JWT verifying keys. Rotating or
    // revoking a SEP-10 web-auth key therefore never affects attestation signing,
    // and a leaked JWT signing key cannot forge attestations.
    //
    // Migration: contracts that previously relied on the shared `Sep10Key` list
    // must call `migrate_sep10_keys_to_attestation_keys(issuer)` once per issuer
    // (admin-only). It copies the issuer's current SEP-10 keys into the attestation
    // key set; afterwards the two sets are managed independently with
    // `add_attestation_key` / `remove_attestation_key` and
    // `add_sep10_verifying_key` / `remove_sep10_verifying_key`. Until an issuer is
    // migrated (or given a key via `add_attestation_key`), its attestation
    // submissions are rejected with `UnauthorizedAttestor`.
    // -----------------------------------------------------------------------

    /// Register an attestation-signing public key for `issuer` (admin-only).
    /// Adding a key that is already registered is a no-op.
    pub fn add_attestation_key(env: Env, issuer: Address, public_key: Bytes) {
        Self::require_admin(&env);
        if public_key.len() != 32 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let storage_key = StorageKey::AttestationKey(issuer);
        let mut keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&storage_key)
            .unwrap_or_else(|| Vec::new(&env));
        if keys.contains(&public_key) {
            return;
        }
        if keys.len() >= sep10_jwt::MAX_VERIFYING_KEYS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        keys.push_back(public_key);
        env.storage().persistent().set(&storage_key, &keys);
        env.storage()
            .persistent()
            .extend_ttl(&storage_key, PERSISTENT_TTL, PERSISTENT_TTL);
    }

    /// Remove an attestation-signing public key for `issuer` (admin-only).
    pub fn remove_attestation_key(env: Env, issuer: Address, public_key: Bytes) {
        Self::require_admin(&env);
        let storage_key = StorageKey::AttestationKey(issuer);
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&storage_key)
            .unwrap_or_else(|| Vec::new(&env));
        let mut new_keys: Vec<Bytes> = Vec::new(&env);
        for k in keys.iter() {
            if k != public_key {
                new_keys.push_back(k);
            }
        }
        env.storage().persistent().set(&storage_key, &new_keys);
        env.storage()
            .persistent()
            .extend_ttl(&storage_key, PERSISTENT_TTL, PERSISTENT_TTL);
    }

    /// Return the attestation-signing public keys registered for `issuer`.
    pub fn get_attestation_keys(env: Env, issuer: Address) -> Vec<Bytes> {
        env.storage()
            .persistent()
            .get(&StorageKey::AttestationKey(issuer))
            .unwrap_or_else(|| Vec::new(&env))
    }

    /// Self-service key rotation for a registered attestor (#1569).
    ///
    /// The attestor authenticates itself, supplies a new 32-byte Ed25519 key and
    /// an overlap period in seconds. The current key remains valid until the
    /// overlap ends, allowing in-flight signers to switch keys without downtime.
    pub fn rotate_attestation_key(env: Env, attestor: Address, new_key: Bytes, overlap_secs: u64) {
        Self::require_not_paused(&env);
        attestor.require_auth();
        Self::check_attestor(&env, &attestor);
        if new_key.len() != 32 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }

        // Retire any key left over from a previous rotation before adding another.
        Self::prune_expired_attestation_key(&env, &attestor);

        let key = StorageKey::AttestationKey(attestor.clone());
        let mut keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| Vec::new(&env));
        if keys.is_empty() {
            panic_with_error!(&env, ErrorCode::MissingSigningKey);
        }
        if keys.contains(&new_key) || keys.len() >= sep10_jwt::MAX_VERIFYING_KEYS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let old_key = keys.get(keys.len() - 1).unwrap();
        keys.push_back(new_key.clone());
        env.storage().persistent().set(&key, &keys);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);

        let timestamp = env.ledger().timestamp();
        let valid_until = timestamp.saturating_add(overlap_secs);
        let rotation_key = StorageKey::AttestationKeyRotation(attestor.clone());
        env.storage().persistent().set(
            &rotation_key,
            &AttestationKeyRotation {
                old_key: old_key.clone(),
                valid_until,
            },
        );
        env.storage()
            .persistent()
            .extend_ttl(&rotation_key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attestor"), symbol_short!("keyrot")),
            AttestationKeyRotated {
                attestor,
                old_key,
                new_key,
                overlap_secs,
                valid_until,
                timestamp,
            },
        ));
    }

    pub fn verify_sep10_token(env: Env, token: String, issuer: Address) {
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&StorageKey::Sep10Key(issuer.clone()))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::MissingSigningKey));
        if keys.is_empty() {
            panic_with_error!(&env, ErrorCode::MissingSigningKey);
        }
        let clock_skew: u64 = env
            .storage()
            .instance()
            .get(&key_clock_skew(&env))
            .unwrap_or(60u64);
        if sep10_jwt::verify_sep10_jwt(&env, &token, &keys, None, clock_skew, None).is_err() {
            panic_with_error!(&env, ErrorCode::InvalidSep10Token);
        }
    }

    /// Verify a SEP-10 multi-signature set (M-of-N) against the issuer's stored keys.
    ///
    /// Each entry in `tokens` is a JWS compact JWT sharing the same header.payload but
    /// signed by a different key. At least `threshold` distinct stored verifying keys
    /// must produce a valid signature (#891).
    ///
    /// Optional `expected_sub` and `service` mirror the single-signature path so
    /// M-of-N tokens can enforce subject and service scope (#1391).
    pub fn verify_sep10_token_multisig(
        env: Env,
        tokens: Vec<String>,
        issuer: Address,
        threshold: u32,
        expected_sub: Option<String>,
        service: Option<u32>,
    ) {
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&StorageKey::Sep10Key(issuer.clone()))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::MissingSigningKey));
        if keys.is_empty() {
            panic_with_error!(&env, ErrorCode::MissingSigningKey);
        }
        let clock_skew: u64 = env
            .storage()
            .instance()
            .get(&key_clock_skew(&env))
            .unwrap_or(60u64);
        if sep10_jwt::verify_sep10_jwt_multisig(
            &env,
            &tokens,
            &keys,
            threshold,
            expected_sub.as_ref(),
            clock_skew,
            service,
        )
        .is_err()
        {
            panic_with_error!(&env, ErrorCode::InvalidSep10Token);
        }
    }

    /// Verify a SEP-10 token and additionally confirm it is scoped for `service`.
    ///
    /// `service` must be one of the `SERVICE_*` constants (1 = Deposits, 2 = Withdrawals,
    /// 3 = Quotes, 4 = KYC). Panics with `InvalidSep10Token` if the signature is invalid,
    /// the token is expired, or the `scp` claim does not include the required service scope.
    pub fn verify_sep10_token_for_service(env: Env, token: String, issuer: Address, service: u32) {
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&StorageKey::Sep10Key(issuer.clone()))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::MissingSigningKey));
        if keys.is_empty() {
            panic_with_error!(&env, ErrorCode::MissingSigningKey);
        }
        let clock_skew: u64 = env
            .storage()
            .instance()
            .get(&key_clock_skew(&env))
            .unwrap_or(60u64);
        if sep10_jwt::verify_sep10_jwt(&env, &token, &keys, None, clock_skew, Some(service))
            .is_err()
        {
            panic_with_error!(&env, ErrorCode::InvalidSep10Token);
        }
    }

    fn verify_sep10_token_matches_attestor(
        env: &Env,
        token: &String,
        issuer: &Address,
        attestor: &Address,
    ) {
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&StorageKey::Sep10Key(issuer.clone()))
            .unwrap_or_else(|| panic_with_error!(env, ErrorCode::MissingSigningKey));
        if keys.is_empty() {
            panic_with_error!(env, ErrorCode::MissingSigningKey);
        }
        let clock_skew: u64 = env
            .storage()
            .instance()
            .get(&key_clock_skew(env))
            .unwrap_or(60u64);
        let expected = attestor.to_string();
        if sep10_jwt::verify_sep10_jwt(env, token, &keys, Some(&expected), clock_skew, None)
            .is_err()
        {
            panic_with_error!(env, ErrorCode::InvalidSep10Token);
        }
    }

    fn add_to_cached_anchors(env: &Env, anchor: &Address) {
        let list_key = soroban_sdk::vec![env, symbol_short!("CANCHORS")];
        let mut list: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(env));
        if !list.contains(anchor) {
            if list.len() >= MAX_CACHED_ANCHORS {
                panic_with_error!(env, ErrorCode::AttestorCapExceeded);
            }
            list.push_back(anchor.clone());
            env.storage().persistent().set(&list_key, &list);
            env.storage()
                .persistent()
                .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
    }

    // -----------------------------------------------------------------------
    // #1354: shared attestor registration / revocation core logic
    //
    // Both the plain entry points (register_attestor / revoke_attestor) and the
    // session-aware entry points (register_attestor_with_session /
    // revoke_attestor_with_session) used to copy ~40 lines of identical storage
    // manipulation.  Moving that logic here means a single place to audit, and
    // also fixes #1353: the session variants emitted different event topics
    // ((attestor, added, addr) / (attestor, removed, addr)) from the plain
    // variants ((attestor, reg) / (attestor, revoked)).  Both families now
    // always emit the same canonical topics.
    // -----------------------------------------------------------------------

    /// Core registration logic shared by `register_attestor` and
    /// `register_attestor_with_session`.
    ///
    /// Preconditions (callers must enforce before calling):
    /// - contract is not paused
    /// - admin auth has been required
    /// - SEP-10 token has been verified against `attestor`
    /// - `attestor` address has been validated
    fn register_attestor_core(env: &Env, attestor: Address) {
        let key = StorageKey::Attestor(attestor.clone());
        if env.storage().persistent().has(&key) {
            panic_with_error!(env, ErrorCode::AttestorAlreadyRegistered);
        }
        Self::require_attestor_active(env, &attestor);
        // Clear any prior revocation marker so re-registered attestors are not
        // permanently flagged as revoked on new attestations, while keeping
        // historical attestations flagged via `AttestorRevokedBefore`.
        Self::clear_attestor_revocation(env, &attestor);

        let inst = env.storage().instance();
        let cnt_key = key_attestor_count(env);
        let count: u64 = inst.get(&cnt_key).unwrap_or(0u64);
        if count >= MAX_ATTESTORS {
            panic_with_error!(env, ErrorCode::AttestorCapExceeded);
        }
        inst.set(&cnt_key, &(count + 1));
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        env.storage().persistent().set(&key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);

        let list_key = key_attestor_list(env);
        let mut attestors: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(env));
        attestors.push_back(attestor.clone());
        env.storage().persistent().set(&list_key, &attestors);
        env.storage()
            .persistent()
            .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // #1353: canonical topics — matches the plain register_attestor shape.
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attestor"), symbol_short!("reg")),
            AttestorRegistered(attestor),
        ));
    }

    /// Core revocation logic shared by `revoke_attestor` and
    /// `revoke_attestor_with_session`.
    ///
    /// Preconditions (callers must enforce before calling):
    /// - contract is not paused
    /// - admin auth has been required
    fn revoke_attestor_core(env: &Env, attestor: Address) {
        let key = StorageKey::Attestor(attestor.clone());
        if !env.storage().persistent().has(&key) {
            panic_with_error!(env, ErrorCode::AttestorNotRegistered);
        }
        env.storage().persistent().remove(&key);

        let inst = env.storage().instance();
        let cnt_key = key_attestor_count(env);
        let count: u64 = inst.get(&cnt_key).unwrap_or(0u64);
        inst.set(&cnt_key, &count.saturating_sub(1));
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        let list_key = key_attestor_list(env);
        let attestors: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(env));
        let mut new_list = Vec::new(env);
        for stored_attestor in attestors.iter() {
            if stored_attestor != attestor {
                new_list.push_back(stored_attestor);
            }
        }
        env.storage().persistent().set(&list_key, &new_list);
        env.storage()
            .persistent()
            .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Mark the attestor as revoked so historical attestations surface issuer_revoked=true.
        let revoked_key = StorageKey::AttestorRevoked(attestor.clone());
        env.storage().persistent().set(&revoked_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&revoked_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // #1353: canonical topics — matches the plain revoke_attestor shape.
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attestor"), symbol_short!("revoked")),
            AttestorRevoked(attestor),
        ));
    }

    pub fn register_attestor(
        env: Env,
        attestor: Address,
        sep10_token: String,
        sep10_issuer: Address,
    ) {
        Self::require_not_paused(&env);
        Self::require_admin(&env);
        Self::verify_sep10_token_matches_attestor(&env, &sep10_token, &sep10_issuer, &attestor);
        Self::validate_stellar_address(&env, &attestor);
        Self::register_attestor_core(&env, attestor);
    }

    pub fn revoke_attestor(env: Env, attestor: Address) {
        Self::require_not_paused(&env);
        Self::require_admin(&env);
        Self::revoke_attestor_core(&env, attestor);
    }

    /// Core revocation logic shared by `revoke_attestation` and
    /// `revoke_attestations` so both paths perform the same checks and emit
    /// the same event for each revoked ID.
    ///
    /// Preconditions (callers must enforce before calling):
    /// - contract is not paused
    /// - `attestor.require_auth()` has been called
    fn revoke_attestation_core(env: &Env, attestor: &Address, attestation_id: u64) {
        let attest_key = StorageKey::Attest(attestation_id);
        let attestation: Attestation = env
            .storage()
            .persistent()
            .get(&attest_key)
            .unwrap_or_else(|| panic_with_error!(env, ErrorCode::AttestationNotFound));
        if attestation.issuer != *attestor {
            panic_with_error!(env, ErrorCode::UnauthorizedAttestor);
        }
        Self::require_attestor_active(env, attestor);
        let revoked_key = StorageKey::AttestationRevoked(attestation_id);
        if !env.storage().persistent().has(&revoked_key) {
            env.storage().persistent().set(&revoked_key, &true);
            env.storage()
                .persistent()
                .extend_ttl(&revoked_key, PERSISTENT_TTL, PERSISTENT_TTL);
            Self::decrement_subject_active_count(env, &attestation.subject);
        }
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (
                symbol_short!("attest"),
                symbol_short!("revoked"),
                attestation_id,
            ),
            attestor.clone(),
        ));
    }

    /// Revoke several attestations issued by `attestor` in one call (#1512).
    ///
    /// Every ID goes through `revoke_attestation_core`, so each revoked ID
    /// emits the same event as the single-attestation path. The call is
    /// all-or-nothing: any unknown ID or attestation issued by another
    /// attestor aborts the whole batch. An empty batch is a no-op, and
    /// batches larger than `MAX_REVOKE_BATCH_SIZE` are rejected.
    pub fn revoke_attestations(env: Env, attestor: Address, ids: Vec<u64>) {
        Self::require_not_paused(&env);
        attestor.require_auth();
        if ids.len() > MAX_REVOKE_BATCH_SIZE {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        for id in ids.iter() {
            Self::revoke_attestation_core(&env, &attestor, id);
        }
    }

    /// Extend the expiry of an attestation (#1513).
    ///
    /// Only the attestation's issuer may call this, and `new_expires_at` must be
    /// strictly later than the currently stored expiry. An attestation without
    /// an expiry (`expires_at = None`) cannot be "extended": assigning it a
    /// finite expiry would shorten its validity, so it is rejected as well.
    ///
    /// Direct (session-less) calls record an audit entry with
    /// `session_id = 0` and `operation_index = 0`; this is the convention for
    /// mutations that are not part of a session.
    pub fn extend_attestation_expiry(env: Env, attestor: Address, id: u64, new_expires_at: u64) {
        Self::require_not_paused(&env);
        attestor.require_auth();

        let attest_key = StorageKey::Attest(id);
        let mut attestation: Attestation = env
            .storage()
            .persistent()
            .get(&attest_key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::AttestationNotFound));
        if attestation.issuer != attestor {
            panic_with_error!(&env, ErrorCode::UnauthorizedAttestor);
        }

        let old_expires_at = attestation.expires_at;
        match old_expires_at {
            Some(current) if new_expires_at > current => {}
            _ => panic_with_error!(&env, ErrorCode::InvalidTimestamp),
        }

        attestation.expires_at = Some(new_expires_at);
        env.storage().persistent().set(&attest_key, &attestation);
        env.storage()
            .persistent()
            .extend_ttl(&attest_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Audit entry for the mutation (mirrors the session-aware write path).
        let inst = env.storage().instance();
        let acnt_key = key_audit_counter(&env);
        let log_id: u64 = inst.get(&acnt_key).unwrap_or(0u64);
        let projected = log_id.saturating_add(1);
        Self::maybe_prune_audit_log(&env, projected);
        inst.set(&acnt_key, &projected);

        let now = env.ledger().timestamp();
        let operation_type = String::from_str(&env, "extend_expiry");
        let status = String::from_str(&env, "success");
        let audit = AuditLog {
            log_id,
            session_id: 0,
            actor: attestor.clone(),
            operation: OperationContext {
                session_id: 0,
                operation_index: 0,
                operation_type: operation_type.clone(),
                timestamp: now,
                status: status.clone(),
                result_summary: String::from_str(
                    &env,
                    &alloc::format!("attestation_id={} new_expires_at={}", id, new_expires_at),
                ),
                error_code: None,
                attempt_number: 0,
            },
        };
        let audit_key = StorageKey::AuditLog(log_id);
        env.storage().persistent().set(&audit_key, &audit);
        env.storage()
            .persistent()
            .extend_ttl(&audit_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attest"), symbol_short!("exp_ext"), id),
            AttestationExpiryExtended {
                attestation_id: id,
                issuer: attestor,
                old_expires_at,
                new_expires_at,
                timestamp: now,
            },
        ));
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("audit"), symbol_short!("logged"), log_id),
            AuditLogEvent {
                log_id,
                session_id: 0,
                operation_index: 0,
                operation_type,
                status,
            },
        ));
    }

    pub fn is_attestor(env: Env, attestor: Address) -> bool {
        env.storage()
            .persistent()
            .get::<_, bool>(&StorageKey::Attestor(attestor))
            .unwrap_or(false)
    }

    /// Freeze an attestor without removing its registration or history (#1570).
    pub fn suspend_attestor(env: Env, attestor: Address) {
        Self::require_not_paused(&env);
        Self::require_admin(&env);
        Self::check_attestor(&env, &attestor);
        let key = StorageKey::AttestorSuspended(attestor.clone());
        env.storage().persistent().set(&key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        let admin = Self::get_admin(env.clone());
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attestor"), symbol_short!("suspended")),
            AttestorSuspended {
                attestor,
                admin,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    /// Lift an admin suspension (#1570).
    pub fn unsuspend_attestor(env: Env, attestor: Address) {
        Self::require_not_paused(&env);
        Self::require_admin(&env);
        Self::check_attestor(&env, &attestor);
        let key = StorageKey::AttestorSuspended(attestor.clone());
        env.storage().persistent().set(&key, &false);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        let admin = Self::get_admin(env.clone());
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attestor"), symbol_short!("unsuspend")),
            AttestorUnsuspended {
                attestor,
                admin,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    pub fn is_suspended_attestor(env: Env, attestor: Address) -> bool {
        env.storage()
            .persistent()
            .get::<_, bool>(&StorageKey::AttestorSuspended(attestor))
            .unwrap_or(false)
    }

    /// Revoke an individual attestation by ID (admin only).
    /// Emits an AttestationRevoked event for off-chain tracking.
    pub fn admin_revoke_attestation(env: Env, attestation_id: u64) {
        Self::require_not_paused(&env);
        Self::require_admin(&env);
        let att_key = StorageKey::Attest(attestation_id);
        let attestation: Attestation = env
            .storage()
            .persistent()
            .get(&att_key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::AttestationNotFound));

        // Soft-revoke: preserve the record for audit purposes (#868).
        let revoked_key = StorageKey::AttestationRevoked(attestation_id);
        if !env.storage().persistent().has(&revoked_key) {
            env.storage().persistent().set(&revoked_key, &true);
            env.storage()
                .persistent()
                .extend_ttl(&revoked_key, PERSISTENT_TTL, PERSISTENT_TTL);
            Self::decrement_subject_active_count(&env, &attestation.subject);
        }
        let timestamp = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("attest"), symbol_short!("revoked")),
            AttestationRevoked {
                attestation_id,
                issuer: attestation.issuer,
                timestamp,
            },
        ));
    }

    /// Retrieve all registered attestors with pagination support.
    pub fn get_all_attestors(env: Env, offset: u64, limit: u32) -> Vec<Address> {
        let max_page_size = Self::get_max_page_size(env.clone());
        let actual_limit = core::cmp::min(limit, max_page_size);

        let list_key = key_attestor_list(&env);
        let attestors: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(&env));

        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let mut result = Vec::new(&env);

        if start < attestors.len() as usize {
            let end = core::cmp::min(
                start.saturating_add(actual_limit as usize),
                attestors.len() as usize,
            );
            for i in start..end {
                result.push_back(attestors.get(i as u32).unwrap());
            }
        }

        result
    }

    // -----------------------------------------------------------------------
    // Attestor endpoint management
    // -----------------------------------------------------------------------

    pub fn set_endpoint(env: Env, attestor: Address, endpoint: String) {
        Self::require_not_paused(&env);
        attestor.require_auth();
        Self::check_attestor(&env, &attestor);
        Self::require_attestor_active(&env, &attestor);

        let len = endpoint.len() as usize;
        let mut rust_buf = [0u8; 128];
        if len > 128 {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }
        endpoint.copy_into_slice(&mut rust_buf[..len]);
        let endpoint_str = core::str::from_utf8(&rust_buf[..len]).unwrap_or("");

        if crate::validate_anchor_domain(endpoint_str).is_err() {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }

        let key = StorageKey::Endpoint(attestor.clone());
        env.storage().persistent().set(&key, &endpoint);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("endpoint"), symbol_short!("updated")),
            EndpointUpdated { attestor, endpoint },
        ));
    }

    pub fn get_endpoint(env: Env, attestor: Address) -> String {
        if !Self::is_attestor(env.clone(), attestor.clone()) {
            panic_with_error!(&env, ErrorCode::AttestorNotRegistered);
        }
        let endpoint: String = env
            .storage()
            .persistent()
            .get::<_, String>(&StorageKey::Endpoint(attestor))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::EndpointNotSet));

        // Re-validate on read: a storage entry written by an older contract version
        // with looser validation rules must not be returned as a trusted URL.
        let len = endpoint.len() as usize;
        if len > 128 {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }
        let mut rust_buf = [0u8; 128];
        endpoint.copy_into_slice(&mut rust_buf[..len]);
        let endpoint_str = core::str::from_utf8(&rust_buf[..len]).unwrap_or("");
        if crate::validate_anchor_domain(endpoint_str).is_err() {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }

        endpoint
    }

    // -----------------------------------------------------------------------
    // Service configuration
    // -----------------------------------------------------------------------

    pub fn configure_services(env: Env, anchor: Address, services: Vec<u32>) {
        Self::require_not_paused(&env);
        anchor.require_auth();
        if !env
            .storage()
            .persistent()
            .has(&StorageKey::Attestor(anchor.clone()))
        {
            panic_with_error!(&env, ErrorCode::AttestorNotRegistered);
        }
        Self::require_attestor_active(&env, &anchor);
        if let Err(e) = Self::validate_service_codes(&env, &services) {
            panic_with_error!(&env, e);
        }
        let record = AnchorServices {
            anchor: anchor.clone(),
            services: services.clone(),
        };
        let key = StorageKey::Services(anchor.clone());
        env.storage().persistent().set(&key, &record);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("services"), symbol_short!("config")),
            record,
        ));
    }

    pub fn get_supported_services(env: Env, anchor: Address) -> AnchorServices {
        env.storage()
            .persistent()
            .get::<_, AnchorServices>(&StorageKey::Services(anchor))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::ServicesNotConfigured))
    }

    pub fn supports_service(env: Env, anchor: Address, service: u32) -> bool {
        let record = env
            .storage()
            .persistent()
            .get::<_, AnchorServices>(&StorageKey::Services(anchor))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::ServicesNotConfigured));
        record.services.contains(service)
    }

    // -----------------------------------------------------------------------
    // Attestation submission (plain)
    // -----------------------------------------------------------------------

    /// Submit an attestation without payload schema metadata.
    pub fn submit_attestation(
        env: Env,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
    ) -> u64 {
        Self::submit_attestation_with_schema(
            env,
            issuer,
            subject,
            timestamp,
            payload_hash,
            signature,
            None,
        )
    }

    /// Submit an attestation whose payload is described by `schema_id` (#1514).
    ///
    /// `None` is equivalent to `submit_attestation`. `Some(id)` must reference a
    /// schema registered by the admin via `register_attestation_schema`.
    pub fn submit_attestation_with_schema(
        env: Env,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
        schema_id: Option<Symbol>,
    ) -> u64 {
        Self::require_not_paused(&env);
        issuer.require_auth();
        Self::check_attestor(&env, &issuer);
        Self::validate_schema_id(&env, &schema_id);
        if let Err(e) = crate::rate_limiter::RateLimiter::check_and_increment(&env, &issuer) {
            panic_with_error!(&env, e);
        }
        Self::check_timestamp(&env, timestamp);
        Self::validate_payload_hash(&env, &payload_hash);
        Self::verify_attestation_signature(
            &env,
            &issuer,
            &subject,
            timestamp,
            &payload_hash,
            &signature,
        );

        let used_key = StorageKey::Used(payload_hash.clone());
        if env.storage().persistent().has(&used_key) {
            panic_with_error!(&env, ErrorCode::ReplayAttack);
        }

        let id = Self::next_attestation_id(&env);
        Self::store_attestation(
            &env,
            id,
            issuer.clone(),
            subject.clone(),
            timestamp,
            payload_hash.clone(),
            signature,
            None,
            schema_id,
        );

        env.storage().persistent().set(&used_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&used_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (
                symbol_short!("attest"),
                symbol_short!("recorded"),
                id,
                subject.clone(),
            ),
            AttestEvent {
                subject,
                payload_hash,
                timestamp,
            },
        ));

        id
    }

    // -----------------------------------------------------------------------
    // Attestation submission with request ID + tracing span
    // -----------------------------------------------------------------------

    /// Submit multiple attestations in a single call.
    ///
    /// The `issuer` must be a registered attestor. Each item in `inputs` is
    /// validated and stored exactly as `submit_attestation` would do it.
    /// Returns the IDs assigned to each attestation in the same order as
    /// `inputs`. Panics on the first invalid entry — no partial commits.
    pub fn submit_attestation_batch(
        env: Env,
        issuer: Address,
        inputs: Vec<AttestationInput>,
    ) -> Vec<u64> {
        Self::require_not_paused(&env);
        issuer.require_auth();
        Self::check_attestor(&env, &issuer);
        Self::require_attestor_active(&env, &issuer);

        let mut ids = Vec::new(&env);
        for i in 0..inputs.len() {
            let input = inputs.get(i).unwrap();
            // Enforce per-issuer rate limit for each item in the batch, keeping
            // parity with submit_attestation and submit_with_request_id.
            if let Err(e) = crate::rate_limiter::RateLimiter::check_and_increment(&env, &issuer) {
                panic_with_error!(&env, e);
            }
            Self::check_timestamp(&env, input.timestamp);
            // #1514: reject unknown schema IDs before doing any signature work.
            Self::validate_schema_id(&env, &input.schema_id);
            // Verify each item's signature, mirroring submit_attestation (#871).
            Self::verify_attestation_signature(
                &env,
                &issuer,
                &input.subject,
                input.timestamp,
                &input.payload_hash,
                &input.signature,
            );

            let used_key = StorageKey::Used(input.payload_hash.clone());
            if env.storage().persistent().has(&used_key) {
                panic_with_error!(&env, ErrorCode::ReplayAttack);
            }

            let id = Self::next_attestation_id(&env);
            Self::store_attestation(
                &env,
                id,
                issuer.clone(),
                input.subject.clone(),
                input.timestamp,
                input.payload_hash.clone(),
                input.signature,
                None,
                input.schema_id.clone(),
            );

            env.storage().persistent().set(&used_key, &true);
            env.storage()
                .persistent()
                .extend_ttl(&used_key, PERSISTENT_TTL, PERSISTENT_TTL);

            env.events().publish_event(&crate::events::AnchorEvent::new(
                (
                    symbol_short!("attest"),
                    symbol_short!("recorded"),
                    id,
                    input.subject.clone(),
                ),
                AttestEvent {
                    payload_hash: input.payload_hash,
                    timestamp: input.timestamp,
                    subject: input.subject,
                },
            ));

            ids.push_back(id);
        }
        ids
    }

    pub fn submit_with_request_id(
        env: Env,
        request_id: RequestId,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
        expires_at: Option<u64>,
    ) -> u64 {
        Self::submit_request_with_schema(
            env,
            request_id,
            issuer,
            subject,
            timestamp,
            payload_hash,
            signature,
            expires_at,
            None,
        )
    }

    /// Request-ID submission with an optional registered payload `schema_id`.
    pub fn submit_request_with_schema(
        env: Env,
        request_id: RequestId,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
        expires_at: Option<u64>,
        schema_id: Option<Symbol>,
    ) -> u64 {
        Self::require_not_paused(&env);
        issuer.require_auth();
        Self::check_attestor(&env, &issuer);
        Self::validate_schema_id(&env, &schema_id);
        if let Err(e) = crate::rate_limiter::RateLimiter::check_and_increment(&env, &issuer) {
            panic_with_error!(&env, e);
        }
        Self::check_timestamp(&env, timestamp);
        Self::verify_attestation_signature(
            &env,
            &issuer,
            &subject,
            timestamp,
            &payload_hash,
            &signature,
        );

        let used_key = StorageKey::Used(payload_hash.clone());
        if env.storage().persistent().has(&used_key) {
            panic_with_error!(&env, ErrorCode::ReplayAttack);
        }

        let id = Self::next_attestation_id(&env);
        Self::store_attestation(
            &env,
            id,
            issuer.clone(),
            subject.clone(),
            timestamp,
            payload_hash.clone(),
            signature,
            expires_at,
            schema_id,
        );

        env.storage().persistent().set(&used_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&used_key, PERSISTENT_TTL, PERSISTENT_TTL);

        let now = env.ledger().timestamp();
        Self::store_span(
            &env,
            &request_id,
            String::from_str(&env, "submit_attestation"),
            issuer.clone(),
            now,
            String::from_str(&env, "success"),
        );

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (
                symbol_short!("attest"),
                symbol_short!("recorded"),
                id,
                subject.clone(),
            ),
            AttestEvent {
                subject,
                payload_hash,
                timestamp,
            },
        ));

        id
    }

    // -----------------------------------------------------------------------
    // Quote submission with request ID + tracing span
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn quote_with_request_id(
        env: Env,
        request_id: RequestId,
        anchor: Address,
        from_asset: String,
        to_asset: String,
        amount: u64,
        fee_bps: u32,
        min_amount: u64,
        max_amount: u64,
        expires_at: u64,
    ) -> u64 {
        Self::require_not_paused(&env);
        anchor.require_auth();
        Self::check_attestor(&env, &anchor);
        Self::require_attestor_active(&env, &anchor);

        let services_record = env
            .storage()
            .persistent()
            .get::<_, AnchorServices>(&StorageKey::Services(anchor.clone()))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::ServicesNotConfigured));
        if !services_record.services.contains(SERVICE_QUOTES) {
            panic_with_error!(&env, ErrorCode::ServicesNotConfigured);
        }

        Self::validate_quote_params(&env, amount, fee_bps, min_amount, max_amount, expires_at);

        let inst = env.storage().instance();
        let qcnt_key = key_quote_counter(&env);
        let next: u64 = inst.get(&qcnt_key).unwrap_or(0u64) + 1;
        inst.set(&qcnt_key, &next);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        let quote = Quote {
            quote_id: next,
            anchor: anchor.clone(),
            base_asset: from_asset.clone(),
            quote_asset: to_asset.clone(),
            rate: amount,
            fee_percentage: fee_bps,
            minimum_amount: min_amount,
            maximum_amount: max_amount,
            valid_until: expires_at,
        };
        let q_key = StorageKey::Quote(anchor.clone(), next);
        env.storage().persistent().set(&q_key, &quote);
        env.storage()
            .persistent()
            .extend_ttl(&q_key, PERSISTENT_TTL, PERSISTENT_TTL);

        Self::index_new_quote(&env, &anchor, &quote);

        let lq_key = StorageKey::LatestQuote(anchor.clone());
        env.storage().persistent().set(&lq_key, &next);
        env.storage()
            .persistent()
            .extend_ttl(&lq_key, PERSISTENT_TTL, PERSISTENT_TTL);

        let now = env.ledger().timestamp();
        Self::store_span(
            &env,
            &request_id,
            String::from_str(&env, "submit_quote"),
            anchor.clone(),
            now,
            String::from_str(&env, "success"),
        );

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("quote"), symbol_short!("submit"), next),
            QuoteSubmitEvent {
                quote_id: next,
                anchor,
                base_asset: from_asset,
                quote_asset: to_asset,
                rate: amount,
                valid_until: expires_at,
            },
        ));

        next
    }

    // -----------------------------------------------------------------------
    // Tracing span retrieval
    // -----------------------------------------------------------------------

    pub fn get_tracing_span(env: Env, request_id_bytes: Bytes) -> Option<TracingSpan> {
        env.storage()
            .temporary()
            .get::<_, TracingSpan>(&StorageKey::Span(request_id_bytes))
    }

    // -----------------------------------------------------------------------
    // Attestation retrieval
    // -----------------------------------------------------------------------

    pub fn get_attestation(env: Env, id: u64) -> Option<Attestation> {
        let key = StorageKey::Attest(id);
        let mut attestation = env.storage().persistent().get::<_, Attestation>(&key)?;
        // Check revocation before extending TTL — do not pay rent for revoked entries.
        // Use the issuer-revocation check (covers the `AttestorRevokedBefore`
        // history marker) instead of only the live revocation flag, so that
        // attestations issued before a revocation remain flagged even after
        // the attestor is re-registered.
        if Self::is_attestation_issuer_revoked(&env, &attestation) {
            attestation.issuer_revoked = true;
            return Some(attestation);
        }
        // Only extend TTL for valid (non-revoked) attestations.
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        Some(attestation)
    }

    pub fn get_attestation_or_panic(env: Env, id: u64) -> Attestation {
        let key = StorageKey::Attest(id);
        let mut attestation = env
            .storage()
            .persistent()
            .get::<_, Attestation>(&key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::AttestationNotFound));
        // Check revocation before extending TTL — do not pay rent for revoked entries.
        // Use the issuer-revocation check (covers the `AttestorRevokedBefore`
        // history marker) instead of only the live revocation flag, so that
        // attestations issued before a revocation are rejected even after the
        // attestor is re-registered.
        if Self::is_attestation_issuer_revoked(&env, &attestation) {
            attestation.issuer_revoked = true;
            panic_with_error!(&env, ErrorCode::UnauthorizedAttestor);
        }
        // Only extend TTL for valid (non-revoked) attestations.
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        attestation
    }

    pub fn list_attestations(
        env: Env,
        subject: Address,
        offset: u64,
        limit: u32,
    ) -> Vec<Attestation> {
        let max_page_size = Self::get_max_page_size(env.clone());
        let actual_limit = if limit > max_page_size {
            max_page_size
        } else {
            limit
        };
        let mut results = Vec::new(&env);

        let count_key = StorageKey::SubjectCount(subject.clone());
        let total_count: u64 = env.storage().persistent().get(&count_key).unwrap_or(0);

        if offset >= total_count || actual_limit == 0 {
            return results;
        }

        let end = if offset + (actual_limit as u64) > total_count {
            total_count
        } else {
            offset + (actual_limit as u64)
        };

        for i in offset..end {
            let index_key = StorageKey::SubjectAttestation(subject.clone(), i);
            if let Some(attestation_id) = env.storage().persistent().get::<_, u64>(&index_key) {
                let main_key = StorageKey::Attest(attestation_id);
                if let Some(mut attestation) =
                    env.storage().persistent().get::<_, Attestation>(&main_key)
                {
                    if Self::is_attestation_issuer_revoked(&env, &attestation) {
                        attestation.issuer_revoked = true;
                    }
                    if env
                        .storage()
                        .persistent()
                        .has(&StorageKey::AttestationRevoked(attestation_id))
                    {
                        continue;
                    }
                    if let Some(expires_at) = attestation.expires_at {
                        if env.ledger().timestamp() > expires_at {
                            continue;
                        }
                    }
                    results.push_back(attestation);
                }
            }
        }

        results
    }

    /// List a subject's attestations with a cursor suitable for continued
    /// paging (#1563). Revoked and expired attestations are skipped without
    /// consuming a result slot; `next_cursor` always advances past the last
    /// index examined so callers can resume where this page stopped.
    pub fn get_attestations_by_subject(
        env: Env,
        subject: Address,
        offset: u64,
        limit: u32,
    ) -> AttestationPage {
        let max_page_size = Self::get_max_page_size(env.clone());
        let actual_limit = core::cmp::min(limit, max_page_size);
        let total_count: u64 = env
            .storage()
            .persistent()
            .get::<_, u64>(&StorageKey::SubjectCount(subject.clone()))
            .unwrap_or(0);
        let mut results = Vec::new(&env);
        let mut cursor = offset;

        if actual_limit > 0 {
            while cursor < total_count && results.len() < actual_limit {
                let index_key = StorageKey::SubjectAttestation(subject.clone(), cursor);
                cursor += 1;
                let Some(id) = env.storage().persistent().get::<_, u64>(&index_key) else {
                    continue;
                };
                let Some(mut attestation) = env
                    .storage()
                    .persistent()
                    .get::<_, Attestation>(&StorageKey::Attest(id))
                else {
                    continue;
                };
                if env
                    .storage()
                    .persistent()
                    .has(&StorageKey::AttestationRevoked(id))
                {
                    continue;
                }
                if let Some(expires_at) = attestation.expires_at {
                    if env.ledger().timestamp() > expires_at {
                        continue;
                    }
                }
                if Self::is_attestation_issuer_revoked(&env, &attestation) {
                    attestation.issuer_revoked = true;
                }
                results.push_back(attestation);
            }
        }

        AttestationPage {
            attestations: results,
            next_cursor: cursor,
            has_more: cursor < total_count,
        }
    }

    // -----------------------------------------------------------------------
    // Deterministic hash utilities
    // -----------------------------------------------------------------------

    /// Compute the canonical payload hash via the contract method.
    ///
    /// Off-chain callers should prefer this method over calling
    /// `deterministic_hash::compute_payload_hash` directly. Going through the
    /// Soroban host environment ensures that `Address` XDR serialisation uses
    /// the same host-side encoding as on-chain attestation submission, avoiding
    /// divergence that can occur when the module function is called outside the
    /// host context.
    pub fn compute_payload_hash_public(
        env: Env,
        subject: Address,
        timestamp: u64,
        data: Bytes,
    ) -> BytesN<32> {
        compute_payload_hash(&env, &subject, timestamp, &data)
    }

    pub fn verify_payload_hash(env: Env, attestation_id: u64, expected_hash: BytesN<32>) -> bool {
        let attestation = env
            .storage()
            .persistent()
            .get::<_, Attestation>(&StorageKey::Attest(attestation_id))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::AttestationNotFound));

        let stored: BytesN<32> = attestation
            .payload_hash
            .try_into()
            .unwrap_or_else(|_| panic_with_error!(&env, ErrorCode::StorageCorrupted));
        verify_payload_hash(&stored, &expected_hash)
    }

    // -----------------------------------------------------------------------
    // Session management
    // -----------------------------------------------------------------------

    pub fn create_session(env: Env, initiator: Address) -> u64 {
        Self::require_not_paused(&env);
        initiator.require_auth();
        let inst = env.storage().instance();
        let scnt_key = key_session_counter(&env);
        let session_id: u64 = inst.get(&scnt_key).unwrap_or(0u64);
        inst.set(&scnt_key, &(session_id + 1));
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        let now = env.ledger().timestamp();
        let session_ttl = Self::get_session_timeout_seconds(env.clone());
        let session = Session {
            session_id,
            initiator: initiator.clone(),
            created_at: now,
            operation_count: 0,
            expires_at: now.saturating_add(session_ttl),
        };
        let sess_key = StorageKey::Session(session_id);
        env.storage().persistent().set(&sess_key, &session);
        env.storage()
            .persistent()
            .extend_ttl(&sess_key, SESSION_LEDGER_TTL, SESSION_LEDGER_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (
                symbol_short!("session"),
                symbol_short!("created"),
                session_id,
            ),
            SessionCreatedEvent {
                session_id,
                initiator,
                timestamp: now,
            },
        ));

        session_id
    }

    /// Explicitly close a session before its natural expiry (#1428).
    ///
    /// `caller` must be the session initiator or the contract admin and must
    /// authorize the call. Sets `expires_at = now`, so every later
    /// session-linked operation fails with `ErrorCode::SessionExpired`, and
    /// emits a `("session", "closed", session_id)` event.
    ///
    /// # Panics
    /// * `SessionNotFound` if the session does not exist.
    /// * `UnauthorizedSession` if `caller` is neither the initiator nor the admin.
    /// * `SessionExpired` if the session is already expired or closed.
    pub fn close_session(env: Env, session_id: u64, caller: Address) {
        caller.require_auth();
        let sess_key = StorageKey::Session(session_id);
        let mut session: Session = env
            .storage()
            .persistent()
            .get::<_, Session>(&sess_key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::SessionNotFound));

        let admin: Option<Address> = env.storage().instance().get(&key_admin(&env));
        let is_admin = admin.map(|a| a == caller).unwrap_or(false);
        if caller != session.initiator && !is_admin {
            panic_with_error!(&env, ErrorCode::UnauthorizedSession);
        }

        let now = env.ledger().timestamp();
        if now >= session.expires_at {
            panic_with_error!(&env, ErrorCode::SessionExpired);
        }

        session.expires_at = now;
        env.storage().persistent().set(&sess_key, &session);
        env.storage()
            .persistent()
            .extend_ttl(&sess_key, SESSION_LEDGER_TTL, SESSION_LEDGER_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (
                symbol_short!("session"),
                symbol_short!("closed"),
                session_id,
            ),
            SessionClosed {
                session_id,
                closed_by: caller,
                closed_at: now,
            },
        ));
    }

    // get_session, get_audit_log, get_session_operation_count defined later in the session-aware section.

    // -----------------------------------------------------------------------
    // Quote management
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn submit_quote(
        env: Env,
        anchor: Address,
        base_asset: String,
        quote_asset: String,
        rate: u64,
        fee_percentage: u32,
        minimum_amount: u64,
        maximum_amount: u64,
        valid_until: u64,
    ) -> u64 {
        Self::require_not_paused(&env);
        anchor.require_auth();
        Self::check_attestor(&env, &anchor);
        Self::require_attestor_active(&env, &anchor);

        let services_record = env
            .storage()
            .persistent()
            .get::<_, AnchorServices>(&StorageKey::Services(anchor.clone()))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::ServicesNotConfigured));
        if !services_record.services.contains(SERVICE_QUOTES) {
            panic_with_error!(&env, ErrorCode::ServicesNotConfigured);
        }

        // Validate quote parameters
        Self::validate_quote_params(
            &env,
            rate,
            fee_percentage,
            minimum_amount,
            maximum_amount,
            valid_until,
        );

        let inst = env.storage().instance();
        let qcnt_key = key_quote_counter(&env);
        let next: u64 = inst.get(&qcnt_key).unwrap_or(0u64) + 1;
        inst.set(&qcnt_key, &next);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        let quote = Quote {
            quote_id: next,
            anchor: anchor.clone(),
            base_asset: base_asset.clone(),
            quote_asset: quote_asset.clone(),
            rate,
            fee_percentage,
            minimum_amount,
            maximum_amount,
            valid_until,
        };
        let q_key = StorageKey::Quote(anchor.clone(), next);
        env.storage().persistent().set(&q_key, &quote);
        env.storage()
            .persistent()
            .extend_ttl(&q_key, PERSISTENT_TTL, PERSISTENT_TTL);

        Self::index_new_quote(&env, &anchor, &quote);

        let lq_key = StorageKey::LatestQuote(anchor.clone());
        env.storage().persistent().set(&lq_key, &next);
        env.storage()
            .persistent()
            .extend_ttl(&lq_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("quote"), symbol_short!("submit"), next),
            QuoteSubmitEvent {
                quote_id: next,
                anchor,
                base_asset,
                quote_asset,
                rate,
                valid_until,
            },
        ));

        next
    }

    pub fn receive_quote(env: Env, receiver: Address, anchor: Address, quote_id: u64) -> Quote {
        receiver.require_auth();
        let q_key = StorageKey::Quote(anchor.clone(), quote_id);
        let quote: Quote = env
            .storage()
            .persistent()
            .get(&q_key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::QuoteNotFound));

        // Reject cancelled quotes (#1508).
        if env
            .storage()
            .persistent()
            .has(&StorageKey::QuoteCancelled(anchor.clone(), quote_id))
        {
            panic_with_error!(&env, ErrorCode::QuoteCancelled);
        }

        // Reject expired quotes — ErrorCode::StaleQuote (#1349).
        if env.ledger().timestamp() > quote.valid_until {
            panic_with_error!(&env, ErrorCode::StaleQuote);
        }

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("quote"), symbol_short!("received"), quote_id),
            QuoteReceivedEvent {
                quote_id,
                receiver,
                timestamp: env.ledger().timestamp(),
            },
        ));

        quote
    }

    /// Cancel an outstanding quote before it expires (anchor auth, #1508).
    ///
    /// Cancelled quotes are rejected by `receive_quote` and skipped by routing.
    pub fn cancel_quote(env: Env, anchor: Address, quote_id: u64) {
        anchor.require_auth();
        let q_key = StorageKey::Quote(anchor.clone(), quote_id);
        let quote: Quote = env
            .storage()
            .persistent()
            .get(&q_key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::QuoteNotFound));
        let c_key = StorageKey::QuoteCancelled(anchor.clone(), quote_id);
        if env.storage().persistent().has(&c_key) {
            panic_with_error!(&env, ErrorCode::QuoteCancelled);
        }
        env.storage().persistent().set(&c_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&c_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Drop from the per-anchor index (#1510).
        let idx_key = StorageKey::AnchorQuotes(anchor.clone());
        if let Some(ids) = env.storage().persistent().get::<_, Vec<u64>>(&idx_key) {
            let mut kept: Vec<u64> = Vec::new(&env);
            for id in ids.iter() {
                if id != quote_id {
                    kept.push_back(id);
                }
            }
            env.storage().persistent().set(&idx_key, &kept);
            env.storage()
                .persistent()
                .extend_ttl(&idx_key, PERSISTENT_TTL, PERSISTENT_TTL);
        }

        // Routing only considers the latest quote, so cancelling it removes the
        // anchor from the pair index (#1511).
        let latest: Option<u64> = env
            .storage()
            .persistent()
            .get(&StorageKey::LatestQuote(anchor.clone()));
        if latest == Some(quote_id) {
            Self::remove_from_pair_index(&env, &quote.base_asset, &quote.quote_asset, &anchor);
        }

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("quote"), symbol_short!("cancel"), quote_id),
            QuoteCancelledEvent {
                quote_id,
                anchor,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    /// Paginated list of an anchor's active (unexpired, uncancelled) quotes (#1510).
    ///
    /// `limit` is clamped to `MaxPageSize`.
    pub fn list_quotes(env: Env, anchor: Address, offset: u32, limit: u32) -> Vec<Quote> {
        let max = Self::get_max_page_size(env.clone());
        let limit = limit.min(max);
        let mut out: Vec<Quote> = Vec::new(&env);
        if limit == 0 {
            return out;
        }
        let now = env.ledger().timestamp();
        let ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&StorageKey::AnchorQuotes(anchor.clone()))
            .unwrap_or_else(|| Vec::new(&env));
        let mut skipped: u32 = 0;
        for id in ids.iter() {
            if env
                .storage()
                .persistent()
                .has(&StorageKey::QuoteCancelled(anchor.clone(), id))
            {
                continue;
            }
            let quote: Quote = match env
                .storage()
                .persistent()
                .get(&StorageKey::Quote(anchor.clone(), id))
            {
                Some(q) => q,
                None => continue,
            };
            if quote.valid_until <= now {
                continue;
            }
            if skipped < offset {
                skipped += 1;
                continue;
            }
            out.push_back(quote);
            if out.len() >= limit {
                break;
            }
        }
        out
    }

    /// Update the per-anchor and per-pair indexes for a newly submitted quote.
    /// Must be called before `LatestQuote` is overwritten.
    fn index_new_quote(env: &Env, anchor: &Address, quote: &Quote) {
        let now = env.ledger().timestamp();

        // Per-anchor index: prune expired/cancelled entries, then append (#1510).
        let idx_key = StorageKey::AnchorQuotes(anchor.clone());
        let ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&idx_key)
            .unwrap_or_else(|| Vec::new(env));
        let mut kept: Vec<u64> = Vec::new(env);
        for id in ids.iter() {
            if env
                .storage()
                .persistent()
                .has(&StorageKey::QuoteCancelled(anchor.clone(), id))
            {
                continue;
            }
            match env
                .storage()
                .persistent()
                .get::<_, Quote>(&StorageKey::Quote(anchor.clone(), id))
            {
                Some(q) if q.valid_until > now => kept.push_back(id),
                _ => {}
            }
        }
        kept.push_back(quote.quote_id);
        env.storage().persistent().set(&idx_key, &kept);
        env.storage()
            .persistent()
            .extend_ttl(&idx_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Pair index (#1511): move the anchor from its previous latest quote's
        // pair to this quote's pair.
        if let Some(prev_id) = env
            .storage()
            .persistent()
            .get::<_, u64>(&StorageKey::LatestQuote(anchor.clone()))
        {
            if let Some(prev) = env
                .storage()
                .persistent()
                .get::<_, Quote>(&StorageKey::Quote(anchor.clone(), prev_id))
            {
                if prev.base_asset != quote.base_asset || prev.quote_asset != quote.quote_asset {
                    Self::remove_from_pair_index(env, &prev.base_asset, &prev.quote_asset, anchor);
                }
            }
        }
        let pair_key = StorageKey::PairAnchors(quote.base_asset.clone(), quote.quote_asset.clone());
        let mut pair: Vec<Address> = env
            .storage()
            .persistent()
            .get(&pair_key)
            .unwrap_or_else(|| Vec::new(env));
        if !pair.contains(anchor) {
            pair.push_back(anchor.clone());
            env.storage().persistent().set(&pair_key, &pair);
        }
        env.storage()
            .persistent()
            .extend_ttl(&pair_key, PERSISTENT_TTL, PERSISTENT_TTL);
    }

    fn remove_from_pair_index(
        env: &Env,
        base_asset: &String,
        quote_asset: &String,
        anchor: &Address,
    ) {
        let pair_key = StorageKey::PairAnchors(base_asset.clone(), quote_asset.clone());
        let pair: Vec<Address> = match env.storage().persistent().get(&pair_key) {
            Some(p) => p,
            None => return,
        };
        if !pair.contains(anchor) {
            return;
        }
        let mut kept: Vec<Address> = Vec::new(env);
        for a in pair.iter() {
            if &a != anchor {
                kept.push_back(a);
            }
        }
        env.storage().persistent().set(&pair_key, &kept);
        env.storage()
            .persistent()
            .extend_ttl(&pair_key, PERSISTENT_TTL, PERSISTENT_TTL);
    }

    /// Anchors whose latest quote covers the given asset pair (#1511).
    pub fn get_pair_anchors(env: Env, base_asset: String, quote_asset: String) -> Vec<Address> {
        env.storage()
            .persistent()
            .get(&StorageKey::PairAnchors(base_asset, quote_asset))
            .unwrap_or_else(|| Vec::new(&env))
    }

    // -----------------------------------------------------------------------
    // Audit log pruning helper
    // -----------------------------------------------------------------------

    /// Prune oldest audit log entries if the log has exceeded `max_audit_log_size`.
    ///
    /// Uses a monotonically increasing `log_id` counter (total entries ever written)
    /// and a separate `offset` (first live entry). The live window is
    /// `[offset, log_id)`. When `log_id - offset > max_size`, we advance `offset`
    /// and delete the stale entries, then emit `AuditLogPruned`.
    fn maybe_prune_audit_log(env: &Env, log_id: u64) {
        let inst = env.storage().instance();
        let max_size: u64 = inst.get(&StorageKey::AuditLogMaxSize).unwrap_or(u64::MAX);
        let offset: u64 = inst.get(&key_audit_log_offset(env)).unwrap_or(0u64);
        let live_count = log_id.saturating_sub(offset); // entries [offset, log_id)
        if live_count <= max_size {
            return;
        }
        let to_prune = live_count - max_size;
        for i in 0..to_prune {
            let old_key = StorageKey::AuditLog(offset + i);
            env.storage().persistent().remove(&old_key);
        }
        let new_offset = offset + to_prune;
        inst.set(&key_audit_log_offset(env), &new_offset);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("audit"), symbol_short!("pruned")),
            AuditLogPruned {
                pruned_count: to_prune,
                new_offset,
            },
        ));
    }

    // -----------------------------------------------------------------------
    // Session-aware attestation
    // -----------------------------------------------------------------------

    pub fn submit_attestation_with_session(
        env: Env,
        session_id: u64,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
        expires_at: Option<u64>,
    ) -> u64 {
        Self::submit_session_with_schema(
            env,
            session_id,
            issuer,
            subject,
            timestamp,
            payload_hash,
            signature,
            expires_at,
            None,
        )
    }

    /// Session-aware submission with an optional registered payload `schema_id`.
    pub fn submit_session_with_schema(
        env: Env,
        session_id: u64,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
        expires_at: Option<u64>,
        schema_id: Option<Symbol>,
    ) -> u64 {
        Self::require_not_paused(&env);
        if let Err(e) = Self::check_session_expiry(&env, session_id) {
            panic_with_error!(&env, e);
        }
        let session = Self::get_session(env.clone(), session_id);
        if session.initiator != issuer {
            panic_with_error!(&env, ErrorCode::UnauthorizedAttestor);
        }
        issuer.require_auth();
        Self::check_attestor(&env, &issuer);
        Self::validate_schema_id(&env, &schema_id);
        // Enforce per-issuer rate limit, keeping parity with submit_attestation
        // and submit_with_request_id.
        if let Err(e) = crate::rate_limiter::RateLimiter::check_and_increment(&env, &issuer) {
            panic_with_error!(&env, e);
        }
        Self::check_timestamp(&env, timestamp);
        Self::verify_attestation_signature(
            &env,
            &issuer,
            &subject,
            timestamp,
            &payload_hash,
            &signature,
        );

        let used_key = StorageKey::Used(payload_hash.clone());
        if env.storage().persistent().has(&used_key) {
            panic_with_error!(&env, ErrorCode::ReplayAttack);
        }

        let id = Self::next_attestation_id(&env);
        Self::store_attestation(
            &env,
            id,
            issuer.clone(),
            subject.clone(),
            timestamp,
            payload_hash.clone(),
            signature,
            expires_at,
            schema_id,
        );

        env.storage().persistent().set(&used_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&used_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Get and increment session operation count
        let sopcnt_key = StorageKey::SessionOpCount(session_id);
        let op_index: u64 = env.storage().persistent().get(&sopcnt_key).unwrap_or(0u64);
        env.storage().persistent().set(&sopcnt_key, &(op_index + 1));
        env.storage()
            .persistent()
            .extend_ttl(&sopcnt_key, PERSISTENT_TTL, PERSISTENT_TTL);

        let inst = env.storage().instance();
        let acnt_key = key_audit_counter(&env);
        let log_id: u64 = inst.get(&acnt_key).unwrap_or(0u64);
        let projected = log_id + 1;
        Self::maybe_prune_audit_log(&env, projected);
        inst.set(&acnt_key, &projected);

        let now = env.ledger().timestamp();
        let audit = AuditLog {
            log_id,
            session_id,
            actor: issuer.clone(),
            operation: OperationContext {
                session_id,
                operation_index: op_index,
                operation_type: String::from_str(&env, "attest"),
                timestamp: now,
                status: String::from_str(&env, "success"),
                result_summary: String::from_str(&env, &alloc::format!("attestation_id={}", id)),
                error_code: None,
                attempt_number: 0,
            },
        };
        let audit_key = StorageKey::AuditLog(log_id);
        env.storage().persistent().set(&audit_key, &audit);
        env.storage()
            .persistent()
            .extend_ttl(&audit_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (
                symbol_short!("attest"),
                symbol_short!("recorded"),
                id,
                subject.clone(),
            ),
            AttestEvent {
                subject,
                payload_hash,
                timestamp,
            },
        ));
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("audit"), symbol_short!("logged"), log_id),
            AuditLogEvent {
                log_id,
                session_id,
                operation_index: op_index,
                operation_type: String::from_str(&env, "attest"),
                status: String::from_str(&env, "success"),
            },
        ));

        id
    }

    pub fn register_attestor_with_session(
        env: Env,
        session_id: u64,
        attestor: Address,
        sep10_token: String,
        sep10_issuer: Address,
    ) {
        Self::require_not_paused(&env);
        if let Err(e) = Self::check_session_expiry(&env, session_id) {
            panic_with_error!(&env, e);
        }
        Self::require_admin(&env);
        Self::require_admin_session(&env, session_id);
        Self::verify_sep10_token_matches_attestor(&env, &sep10_token, &sep10_issuer, &attestor);
        Self::validate_stellar_address(&env, &attestor);

        // #1354: delegate to shared core (also fixes #1353 — unified event topics).
        Self::register_attestor_core(&env, attestor.clone());

        let sopcnt_key = StorageKey::SessionOpCount(session_id);
        let op_index: u64 = env.storage().persistent().get(&sopcnt_key).unwrap_or(0u64);
        env.storage().persistent().set(&sopcnt_key, &(op_index + 1));
        env.storage()
            .persistent()
            .extend_ttl(&sopcnt_key, PERSISTENT_TTL, PERSISTENT_TTL);

        let inst = env.storage().instance();
        let acnt_key = key_audit_counter(&env);
        let log_id: u64 = inst.get(&acnt_key).unwrap_or(0u64);
        let projected = log_id + 1;
        Self::maybe_prune_audit_log(&env, projected);
        inst.set(&acnt_key, &projected);

        let admin: Address = inst
            .get::<_, Address>(&key_admin(&env))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::NotInitialized));
        let now = env.ledger().timestamp();
        let audit = AuditLog {
            log_id,
            session_id,
            actor: admin,
            operation: OperationContext {
                session_id,
                operation_index: op_index,
                operation_type: String::from_str(&env, "register"),
                timestamp: now,
                status: String::from_str(&env, "success"),
                result_summary: String::from_str(&env, "attestor_registered"),
                error_code: None,
                attempt_number: 0,
            },
        };
        let audit_key = StorageKey::AuditLog(log_id);
        env.storage().persistent().set(&audit_key, &audit);
        env.storage()
            .persistent()
            .extend_ttl(&audit_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("audit"), symbol_short!("logged"), log_id),
            AuditLogEvent {
                log_id,
                session_id,
                operation_index: op_index,
                operation_type: String::from_str(&env, "register"),
                status: String::from_str(&env, "success"),
            },
        ));
    }

    pub fn revoke_attestor_with_session(env: Env, session_id: u64, attestor: Address) {
        Self::require_not_paused(&env);
        if let Err(e) = Self::check_session_expiry(&env, session_id) {
            panic_with_error!(&env, e);
        }
        Self::require_admin(&env);
        Self::require_admin_session(&env, session_id);

        // #1354: delegate to shared core (also fixes #1353 — unified event topics).
        // The core removes the attestor, decrements the count and updates the list.
        Self::revoke_attestor_core(&env, attestor.clone());

        let sopcnt_key = StorageKey::SessionOpCount(session_id);
        let op_index: u64 = env.storage().persistent().get(&sopcnt_key).unwrap_or(0u64);
        env.storage().persistent().set(&sopcnt_key, &(op_index + 1));
        env.storage()
            .persistent()
            .extend_ttl(&sopcnt_key, PERSISTENT_TTL, PERSISTENT_TTL);

        let inst = env.storage().instance();
        let acnt_key = key_audit_counter(&env);
        let log_id: u64 = inst.get(&acnt_key).unwrap_or(0u64);
        let projected = log_id + 1;
        Self::maybe_prune_audit_log(&env, projected);
        inst.set(&acnt_key, &projected);

        let admin: Address = inst
            .get::<_, Address>(&key_admin(&env))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::NotInitialized));
        let now = env.ledger().timestamp();
        let audit = AuditLog {
            log_id,
            session_id,
            actor: admin,
            operation: OperationContext {
                session_id,
                operation_index: op_index,
                operation_type: String::from_str(&env, "revoke"),
                timestamp: now,
                status: String::from_str(&env, "success"),
                result_summary: String::from_str(&env, "attestor_revoked"),
                error_code: None,
                attempt_number: 0,
            },
        };
        let audit_key = StorageKey::AuditLog(log_id);
        env.storage().persistent().set(&audit_key, &audit);
        env.storage()
            .persistent()
            .extend_ttl(&audit_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("audit"), symbol_short!("logged"), log_id),
            AuditLogEvent {
                log_id,
                session_id,
                operation_index: op_index,
                operation_type: String::from_str(&env, "revoke"),
                status: String::from_str(&env, "success"),
            },
        ));
    }

    pub fn get_session(env: Env, session_id: u64) -> Session {
        env.storage()
            .persistent()
            .get::<_, Session>(&StorageKey::Session(session_id))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::SessionNotFound))
    }

    pub fn get_audit_log(env: Env, log_id: u64) -> AuditLog {
        env.storage()
            .persistent()
            .get::<_, AuditLog>(&StorageKey::AuditLog(log_id))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::AuditLogNotFound))
    }

    /// Return audit log entries in [from_id, to_id], capped at 100 entries.
    /// IDs that have no stored entry are silently skipped.
    pub fn get_audit_log_range(env: Env, from_id: u64, to_id: u64) -> Vec<AuditLog> {
        let mut result = Vec::new(&env);
        if from_id > to_id {
            return result;
        }
        let cap: u64 = 100;
        let end = if to_id.saturating_sub(from_id) >= cap {
            from_id.saturating_add(cap - 1)
        } else {
            to_id
        };
        let mut id = from_id;
        while id <= end {
            if let Some(log) = env
                .storage()
                .persistent()
                .get::<_, AuditLog>(&StorageKey::AuditLog(id))
            {
                result.push_back(log);
            }
            if id == end {
                break;
            }
            id += 1;
        }
        result
    }

    pub fn get_session_operation_count(env: Env, session_id: u64) -> Option<u64> {
        let sess_key = StorageKey::Session(session_id);
        let session: Session = env.storage().persistent().get::<_, Session>(&sess_key)?;
        let now = env.ledger().timestamp();
        if now >= session.expires_at {
            return None;
        }
        if let Err(e) = Self::check_session_expiry(&env, session_id) {
            panic_with_error!(&env, e);
        }
        Some(
            env.storage()
                .persistent()
                .get::<_, u64>(&StorageKey::SessionOpCount(session_id))
                .unwrap_or(0),
        )
    }

    /// Returns the current audit log pruning offset — the ID of the first live
    /// audit log entry.  Any log ID below this value has been pruned and is no
    /// longer available in storage.
    ///
    /// Callers can use this to detect gaps in a session's audit trail:
    /// if `log_id < get_audit_log_offset()` the entry was intentionally pruned,
    /// not lost.  Returns `0` when no pruning has occurred yet.
    pub fn get_audit_log_offset(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&key_audit_log_offset(&env))
            .unwrap_or(0u64)
    }

    // -----------------------------------------------------------------------
    // Metadata cache
    // -----------------------------------------------------------------------

    pub fn cache_metadata(env: Env, anchor: Address, metadata: AnchorMetadata, ttl_seconds: u64) {
        Self::require_admin(&env);
        if ttl_seconds > MAX_TTL_SECONDS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        // Issue #259: skip write if metadata is unchanged.
        // ttl_seconds=0 entries live in persistent storage (never network-evicted);
        // all other entries live in temporary storage.
        if metadata.reputation_score > 10000 || metadata.uptime_percentage > 10000 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let key = StorageKey::MetadataCache(anchor.clone());
        let existing: Option<MetadataCache> = env
            .storage()
            .persistent()
            .get(&key)
            .or_else(|| env.storage().temporary().get(&key));
        if let Some(existing) = existing {
            let m = &existing.metadata;
            if m.anchor == metadata.anchor
                && m.reputation_score == metadata.reputation_score
                && m.liquidity_score == metadata.liquidity_score
                && m.uptime_percentage == metadata.uptime_percentage
                && m.total_volume == metadata.total_volume
                && m.average_settlement_time == metadata.average_settlement_time
                && m.is_active == metadata.is_active
            {
                return;
            }
        }
        let now = env.ledger().timestamp();
        let entry = MetadataCache {
            metadata,
            cached_at: now,
            ttl_seconds,
        };
        if ttl_seconds == 0 {
            // Persistent storage is not subject to network-level eviction within
            // its TTL window, so ttl_seconds=0 ("never expire at app level") is
            // backed by storage that won't disappear under the contract's feet.
            // #1359: evict any prior temporary entry so it cannot shadow this one.
            env.storage().temporary().remove(&key);
            env.storage().persistent().set(&key, &entry);
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        } else {
            let ledger_ttl = if ttl_seconds > MIN_TEMP_TTL as u64 {
                ttl_seconds as u32
            } else {
                MIN_TEMP_TTL
            };
            env.storage().temporary().set(&key, &entry);
            env.storage()
                .temporary()
                .extend_ttl(&key, ledger_ttl, ledger_ttl);
        }

        Self::add_to_cached_anchors(&env, &anchor);

        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("mcache")),
            MetadataCached {
                anchor,
                ttl_seconds,
                timestamp: now,
            },
        ));
    }

    pub fn get_cached_metadata(env: Env, anchor: Address) -> AnchorMetadata {
        let key = StorageKey::MetadataCache(anchor);
        // ttl_seconds=0 entries are stored persistently; all others are temporary.
        let entry: MetadataCache = env
            .storage()
            .persistent()
            .get(&key)
            .or_else(|| env.storage().temporary().get(&key))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::CacheNotFound));
        let now = env.ledger().timestamp();
        // ttl_seconds = 0 means "never expire at app level" — skip the expiry check
        if entry.ttl_seconds != 0 && entry.cached_at.saturating_add(entry.ttl_seconds) <= now {
            panic_with_error!(&env, ErrorCode::CacheExpired);
        }
        entry.metadata
    }

    /// Issue #260: returns seconds elapsed since the metadata cache entry was written,
    /// or `Err(CacheNotFound)` if no cache entry exists for the anchor.
    /// `Ok(0)` means the entry was just cached at the current ledger timestamp.
    pub fn get_cache_age_seconds(env: Env, anchor: Address) -> Result<u64, ErrorCode> {
        let key = StorageKey::MetadataCache(anchor);
        let entry: MetadataCache = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ErrorCode::CacheNotFound)
            .or_else(|_| {
                env.storage()
                    .temporary()
                    .get(&key)
                    .ok_or(ErrorCode::CacheNotFound)
            })?;
        let now = env.ledger().timestamp();
        Ok(now.saturating_sub(entry.cached_at))
    }

    // #272: return the cached data so callers avoid a second storage read.
    pub fn refresh_metadata_cache(env: Env, anchor: Address) -> AnchorMetadata {
        Self::require_admin(&env);
        let key = StorageKey::MetadataCache(anchor.clone());
        let entry: MetadataCache = env
            .storage()
            .persistent()
            .get(&key)
            .or_else(|| env.storage().temporary().get(&key))
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::CacheNotFound));
        let metadata = entry.metadata.clone();
        // Remove from whichever storage tier holds the entry.
        env.storage().persistent().remove(&key);
        env.storage().temporary().remove(&key);

        // Issue #276: remove from CACHED_ANCHORS set
        let list_key = soroban_sdk::vec![&env, symbol_short!("CANCHORS")];
        if let Some(list) = env.storage().persistent().get::<_, Vec<Address>>(&list_key) {
            let mut new_list = Vec::new(&env);
            for a in list.iter() {
                if a != anchor {
                    new_list.push_back(a);
                }
            }
            env.storage().persistent().set(&list_key, &new_list);
            env.storage()
                .persistent()
                .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
        metadata
    }
    /// Computes a health score (0-100) for an anchor based on cached metadata.
    ///
    /// # Formula
    ///
    /// The health score is a weighted combination of three metrics:
    /// - **Uptime (40%)**: `uptime_percentage / 100` (0-10000 scale → 0-100)
    /// - **Reputation (35%)**: `reputation_score / 100` (0-10000 scale → 0-100)
    /// - **Settlement Speed (25%)**: Inverse of `average_settlement_time`, normalized
    ///
    /// Settlement speed scoring:
    /// - 0-300s: 100 points (excellent)
    /// - 301-600s: 80 points (good)
    /// - 601-1800s: 60 points (acceptable)
    /// - 1801-3600s: 40 points (slow)
    /// - >3600s: 20 points (very slow)
    ///
    /// Final score = (uptime_weight × uptime_score) + (reputation_weight × reputation_score) + (speed_weight × speed_score)
    ///
    /// # Errors
    ///
    /// - `CacheNotFound` (49): No metadata cached for this anchor
    /// - `CacheExpired` (48): Metadata cache has expired
    ///
    /// # Example
    ///
    /// ```ignore
    /// let score = contract.get_anchor_health_score(&env, &anchor_addr);
    /// // score is 0-100, where 100 is perfect health
    /// ```
    pub fn get_anchor_health_score(env: Env, anchor: Address) -> u32 {
        // Retrieve cached metadata (will panic with CacheNotFound or CacheExpired if unavailable)
        let metadata = Self::get_cached_metadata(env.clone(), anchor);

        // Weight constants (must sum to 100)
        const UPTIME_WEIGHT: u64 = 40;
        const REPUTATION_WEIGHT: u64 = 35;
        const SPEED_WEIGHT: u64 = 25;
        const SCALE_FACTOR: u64 = 100; // Fixed-point scaling to preserve precision

        // 1. Uptime score: scale from 0-10000 to 0-100 using fixed-point arithmetic
        // Multiply by SCALE_FACTOR before dividing to preserve decimal precision
        let uptime_score = (metadata.uptime_percentage as u64 * SCALE_FACTOR) / 100;

        // 2. Reputation score: scale from 0-10000 to 0-100 using fixed-point arithmetic
        let reputation_score = (metadata.reputation_score as u64 * SCALE_FACTOR) / 100;

        // 3. Settlement speed score: tiered scoring based on settlement time
        let speed_score = if metadata.average_settlement_time <= 300 {
            100 * SCALE_FACTOR // Excellent: ≤5 minutes
        } else if metadata.average_settlement_time <= 600 {
            80 * SCALE_FACTOR // Good: 5-10 minutes
        } else if metadata.average_settlement_time <= 1800 {
            60 * SCALE_FACTOR // Acceptable: 10-30 minutes
        } else if metadata.average_settlement_time <= 3600 {
            40 * SCALE_FACTOR // Slow: 30-60 minutes
        } else {
            20 * SCALE_FACTOR // Very slow: >1 hour
        };

        // Calculate weighted health score using fixed-point arithmetic
        // All intermediate values are scaled by SCALE_FACTOR, so divide once at the end
        let weighted_sum = UPTIME_WEIGHT * uptime_score
            + REPUTATION_WEIGHT * reputation_score
            + SPEED_WEIGHT * speed_score;

        // Divide by (100 * SCALE_FACTOR) to get final score: 100 for weights, SCALE_FACTOR for precision
        let health_score = weighted_sum / (100 * SCALE_FACTOR);

        // Ensure score is capped at 100

        // The getter is read-only and returns the score unconditionally; policy
        // checks against the configured minimum live in `is_anchor_healthy`.
        if health_score > 100 {
            100
        } else {
            health_score as u32
        }
    }

    /// Returns `true` when the anchor's health score meets the configured
    /// minimum acceptable score (set via `set_health_failure_threshold`).
    ///
    /// When no threshold is configured (or it is `0`) every anchor with a
    /// computable score is considered healthy. Unlike `get_anchor_health_score`,
    /// a score below the threshold is reported as `false` rather than an error,
    /// so callers can distinguish "anchor unhealthy" from bad input.
    ///
    /// # Errors
    ///
    /// - `CacheNotFound` (49): No metadata cached for this anchor
    /// - `CacheExpired` (48): Metadata cache has expired
    ///
    /// # Example
    ///
    /// ```ignore
    /// if !client.is_anchor_healthy(&anchor_addr) {
    ///     // skip this anchor when routing
    /// }
    /// ```
    pub fn is_anchor_healthy(env: Env, anchor: Address) -> bool {
        let score = Self::get_anchor_health_score(env.clone(), anchor);
        let threshold: u32 = env
            .storage()
            .instance()
            .get(&key_health_threshold(&env))
            .unwrap_or(0u32);
        threshold == 0 || score >= threshold
    }

    /// Issue #276: list all anchors that currently have active metadata cache entries.
    ///
    /// Filters out any anchor whose temporary cache keys have all been evicted, and
    /// writes the pruned list back to persistent storage so CANCHORS does not grow
    /// unboundedly after natural TTL eviction.
    pub fn list_cached_anchors(env: Env) -> Vec<Address> {
        let list_key = soroban_sdk::vec![&env, symbol_short!("CANCHORS")];
        let list: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(&env));

        let mut active = Vec::new(&env);
        let mut pruned = false;
        for anchor in list.iter() {
            let meta_key = StorageKey::MetadataCache(anchor.clone());
            let caps_key = StorageKey::CapabilitiesCache(anchor.clone());
            let toml_key = StorageKey::TomlCache(anchor.clone());
            if env.storage().temporary().has(&meta_key)
                || env.storage().persistent().has(&meta_key)
                || env.storage().temporary().has(&caps_key)
                || env.storage().temporary().has(&toml_key)
            {
                active.push_back(anchor);
            } else {
                // All temp entries for this anchor have been evicted; mark for pruning.
                pruned = true;
            }
        }

        // Write back the pruned list so stale entries don't accumulate in persistent storage.
        if pruned {
            env.storage().persistent().set(&list_key, &active);
            env.storage()
                .persistent()
                .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);
        }

        active
    }

    // -----------------------------------------------------------------------
    // Capabilities cache
    // -----------------------------------------------------------------------

    pub fn cache_capabilities(
        env: Env,
        anchor: Address,
        toml_url: String,
        capabilities: Vec<u32>,
        ttl_seconds: u64,
    ) {
        Self::require_admin(&env);
        if ttl_seconds > MAX_TTL_SECONDS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }

        // Issue #280: Validate toml_url before caching
        let len = toml_url.len() as usize;
        let mut buf = [0u8; 256];
        if len > 256 {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }
        toml_url.copy_into_slice(&mut buf[..len]);
        let url_str = core::str::from_utf8(&buf[..len]).unwrap_or("");
        if crate::domain_validator::validate_anchor_domain(url_str).is_err() {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }

        // #1432: reject empty, duplicated or unknown service codes, same as
        // `configure_services`, so the cache cannot hold invalid capabilities.
        if let Err(e) = Self::validate_service_codes(&env, &capabilities) {
            panic_with_error!(&env, e);
        }

        let now = env.ledger().timestamp();
        let entry = CapabilitiesCache {
            toml_url,
            capabilities,
            cached_at: now,
            ttl_seconds,
        };
        let key = StorageKey::CapabilitiesCache(anchor.clone());
        let ledger_ttl = if ttl_seconds > MIN_TEMP_TTL as u64 {
            ttl_seconds as u32
        } else {
            MIN_TEMP_TTL
        };
        env.storage().temporary().set(&key, &entry);
        env.storage()
            .temporary()
            .extend_ttl(&key, ledger_ttl, ledger_ttl);

        Self::add_to_cached_anchors(&env, &anchor);

        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("ccache")),
            CapabilitiesCached {
                anchor,
                ttl_seconds,
                timestamp: now,
            },
        ));
    }

    pub fn get_cached_capabilities(env: Env, anchor: Address) -> CapabilitiesCache {
        let key = StorageKey::CapabilitiesCache(anchor);
        let entry: CapabilitiesCache = env
            .storage()
            .temporary()
            .get(&key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::CacheNotFound));
        let now = env.ledger().timestamp();
        // ttl_seconds = 0 means "never expire" — skip the expiry check to prevent refresh loops
        if entry.ttl_seconds != 0 && entry.cached_at.saturating_add(entry.ttl_seconds) <= now {
            panic_with_error!(&env, ErrorCode::CacheExpired);
        }
        entry
    }

    pub fn refresh_capabilities_cache(env: Env, anchor: Address) {
        Self::require_admin(&env);
        let key = StorageKey::CapabilitiesCache(anchor.clone());
        env.storage().temporary().remove(&key);

        // If no other cache entries remain for this anchor, remove it from CANCHORS.
        let meta_key = StorageKey::MetadataCache(anchor.clone());
        let toml_key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&meta_key) && !env.storage().temporary().has(&toml_key) {
            let list_key = soroban_sdk::vec![&env, symbol_short!("CANCHORS")];
            if let Some(list) = env.storage().persistent().get::<_, Vec<Address>>(&list_key) {
                let mut new_list = Vec::new(&env);
                for a in list.iter() {
                    if a != anchor {
                        new_list.push_back(a);
                    }
                }
                env.storage().persistent().set(&list_key, &new_list);
                env.storage()
                    .persistent()
                    .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);
            }
        }
    }

    /// Issue #258/#463: admin-only emergency flush of all MetadataCache,
    /// CapabilitiesCache, and TomlCache entries for every tracked anchor.
    /// Emits a `CacheInvalidated` event with the count of cleared entries.
    pub fn invalidate_all_caches(env: Env) {
        Self::require_admin(&env);
        let list_key = soroban_sdk::vec![&env, symbol_short!("CANCHORS")];
        let anchors: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(&env));

        let mut count: u32 = 0;
        for anchor in anchors.iter() {
            let meta_key = StorageKey::MetadataCache(anchor.clone());
            if env.storage().temporary().has(&meta_key) {
                env.storage().temporary().remove(&meta_key);
                count += 1;
            }
            if env.storage().persistent().has(&meta_key) {
                env.storage().persistent().remove(&meta_key);
                count += 1;
            }
            let caps_key = StorageKey::CapabilitiesCache(anchor.clone());
            if env.storage().temporary().has(&caps_key) {
                env.storage().temporary().remove(&caps_key);
                count += 1;
            }
            // Issue #463: also flush cached stellar.toml entries
            let toml_key = StorageKey::TomlCache(anchor.clone());
            if env.storage().temporary().has(&toml_key) {
                env.storage().temporary().remove(&toml_key);
                count += 1;
            }
        }

        // Clear the anchor list
        let empty: Vec<Address> = Vec::new(&env);
        env.storage().persistent().set(&list_key, &empty);
        env.storage()
            .persistent()
            .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("cache"), symbol_short!("invall")),
            count,
        ));
    }

    // -----------------------------------------------------------------------
    // Storage migration helpers
    // -----------------------------------------------------------------------

    /// Migrate storage state during schema upgrades.
    ///
    /// This function allows administrators to transform legacy storage keys
    /// into new formats during contract schema migrations. It can be used to:
    /// - Rename storage keys
    /// - Restructure stored values
    /// - Clean up deprecated storage entries
    ///
    /// Admin-only access is enforced.
    pub fn migrate(env: Env, migration_name: String) {
        Self::require_admin(&env);
        let inst = env.storage().instance();

        // Validate migration_name: Symbol is limited to 32 chars from charset [a-zA-Z0-9_]
        let name_len = migration_name.len() as usize;
        if name_len > 32 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let mut name_buf = [0u8; 32];
        migration_name.copy_into_slice(&mut name_buf[..name_len]);
        for &byte in name_buf[..name_len].iter() {
            let is_valid = byte.is_ascii_lowercase()
                || byte.is_ascii_uppercase()
                || byte.is_ascii_digit()
                || byte == b'_';
            if !is_valid {
                panic_with_error!(&env, ErrorCode::ValidationError);
            }
        }

        // Track migration completion to prevent re-running the same migration
        let name_str = core::str::from_utf8(&name_buf[..name_len])
            .unwrap_or_else(|_| panic_with_error!(&env, ErrorCode::ValidationError));
        let migration_key = Symbol::new(&env, name_str);
        if inst.has(&migration_key) {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }

        // Mark migration as completed
        inst.set(&migration_key, &true);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        // Emit migration event for tracking
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("migr"), symbol_short!("compl")),
            migration_name,
        ));
    }

    /// Replace the contract's code with a previously installed WASM (admin-only).
    ///
    /// `new_wasm_hash` must be the hash of a WASM already uploaded to the
    /// network (e.g. via `stellar contract upload`). Contract storage, the
    /// contract address and the admin are preserved; the new code takes effect
    /// after this invocation completes. Each upgrade bumps the version returned
    /// by [`Self::get_contract_version`] and emits an
    /// `("admin", "upgraded")` event carrying the old and new version.
    ///
    /// Run [`Self::migrate`] afterwards if the new code requires a storage
    /// migration. See `docs/guides/CONTRACT_UPGRADE.md` for the full procedure.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        Self::require_admin(&env);
        let inst = env.storage().instance();
        let old_version: u32 = inst
            .get(&StorageKey::ContractVersion)
            .unwrap_or(INITIAL_CONTRACT_VERSION);
        let new_version = old_version
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::ValidationError));

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        inst.set(&StorageKey::ContractVersion, &new_version);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);

        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("upgraded")),
            ContractUpgraded {
                old_version,
                new_version,
                new_wasm_hash,
                timestamp: now,
            },
        ));
    }

    /// Returns the current contract code version (starts at 1 and is
    /// incremented by every successful [`Self::upgrade`]).
    pub fn get_contract_version(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&StorageKey::ContractVersion)
            .unwrap_or(INITIAL_CONTRACT_VERSION)
    }

    // -----------------------------------------------------------------------
    // Health monitoring
    // -----------------------------------------------------------------------

    pub fn set_health_failure_threshold(env: Env, threshold: u32) {
        Self::require_admin(&env);
        env.storage()
            .instance()
            .set(&key_health_threshold(&env), &threshold);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("hlththr")),
            HealthThresholdSet {
                threshold,
                timestamp: now,
            },
        ));
    }

    pub fn update_health_status(
        env: Env,
        anchor: Address,
        latency_ms: u64,
        failure_count: u32,
        availability_percent: u32,
    ) {
        Self::require_admin(&env);
        if availability_percent > 100 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let status = HealthStatus {
            anchor: anchor.clone(),
            latency_ms,
            failure_count,
            availability_percent,
        };
        let key = StorageKey::Health(anchor.clone());
        env.storage().persistent().set(&key, &status);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);

        let now = env.ledger().timestamp();
        // #1361: emit on every health update, not only on auto-deactivation.
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("hlthupd")),
            HealthStatusUpdated {
                anchor: anchor.clone(),
                latency_ms,
                failure_count,
                availability_percent,
                timestamp: now,
            },
        ));

        let threshold: u32 = env
            .storage()
            .instance()
            .get(&key_health_threshold(&env))
            .unwrap_or(0u32);

        if threshold > 0 && failure_count >= threshold {
            let meta_key = StorageKey::AnchorMeta(anchor.clone());
            if let Some(mut meta) = env
                .storage()
                .persistent()
                .get::<_, AnchorMetadata>(&meta_key)
            {
                if meta.is_active {
                    meta.is_active = false;
                    env.storage().persistent().set(&meta_key, &meta);
                    env.storage().persistent().extend_ttl(
                        &meta_key,
                        PERSISTENT_TTL,
                        PERSISTENT_TTL,
                    );
                    env.events().publish_event(&crate::events::AnchorEvent::new(
                        (symbol_short!("anchor"), symbol_short!("deactiv")),
                        AnchorDeactivated {
                            anchor,
                            failure_count,
                            threshold,
                        },
                    ));
                }
            }
        }
    }

    pub fn get_health_status(env: Env, anchor: Address) -> Option<HealthStatus> {
        env.storage()
            .persistent()
            .get::<_, HealthStatus>(&StorageKey::Health(anchor))
    }

    // -----------------------------------------------------------------------
    // Routing
    // -----------------------------------------------------------------------

    /// Return the most recently submitted quote for an anchor.
    ///
    /// This is a read-only view used by tooling (for example `anchorkit quote`)
    /// to display the quote selected by `route_transaction_dry_run` without
    /// submitting a routing transaction.
    pub fn get_latest_quote(env: Env, anchor: Address) -> Option<Quote> {
        let quote_id = env
            .storage()
            .persistent()
            .get::<_, u64>(&StorageKey::LatestQuote(anchor.clone()))?;
        env.storage()
            .persistent()
            .get::<_, Quote>(&StorageKey::Quote(anchor, quote_id))
    }

    pub fn get_quote(env: Env, anchor: Address, quote_id: u64) -> Option<Quote> {
        let key = StorageKey::Quote(anchor, quote_id);
        let quote = env.storage().persistent().get::<_, Quote>(&key);
        // Bump TTL on read so actively-queried quotes don't expire (#1164).
        if quote.is_some() {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
        quote
    }

    pub fn set_anchor_metadata(
        env: Env,
        anchor: Address,
        reputation_score: u32,
        average_settlement_time: u64,
        liquidity_score: u32,
        uptime_percentage: u32,
        total_volume: u64,
        homepage_url: Option<String>,
    ) {
        Self::require_admin(&env);
        if reputation_score > 10000 || uptime_percentage > 10000 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let meta_key = StorageKey::AnchorMeta(anchor.clone());

        // Preserve existing is_active state: only set to true if no prior record exists.
        // This ensures update_health_status's auto-deactivation is not silently undone
        // by an unrelated metadata update.
        let is_active = env
            .storage()
            .persistent()
            .get::<_, AnchorMetadata>(&meta_key)
            .map(|existing| existing.is_active)
            .unwrap_or(true);

        let meta = AnchorMetadata {
            anchor: anchor.clone(),
            reputation_score,
            average_settlement_time,
            liquidity_score,
            uptime_percentage,
            total_volume,
            is_active,
            homepage_url,
        };
        env.storage().persistent().set(&meta_key, &meta);
        env.storage()
            .persistent()
            .extend_ttl(&meta_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Maintain ANCHLIST
        let list_key = key_anchor_list(&env);
        let mut list: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(&env));
        if !list.contains(&anchor) {
            list.push_back(anchor.clone());
            env.storage().persistent().set(&list_key, &list);
            env.storage()
                .persistent()
                .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);
        }

        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("ameta")),
            AnchorMetadataSet {
                anchor,
                reputation_score,
                uptime_percentage,
                is_active,
                timestamp: now,
            },
        ));
    }

    /// Reactivate an anchor after an administrator has resolved its health
    /// issue. Metadata updates intentionally preserve `is_active`, so this is
    /// the explicit administrative recovery path.
    pub fn reactivate_anchor(env: Env, anchor: Address) {
        Self::require_admin(&env);
        let meta_key = StorageKey::AnchorMeta(anchor.clone());
        let mut metadata: AnchorMetadata = env
            .storage()
            .persistent()
            .get(&meta_key)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::ValidationError));
        metadata.is_active = true;
        env.storage().persistent().set(&meta_key, &metadata);
        env.storage()
            .persistent()
            .extend_ttl(&meta_key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("areactiv")),
            AnchorReactivated {
                anchor,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    /// Remove an anchor from the routing candidate list without deleting its
    /// metadata or historical health information.
    pub fn remove_anchor(env: Env, anchor: Address) {
        Self::require_admin(&env);
        let list_key = key_anchor_list(&env);
        let list: Vec<Address> = env
            .storage()
            .persistent()
            .get(&list_key)
            .unwrap_or_else(|| Vec::new(&env));
        if !list.contains(&anchor) {
            panic_with_error!(&env, ErrorCode::AnchorNotFound);
        }
        let mut filtered = Vec::new(&env);
        for candidate in list.iter() {
            if candidate != anchor {
                filtered.push_back(candidate);
            }
        }
        env.storage().persistent().set(&list_key, &filtered);
        env.storage()
            .persistent()
            .extend_ttl(&list_key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("aremove")),
            AnchorRemoved {
                anchor,
                timestamp: env.ledger().timestamp(),
            },
        ));
    }

    pub fn get_routing_anchors(env: Env) -> Vec<Address> {
        let list_key = key_anchor_list(&env);
        env.storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(&env))
    }

    /// Set the regulatory jurisdiction for an anchor (admin-only).
    ///
    /// `jurisdiction` must be an ISO 3166-1 alpha-3 code: exactly three ASCII
    /// uppercase letters (e.g. `"USA"`, `"GBR"`). Anything else (`"usa"`, `"US"`,
    /// `"United States"`) panics with `ValidationError`, since it would never
    /// match routing filters that use the canonical code.
    /// Pass `None` to clear a previously assigned jurisdiction.
    pub fn set_anchor_jurisdiction(env: Env, anchor: Address, jurisdiction: Option<String>) {
        Self::require_admin(&env);
        if let Some(j) = &jurisdiction {
            if !Self::is_valid_jurisdiction_code(j) {
                panic_with_error!(&env, ErrorCode::ValidationError);
            }
        }
        let key = StorageKey::AnchorJurisdiction(anchor.clone());
        match jurisdiction.clone() {
            Some(j) => {
                env.storage().persistent().set(&key, &j);
                env.storage()
                    .persistent()
                    .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
            }
            None => {
                env.storage().persistent().remove(&key);
            }
        }
        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("ajurisd")),
            AnchorJurisdictionSet {
                anchor,
                jurisdiction,
                timestamp: now,
            },
        ));
    }

    /// Returns the jurisdiction registered for an anchor, if any.
    pub fn get_anchor_jurisdiction(env: Env, anchor: Address) -> Option<String> {
        let key = StorageKey::AnchorJurisdiction(anchor);
        env.storage().persistent().get(&key)
    }

    /// Preview the full ranked candidate list without side effects.
    ///
    /// Every registered anchor is returned, including anchors excluded by a
    /// filter. Each entry carries its score under the requested strategy and a
    /// reason explaining either eligibility or the excluding filter. No
    /// `QuoteExpiredEvent` or `RoutingDecisionEvent` is emitted.
    pub fn route_transaction_dry_run(env: Env, options: RoutingOptions) -> Vec<RouteCandidate> {
        Self::route_candidates(env, options)
    }

    /// Rank every registered anchor for the given routing options.
    ///
    /// This is the debugging/UI counterpart of `route_transaction`: rather
    /// than only revealing the winner, it returns all anchors sorted by score,
    /// with the filter that rejected each non-eligible anchor in `reason`.
    pub fn route_candidates(env: Env, options: RoutingOptions) -> Vec<RouteCandidate> {
        let lowest_fee_sym = Symbol::new(&env, "LowestFee");
        let lowest_total_cost_sym = Symbol::new(&env, "LowestTotalCost");
        let fastest_sym = Symbol::new(&env, "FastestSettlement");
        let reputation_sym = Symbol::new(&env, "HighestReputation");
        let balanced_sym = Symbol::new(&env, "Balanced");
        let weighted_sym = Symbol::new(&env, "Weighted");
        let strategy_sym = options
            .strategy
            .get(0)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::InvalidStrategy));
        if strategy_sym != lowest_fee_sym
            && strategy_sym != lowest_total_cost_sym
            && strategy_sym != fastest_sym
            && strategy_sym != reputation_sym
            && strategy_sym != balanced_sym
            && strategy_sym != weighted_sym
        {
            panic_with_error!(&env, ErrorCode::InvalidStrategy);
        }

        let now = env.ledger().timestamp();
        let anchors: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&key_anchor_list(&env))
            .unwrap_or_else(|| Vec::new(&env));
        let mut candidates: Vec<RouteCandidate> = Vec::new(&env);

        for anchor in anchors.iter() {
            let eligible = Self::eligible_routing_quote(
                &env,
                &options,
                &anchor,
                now,
                options.min_reputation,
                false,
            );
            let reason = if eligible.is_some() {
                String::from_str(&env, "Eligible")
            } else {
                Self::routing_exclusion_reason(&env, &options, &anchor, now)
            };
            let score = if let Some(ref quote) = eligible {
                if strategy_sym == lowest_fee_sym {
                    -(quote.fee_percentage as i64)
                } else if strategy_sym == lowest_total_cost_sym {
                    -(Self::routing_total_cost(&env, &options.request, quote) as i64)
                } else if strategy_sym == fastest_sym {
                    let meta: Option<AnchorMetadata> = env
                        .storage()
                        .persistent()
                        .get(&StorageKey::AnchorMeta(anchor.clone()));
                    -(meta.map(|m| m.average_settlement_time).unwrap_or(u64::MAX) as i64)
                } else if strategy_sym == reputation_sym {
                    let meta: Option<AnchorMetadata> = env
                        .storage()
                        .persistent()
                        .get(&StorageKey::AnchorMeta(anchor.clone()));
                    meta.map(|m| m.reputation_score as i64).unwrap_or(0)
                } else if strategy_sym == balanced_sym {
                    let meta: Option<AnchorMetadata> = env
                        .storage()
                        .persistent()
                        .get(&StorageKey::AnchorMeta(anchor.clone()));
                    let fee_term = if quote.fee_percentage > 0 {
                        40_000 / quote.fee_percentage as u64
                    } else {
                        40_001
                    };
                    let time_term = meta
                        .as_ref()
                        .map(|m| {
                            30_000u64
                                .checked_div(m.average_settlement_time)
                                .unwrap_or(30_001)
                        })
                        .unwrap_or(30_001);
                    let rep_term = meta
                        .as_ref()
                        .map(|m| m.reputation_score as u64 * 3_000 / 10_000)
                        .unwrap_or(0);
                    (fee_term + time_term + rep_term) as i64
                } else {
                    Self::routing_health_score(&env, &anchor)
                }
            } else {
                i64::MIN
            };
            candidates.push_back(RouteCandidate {
                anchor,
                score,
                reason,
            });
        }

        // Stable insertion sort: higher score first, registration order breaks ties.
        for i in 1..candidates.len() {
            let current = candidates.get(i).unwrap();
            let mut j = i;
            while j > 0 && candidates.get(j - 1).unwrap().score < current.score {
                let previous = candidates.get(j - 1).unwrap();
                candidates.set(j, previous);
                j -= 1;
            }
            candidates.set(j, current);
        }
        candidates
    }

    /// Name the first filter that excluded `anchor` from routing.
    fn routing_exclusion_reason(
        env: &Env,
        options: &RoutingOptions,
        anchor: &Address,
        now: u64,
    ) -> String {
        let metadata: Option<AnchorMetadata> = env
            .storage()
            .persistent()
            .get(&StorageKey::AnchorMeta(anchor.clone()));
        let reason = match metadata {
            None => "NoMetadata",
            Some(m) if !m.is_active => "Inactive",
            Some(m) if m.reputation_score < options.min_reputation => "LowReputation",
            Some(_) if options.jurisdiction.is_some() => {
                let j: Option<String> = env
                    .storage()
                    .persistent()
                    .get(&StorageKey::AnchorJurisdiction(anchor.clone()));
                if crate::types::anchor_matches_jurisdiction(&options.jurisdiction, &j) {
                    ""
                } else {
                    "Jurisdiction"
                }
            }
            Some(_) if options.require_kyc => {
                let services: Option<AnchorServices> = env
                    .storage()
                    .persistent()
                    .get(&StorageKey::Services(anchor.clone()));
                if services.is_some_and(|s| s.services.contains(SERVICE_KYC)) {
                    ""
                } else {
                    "MissingKyc"
                }
            }
            Some(_) => "",
        };
        if !reason.is_empty() {
            return String::from_str(env, reason);
        }
        if env
            .storage()
            .persistent()
            .get::<_, bool>(&StorageKey::AttestorRevoked(anchor.clone()))
            .unwrap_or(false)
        {
            return String::from_str(env, "Revoked");
        }
        if env
            .storage()
            .persistent()
            .get::<_, bool>(&StorageKey::AttestorSuspended(anchor.clone()))
            .unwrap_or(false)
        {
            return String::from_str(env, "Suspended");
        }
        let services: Option<AnchorServices> = env
            .storage()
            .persistent()
            .get(&StorageKey::Services(anchor.clone()));
        if !services.is_some_and(|s| s.services.contains(SERVICE_QUOTES)) {
            return String::from_str(env, "MissingQuotesService");
        }
        let quote_id: Option<u64> = env
            .storage()
            .persistent()
            .get(&StorageKey::LatestQuote(anchor.clone()));
        let quote_id = match quote_id {
            Some(id) => id,
            None => return String::from_str(env, "NoQuote"),
        };
        let quote: Option<Quote> = env
            .storage()
            .persistent()
            .get(&StorageKey::Quote(anchor.clone(), quote_id));
        match quote {
            None => String::from_str(env, "NoQuote"),
            Some(q) if q.valid_until <= now => String::from_str(env, "ExpiredQuote"),
            Some(q)
                if options.request.amount < q.minimum_amount
                    || options.request.amount > q.maximum_amount =>
            {
                String::from_str(env, "AmountOutOfRange")
            }
            Some(_) => String::from_str(env, "FallbackOnly"),
        }
    }

    /// Select the best anchor for a transaction and return its `Quote`.
    ///
    /// Candidates are filtered to those that are active, meet `min_reputation`,
    /// match `jurisdiction` (when set), have a non-expired quote, and whose quote
    /// range covers `request.amount`.
    ///
    /// The winner is then chosen by `options.strategy[0]`:
    ///
    /// - `"LowestFee"` — lowest `fee_percentage`
    /// - `"FastestSettlement"` — lowest `average_settlement_time`
    /// - `"HighestReputation"` — highest `reputation_score`
    /// - `"Balanced"` — composite score blending fee, speed, and reputation
    /// - `"Weighted"` — health-score-proportional random selection among candidates
    ///
    /// An empty `strategy` vec or an unrecognised symbol panics with
    /// `InvalidStrategy`; this is checked before any anchor storage is read.
    ///
    /// All eligible anchors are considered, regardless of registration order.
    /// `max_anchors` only narrows the `Weighted` pool (to the healthiest N).
    ///
    /// If no anchor qualifies and `fallback_chain` is non-empty, its anchors are
    /// tried in order with `min_reputation` relaxed; the first that otherwise
    /// qualifies is used.
    ///
    /// Each expired quote emits one `(quote, expired)` event, not one per call.
    pub fn route_transaction(env: Env, options: RoutingOptions) -> Quote {
        Self::select_routing_quote(&env, &options, true)
    }

    /// Shared routing logic for `route_transaction` and `route_transaction_dry_run`.
    ///
    /// The strategy is validated before any anchor storage is read. When
    /// `emit_events` is `true`, each expired quote emits a single
    /// `(quote, expired)` event (see [`Self::emit_quote_expired_once`]) and the
    /// selected anchor emits `RoutingDecisionEvent`.
    fn select_routing_quote(env: &Env, options: &RoutingOptions, emit_events: bool) -> Quote {
        let lowest_fee_sym = Symbol::new(env, "LowestFee");
        let lowest_total_cost_sym = Symbol::new(env, "LowestTotalCost");
        let fastest_sym = Symbol::new(env, "FastestSettlement");
        let reputation_sym = Symbol::new(env, "HighestReputation");
        let balanced_sym = Symbol::new(env, "Balanced");
        let weighted_sym = Symbol::new(env, "Weighted");

        // An empty strategy is a malformed request, not a liquidity shortage.
        let strategy_sym = options
            .strategy
            .get(0)
            .unwrap_or_else(|| panic_with_error!(&env, ErrorCode::InvalidStrategy));

        // Validate that the strategy symbol is recognized
        if strategy_sym != lowest_fee_sym
            && strategy_sym != lowest_total_cost_sym
            && strategy_sym != fastest_sym
            && strategy_sym != reputation_sym
            && strategy_sym != balanced_sym
            && strategy_sym != weighted_sym
        {
            panic_with_error!(&env, ErrorCode::InvalidStrategy);
        }

        let now = env.ledger().timestamp();
        let list_key = key_anchor_list(env);
        let anchors: Vec<Address> = env
            .storage()
            .persistent()
            .get::<_, Vec<Address>>(&list_key)
            .unwrap_or_else(|| Vec::new(env));

        // Only anchors whose latest quote covers the requested pair are loaded
        // (#1511); `anchors` is still consulted so `remove_anchor` is honoured.
        let pair_anchors: Vec<Address> = env
            .storage()
            .persistent()
            .get(&StorageKey::PairAnchors(
                options.request.base_asset.clone(),
                options.request.quote_asset.clone(),
            ))
            .unwrap_or_else(|| Vec::new(env));

        let mut candidates: Vec<Quote> = Vec::new(env);
        for anchor in pair_anchors.iter() {
            if !anchors.contains(&anchor) {
                continue;
            }
            if let Some(quote) = Self::eligible_routing_quote(
                env,
                options,
                &anchor,
                now,
                options.min_reputation,
                emit_events,
            ) {
                candidates.push_back(quote);
            }
        }

        // Fallback: when the main pass yields nothing, try `fallback_chain` in
        // priority order with `min_reputation` relaxed (disabled) and use the
        // first anchor that otherwise qualifies.
        if candidates.is_empty() {
            for fallback_anchor in options.fallback_chain.iter() {
                // Check if fallback anchor is in the main anchor list
                if !anchors.contains(&fallback_anchor) {
                    continue;
                }

                // Check reputation filter
                let meta_key = StorageKey::AnchorMeta(fallback_anchor.clone());
                let meta: AnchorMetadata = match env.storage().persistent().get(&meta_key) {
                    Some(m) => m,
                    None => continue,
                };
                if !meta.is_active {
                    continue;
                }
                if meta.reputation_score < options.min_reputation {
                    continue;
                }

                // Check jurisdiction filter (regulated flows)
                if options.jurisdiction.is_some() {
                    let j_key = StorageKey::AnchorJurisdiction(fallback_anchor.clone());
                    let anchor_jurisdiction: Option<String> =
                        env.storage().persistent().get(&j_key);
                    if !crate::types::anchor_matches_jurisdiction(
                        &options.jurisdiction,
                        &anchor_jurisdiction,
                    ) {
                        continue;
                    }
                }

                // Check KYC requirement filter
                if options.require_kyc {
                    let services_key = StorageKey::Services(fallback_anchor.clone());
                    let services_record: AnchorServices =
                        match env.storage().persistent().get(&services_key) {
                            Some(sr) => sr,
                            None => continue,
                        };
                    if !services_record.services.contains(SERVICE_KYC) {
                        continue;
                    }
                }

                // Get latest quote for this fallback anchor
                let lq_key = StorageKey::LatestQuote(fallback_anchor.clone());
                let quote_id: u64 = match env.storage().persistent().get(&lq_key) {
                    Some(id) => id,
                    None => continue,
                };
                let q_key = StorageKey::Quote(fallback_anchor.clone(), quote_id);
                let quote: Quote = match env.storage().persistent().get(&q_key) {
                    Some(q) => q,
                    None => continue,
                };

                if quote.valid_until <= now {
                    if emit_events {
                        env.events().publish_event(&crate::events::AnchorEvent::new(
                            (symbol_short!("quote"),),
                            crate::events::QuoteExpiredEvent {
                                anchor: fallback_anchor.clone(),
                                quote_id,
                                valid_until: quote.valid_until,
                            },
                        ));
                    }
                    continue;
                }
                if let Some(quote) = Self::eligible_routing_quote(
                    env,
                    options,
                    &fallback_anchor,
                    now,
                    0,
                    emit_events,
                ) {
                    candidates.push_back(quote);
                    break;
                }
            }
        }

        if candidates.is_empty() {
            panic_with_error!(&env, ErrorCode::NoQuotesAvailable);
        }

        // Deterministic strategies already pick the best of the whole pool, so
        // `max_anchors` only needs to narrow the randomised Weighted pool, and it
        // keeps the healthiest anchors rather than the earliest registered ones.
        if strategy_sym == weighted_sym
            && options.max_anchors > 0
            && candidates.len() > options.max_anchors
        {
            let mut remaining = candidates;
            let mut top: Vec<Quote> = Vec::new(env);
            while top.len() < options.max_anchors {
                let mut best_idx: u32 = 0;
                let mut best_score: i64 = i64::MIN;
                for (i, q) in remaining.iter().enumerate() {
                    let s = Self::routing_health_score(env, &q.anchor);
                    if s > best_score {
                        best_score = s;
                        best_idx = i as u32;
                    }
                }
                top.push_back(remaining.get(best_idx).unwrap());
                remaining.remove(best_idx);
            }
            candidates = top;
        }

        let mut best: Quote = candidates.get(0).unwrap();

        if strategy_sym == lowest_fee_sym {
            for q in candidates.iter() {
                if q.fee_percentage < best.fee_percentage {
                    best = q;
                }
            }
        } else if strategy_sym == lowest_total_cost_sym {
            // LowestFee ignores fixed charges from the anchor's SEP-6/SEP-38
            // asset info, which dominate for small amounts. Compare the full
            // cost for this request instead.
            let total_cost =
                |q: &Quote| -> u64 { Self::routing_total_cost(env, &options.request, q) };
            let mut best_cost = total_cost(&best);
            for q in candidates.iter() {
                let cost = total_cost(&q);
                if cost < best_cost {
                    best_cost = cost;
                    best = q;
                }
            }
        } else if strategy_sym == fastest_sym {
            // Need settlement time from metadata
            let meta_key = StorageKey::AnchorMeta(best.anchor.clone());
            let mut best_time: u64 = env
                .storage()
                .persistent()
                .get::<_, AnchorMetadata>(&meta_key)
                .map(|m| m.average_settlement_time)
                .unwrap_or(u64::MAX);
            for q in candidates.iter() {
                let mk = StorageKey::AnchorMeta(q.anchor.clone());
                let t = env
                    .storage()
                    .persistent()
                    .get::<_, AnchorMetadata>(&mk)
                    .map(|m| m.average_settlement_time)
                    .unwrap_or(u64::MAX);
                if t < best_time {
                    best_time = t;
                    best = q;
                }
            }
        } else if strategy_sym == reputation_sym {
            let meta_key = StorageKey::AnchorMeta(best.anchor.clone());
            let mut best_rep: u32 = env
                .storage()
                .persistent()
                .get::<_, AnchorMetadata>(&meta_key)
                .map(|m| m.reputation_score)
                .unwrap_or(0);
            for q in candidates.iter() {
                let mk = StorageKey::AnchorMeta(q.anchor.clone());
                let rep = env
                    .storage()
                    .persistent()
                    .get::<_, AnchorMetadata>(&mk)
                    .map(|m| m.reputation_score)
                    .unwrap_or(0);
                if rep > best_rep {
                    best_rep = rep;
                    best = q;
                }
            }
        } else if strategy_sym == balanced_sym {
            // score = (40_000 / fee_percentage) + (30_000 / settlement_time) + (reputation * 3_000 / 10_000)
            // All terms are dimensionless integers; higher score is better.
            // fee_percentage = 0 or settlement_time = 0 are the best possible values, so they score
            // one point above the best non-zero value (fee 1 / time 1) instead of dividing by zero.
            let balanced_score = |env: &Env, q: &Quote| -> u64 {
                let mk = StorageKey::AnchorMeta(q.anchor.clone());
                let meta: AnchorMetadata =
                    env.storage()
                        .persistent()
                        .get(&mk)
                        .unwrap_or(AnchorMetadata {
                            anchor: q.anchor.clone(),
                            reputation_score: 0,
                            average_settlement_time: 0,
                            liquidity_score: 0,
                            uptime_percentage: 0,
                            total_volume: 0,
                            is_active: false,
                            homepage_url: None,
                        });
                let fee_term = if q.fee_percentage > 0 {
                    40_000 / q.fee_percentage as u64
                } else {
                    40_001
                };
                let time_term = 30_000u64
                    .checked_div(meta.average_settlement_time)
                    .unwrap_or(30_001);
                // Scale reputation (0–10_000) to a 0–3_000 range to match the weight of other terms.
                let rep_term = meta.reputation_score as u64 * 3_000 / 10_000;
                fee_term + time_term + rep_term
            };
            let mut best_score = balanced_score(env, &best);
            for q in candidates.iter() {
                let score = balanced_score(env, &q);
                if score > best_score {
                    best_score = score;
                    best = q;
                }
            }
        } else if strategy_sym == weighted_sym {
            // Weighted strategy: select anchor proportionally based on health score
            // Health score = availability_percent (0-100) - (failure_count * 10)
            // Higher health score = higher probability of selection
            let health_score =
                |env: &Env, q: &Quote| -> i64 { Self::routing_health_score(env, &q.anchor) };

            let mut total_score: i64 = 0;
            for q in candidates.iter() {
                total_score += health_score(env, &q);
            }

            if total_score == 0 {
                // If all health scores are 0, fall back to random selection
                let random_idx: u64 = env.prng().gen_range(0u64..candidates.len() as u64);
                best = candidates.get(random_idx as u32).unwrap();
            } else {
                let random_score: u64 = env.prng().gen_range(0u64..total_score as u64);
                let mut cumulative: u64 = 0;
                for q in candidates.iter() {
                    let score = health_score(env, &q) as u64;
                    if score == 0 {
                        continue;
                    }
                    cumulative += score;
                    if random_score < cumulative {
                        best = q;
                        break;
                    }
                }
            }
        }

        let strategy_str = if strategy_sym == lowest_fee_sym {
            String::from_str(env, "LowestFee")
        } else if strategy_sym == lowest_total_cost_sym {
            String::from_str(env, "LowestTotalCost")
        } else if strategy_sym == fastest_sym {
            String::from_str(env, "FastestSettlement")
        } else if strategy_sym == reputation_sym {
            String::from_str(env, "HighestReputation")
        } else if strategy_sym == weighted_sym {
            String::from_str(env, "Weighted")
        } else {
            String::from_str(env, "Balanced")
        };

        if emit_events {
            env.events().publish_event(&crate::events::AnchorEvent::new(
                (symbol_short!("routing"),),
                crate::events::RoutingDecisionEvent {
                    anchor: best.anchor.clone(),
                    strategy: strategy_str,
                    quote_id: best.quote_id,
                    ledger_sequence: env.ledger().sequence(),
                },
            ));
        }

        best
    }

    /// Total fee for a request: percentage fee (basis points) on `amount` plus
    /// the anchor's fixed SEP-6/SEP-38 fee for the base asset, when its
    /// stellar.toml has been cached. Withdrawals use the withdrawal schedule;
    /// all other operations use deposits. Missing metadata means no fixed fee.
    fn routing_total_cost(env: &Env, request: &RoutingRequest, quote: &Quote) -> u64 {
        let percentage_fee =
            (request.amount as u128 * quote.fee_percentage as u128 / 10_000) as u64;
        let fixed_fee = env
            .storage()
            .temporary()
            .get::<_, StellarToml>(&StorageKey::TomlCache(quote.anchor.clone()))
            .and_then(|toml| {
                toml.currencies
                    .iter()
                    .find(|asset| asset.code == request.base_asset)
                    .map(|asset| {
                        if request.operation_type == 2 {
                            asset.withdrawal_fee_fixed
                        } else {
                            asset.deposit_fee_fixed
                        }
                    })
            })
            .unwrap_or(0);
        percentage_fee.saturating_add(fixed_fee)
    }

    /// Health score used by the `Weighted` strategy:
    /// `availability_percent - failure_count * 10`, floored at 0.
    fn routing_health_score(env: &Env, anchor: &Address) -> i64 {
        let health_key = StorageKey::Health(anchor.clone());
        let health: HealthStatus =
            env.storage()
                .persistent()
                .get(&health_key)
                .unwrap_or(HealthStatus {
                    anchor: anchor.clone(),
                    latency_ms: 0,
                    failure_count: 0,
                    availability_percent: 100,
                });
        let score = health.availability_percent as i64 - (health.failure_count as i64 * 10);
        score.max(0)
    }

    /// Returns the anchor's latest quote if the anchor passes every routing
    /// filter (active, `min_reputation`, jurisdiction, KYC, unexpired quote,
    /// amount range). Expired quotes are reported via
    /// [`Self::emit_quote_expired_once`] when `emit_events` is `true`.
    fn eligible_routing_quote(
        env: &Env,
        options: &RoutingOptions,
        anchor: &Address,
        now: u64,
        min_reputation: u32,
        emit_events: bool,
    ) -> Option<Quote> {
        let meta_key = StorageKey::AnchorMeta(anchor.clone());
        let meta: AnchorMetadata = env.storage().persistent().get(&meta_key)?;
        if !meta.is_active {
            return None;
        }
        if meta.reputation_score < min_reputation {
            return None;
        }

        // Check jurisdiction filter (regulated flows)
        if options.jurisdiction.is_some() {
            let j_key = StorageKey::AnchorJurisdiction(anchor.clone());
            let anchor_jurisdiction: Option<String> = env.storage().persistent().get(&j_key);
            if !crate::types::anchor_matches_jurisdiction(
                &options.jurisdiction,
                &anchor_jurisdiction,
            ) {
                return None;
            }
        }

        // Check KYC requirement filter
        if options.require_kyc {
            let services_key = StorageKey::Services(anchor.clone());
            let services_record: AnchorServices = env.storage().persistent().get(&services_key)?;
            if !services_record.services.contains(SERVICE_KYC) {
                return None;
            }
        }

        // Revoked or suspended anchors must not win routing, even with a valid
        // quote still on file: `submit_quote` would reject them.
        if env
            .storage()
            .persistent()
            .get::<_, bool>(&StorageKey::AttestorRevoked(anchor.clone()))
            .unwrap_or(false)
        {
            return None;
        }
        if env
            .storage()
            .persistent()
            .get::<_, bool>(&StorageKey::AttestorSuspended(anchor.clone()))
            .unwrap_or(false)
        {
            return None;
        }

        // An anchor that no longer advertises SERVICE_QUOTES cannot serve quotes.
        let services_key = StorageKey::Services(anchor.clone());
        let services_record: AnchorServices = env.storage().persistent().get(&services_key)?;
        if !services_record.services.contains(SERVICE_QUOTES) {
            return None;
        }

        // Get latest quote for this anchor
        let quote_id: u64 = env
            .storage()
            .persistent()
            .get(&StorageKey::LatestQuote(anchor.clone()))?;
        let quote: Quote = env
            .storage()
            .persistent()
            .get(&StorageKey::Quote(anchor.clone(), quote_id))?;

        if env
            .storage()
            .persistent()
            .has(&StorageKey::QuoteCancelled(anchor.clone(), quote_id))
        {
            return None;
        }

        if quote.valid_until <= now {
            if emit_events {
                Self::emit_quote_expired_once(env, anchor, quote_id, quote.valid_until);
                // Prune the expired latest quote from the pair index (#1511).
                Self::remove_from_pair_index(env, &quote.base_asset, &quote.quote_asset, anchor);
            }
            return None;
        }
        if options.request.amount < quote.minimum_amount
            || options.request.amount > quote.maximum_amount
        {
            return None;
        }
        Some(quote)
    }

    /// Publishes `QuoteExpiredEvent` under the `(quote, expired)` topic at most
    /// once per `(anchor, quote_id)`, recording an `ExpiredNotified` marker.
    fn emit_quote_expired_once(env: &Env, anchor: &Address, quote_id: u64, valid_until: u64) {
        let key = StorageKey::ExpiredNotified(anchor.clone(), quote_id);
        if env.storage().persistent().has(&key) {
            return;
        }
        env.storage().persistent().set(&key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("quote"), symbol_short!("expired")),
            crate::events::QuoteExpiredEvent {
                anchor: anchor.clone(),
                quote_id,
                valid_until,
            },
        ));
    }

    // -----------------------------------------------------------------------
    // Anchor Info Discovery
    // -----------------------------------------------------------------------

    pub fn fetch_anchor_info(
        env: Env,
        anchor: Address,
        toml_data: StellarToml,
        network_passphrase: String,
        ttl_override: Option<u64>,
    ) {
        anchor.require_auth();
        // Only registered attestors may cache TOML data. Without this, any funded
        // account could append itself to CANCHORS and grow it without bound.
        Self::check_attestor(&env, &anchor);
        Self::require_attestor_active(&env, &anchor);

        // Validate network_passphrase matches a known network before caching.
        // Prevents caching a TOML from the wrong network, which would cause
        // SEP-10 verification to succeed against the wrong signing key.
        let np_len = network_passphrase.len() as usize;
        if np_len > 256 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let mut np_buf = [0u8; 256];
        network_passphrase.copy_into_slice(&mut np_buf[..np_len]);
        let np_str = core::str::from_utf8(&np_buf[..np_len]).unwrap_or("");

        const MAINNET: &str = "Public Global Stellar Network ; September 2015";
        const TESTNET: &str = "Test SDF Network ; September 2015";
        if np_str != MAINNET && np_str != TESTNET {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }

        // Validate that the TOML's own network_passphrase matches the supplied one.
        let toml_np_len = toml_data.network_passphrase.len() as usize;
        if toml_np_len > 256 {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let mut toml_np_buf = [0u8; 256];
        toml_data
            .network_passphrase
            .copy_into_slice(&mut toml_np_buf[..toml_np_len]);
        let toml_np_str = core::str::from_utf8(&toml_np_buf[..toml_np_len]).unwrap_or("");
        if toml_np_str != np_str {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }

        // Reject non-HTTPS endpoints to prevent MITM exposure of anchor metadata.
        let ts_len = toml_data.transfer_server.len() as usize;
        if ts_len > 2048 {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }
        let mut ts_buf = [0u8; 2048];
        toml_data
            .transfer_server
            .copy_into_slice(&mut ts_buf[..ts_len]);
        let transfer_server_str = core::str::from_utf8(&ts_buf[..ts_len]).unwrap_or("");
        if validate_anchor_domain(transfer_server_str).is_err() {
            panic_with_error!(&env, ErrorCode::InvalidEndpointFormat);
        }

        // Validate decimals for each currency: must be in range 0..=18.
        for asset in toml_data.currencies.iter() {
            if asset.decimals > 18 {
                panic_with_error!(&env, ErrorCode::ValidationError);
            }
        }

        let now = env.ledger().timestamp();
        let ttl_seconds = ttl_override.unwrap_or(3600);
        if ttl_seconds > MAX_TTL_SECONDS {
            panic_with_error!(&env, ErrorCode::ValidationError);
        }
        let cached = CachedToml {
            toml: toml_data,
            cached_at: now,
            ttl_seconds,
        };
        let key = StorageKey::TomlCache(anchor.clone());
        let ledger_ttl = if ttl_seconds as u32 > MIN_TEMP_TTL {
            ttl_seconds as u32
        } else {
            MIN_TEMP_TTL
        };
        env.storage().temporary().set(&key, &cached);
        env.storage()
            .temporary()
            .extend_ttl(&key, ledger_ttl, ledger_ttl);

        Self::add_to_cached_anchors(&env, &anchor);
    }

    pub fn get_anchor_toml(env: Env, anchor: Address) -> Result<StellarToml, ErrorCode> {
        let key = StorageKey::TomlCache(anchor);
        let cached: CachedToml = match env.storage().temporary().get(&key) {
            Some(c) => c,
            None => return Err(ErrorCode::CacheNotFound),
        };
        let now = env.ledger().timestamp();
        if cached.cached_at + cached.ttl_seconds <= now {
            return Err(ErrorCode::CacheExpired);
        }
        Ok(cached.toml)
    }

    pub fn refresh_anchor_info(env: Env, anchor: Address, force: bool) {
        anchor.require_auth();
        let key = StorageKey::TomlCache(anchor);

        if force {
            env.storage().temporary().remove(&key);
        } else if let Some(cached) = env.storage().temporary().get::<_, CachedToml>(&key) {
            let now = env.ledger().timestamp();
            if cached.cached_at + cached.ttl_seconds <= now {
                env.storage().temporary().remove(&key);
            }
        }
    }

    pub fn get_anchor_assets(env: Env, anchor: Address) -> Result<Vec<String>, ErrorCode> {
        let key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&key) {
            return Err(ErrorCode::CacheNotFound);
        }
        let toml = Self::get_anchor_toml(env.clone(), anchor)?;
        let mut assets = Vec::new(&env);
        for asset in toml.currencies.iter() {
            assets.push_back(asset.code.clone());
        }
        Ok(assets)
    }

    /// Return the fiat currencies supported by `anchor` from its cached stellar.toml.
    /// Returns `Err(ErrorCode::CacheNotFound)` when no TOML has been cached for this anchor.
    /// Returns `Err(ErrorCode::CacheExpired)` when the cached TOML has expired.
    pub fn get_anchor_currencies(
        env: Env,
        anchor: Address,
    ) -> Result<Vec<FiatCurrency>, ErrorCode> {
        let key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&key) {
            return Err(ErrorCode::CacheNotFound);
        }
        let toml = Self::get_anchor_toml(env.clone(), anchor)?;
        Ok(toml.fiat_currencies)
    }

    pub fn get_anchor_asset_info(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<AssetInfo, ErrorCode> {
        let toml = Self::get_anchor_toml(env.clone(), anchor)?;
        for asset in toml.currencies.iter() {
            if asset.code == asset_code {
                return Ok(asset);
            }
        }
        Err(ErrorCode::ValidationError)
    }

    pub fn get_anchor_deposit_limits(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<(u64, u64), ErrorCode> {
        let key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&key) {
            return Err(ErrorCode::CacheNotFound);
        }
        let asset = Self::get_anchor_asset_info(env, anchor, asset_code)?;
        Ok((asset.deposit_min_amount, asset.deposit_max_amount))
    }

    pub fn get_anchor_withdrawal_limits(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<(u64, u64), ErrorCode> {
        let key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&key) {
            return Err(ErrorCode::CacheNotFound);
        }
        let asset = Self::get_anchor_asset_info(env, anchor, asset_code)?;
        Ok((asset.withdrawal_min_amount, asset.withdrawal_max_amount))
    }

    pub fn get_anchor_deposit_fees(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<(u64, u32), ErrorCode> {
        let key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&key) {
            return Err(ErrorCode::CacheNotFound);
        }
        let asset = Self::get_anchor_asset_info(env, anchor, asset_code)?;
        Ok((asset.deposit_fee_fixed, asset.deposit_fee_percent))
    }

    pub fn get_anchor_withdrawal_fees(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<(u64, u32), ErrorCode> {
        let key = StorageKey::TomlCache(anchor.clone());
        if !env.storage().temporary().has(&key) {
            return Err(ErrorCode::CacheNotFound);
        }
        let asset = Self::get_anchor_asset_info(env, anchor, asset_code)?;
        Ok((asset.withdrawal_fee_fixed, asset.withdrawal_fee_percent))
    }

    pub fn anchor_supports_deposits(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<bool, ErrorCode> {
        let asset = Self::get_anchor_asset_info(env, anchor, asset_code)?;
        Ok(asset.deposit_enabled)
    }

    pub fn anchor_supports_withdrawals(
        env: Env,
        anchor: Address,
        asset_code: String,
    ) -> Result<bool, ErrorCode> {
        let asset = Self::get_anchor_asset_info(env, anchor, asset_code)?;
        Ok(asset.withdrawal_enabled)
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    /// Validate that `address` is a valid Stellar account (G... or C..., 56 chars).
    fn validate_stellar_address(env: &Env, address: &Address) {
        let s = address.to_string();
        let len = s.len() as usize;
        if len > 56 {
            panic_with_error!(env, ErrorCode::ValidationError);
        }
        let mut buf = [0u8; 56];
        s.copy_into_slice(&mut buf[..len]);
        let first = buf[0];
        if len != 56 || (first != b'G' && first != b'C') {
            panic_with_error!(env, ErrorCode::ValidationError);
        }
    }

    /// Returns `true` if `code` is exactly three ASCII uppercase letters
    /// (the ISO 3166-1 alpha-3 format).
    fn is_valid_jurisdiction_code(code: &String) -> bool {
        if code.len() != 3 {
            return false;
        }
        let mut buf = [0u8; 3];
        code.copy_into_slice(&mut buf);
        buf.iter().all(|b| b.is_ascii_uppercase())
    }

    fn require_admin(env: &Env) {
        let admin: Address = env
            .storage()
            .instance()
            .get::<_, Address>(&key_admin(env))
            .unwrap_or_else(|| panic_with_error!(env, ErrorCode::NotInitialized));
        admin.require_auth();
    }
    fn require_admin_session(env: &Env, session_id: u64) {
        let session = Self::get_session(env.clone(), session_id);
        let admin = Self::get_admin(env.clone());
        if session.initiator != admin {
            panic_with_error!(env, ErrorCode::UnauthorizedSession);
        }
    }

    fn require_not_paused(env: &Env) {
        if env
            .storage()
            .instance()
            .get::<_, bool>(&StorageKey::IsPaused)
            .unwrap_or(false)
        {
            panic_with_error!(env, ErrorCode::ContractPaused);
        }
    }

    /// Validate quote parameters shared by `submit_quote` and `quote_with_request_id`.
    ///
    /// Panics with [`ErrorCode::InvalidQuote`] if:
    /// - `rate` is zero
    /// - `fee_percentage` exceeds 10,000 basis points (100%)
    /// - `minimum_amount` exceeds `maximum_amount`
    /// - `valid_until` is not strictly in the future
    fn validate_quote_params(
        env: &Env,
        rate: u64,
        fee_percentage: u32,
        minimum_amount: u64,
        maximum_amount: u64,
        valid_until: u64,
    ) {
        if rate == 0 {
            panic_with_error!(env, ErrorCode::InvalidQuote);
        }
        if fee_percentage > 10_000 {
            panic_with_error!(env, ErrorCode::InvalidQuote);
        }
        if minimum_amount > maximum_amount {
            panic_with_error!(env, ErrorCode::InvalidQuote);
        }
        let now = env.ledger().timestamp();
        if valid_until <= now {
            panic_with_error!(env, ErrorCode::InvalidQuote);
        }
    }

    /// Validate the optional `schema_id` supplied on attestation submission.
    ///
    /// `None` is always accepted (schema metadata is optional). `Some(id)` must
    /// name a schema currently present in the admin-managed registry (#1514).
    fn validate_schema_id(env: &Env, schema_id: &Option<Symbol>) {
        if let Some(id) = schema_id {
            let key = StorageKey::AttestationSchema(id.clone());
            if !env.storage().persistent().has(&key) {
                panic_with_error!(env, ErrorCode::SchemaNotFound);
            }
            // Keep regularly used registry entries alive.
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
    }

    /// Validate that `payload_hash` is exactly 32 bytes (fixed-length assumed downstream).
    fn validate_payload_hash(env: &Env, payload_hash: &Bytes) {
        if payload_hash.len() != 32 {
            panic_with_error!(env, ErrorCode::ValidationError);
        }
    }

    /// Validate the metadata supplied to `register_attestation_schema`.
    fn validate_schema_registration(env: &Env, name: &String, version: &String, uri: &String) {
        if name.is_empty()
            || name.len() > MAX_SCHEMA_NAME_LEN
            || version.is_empty()
            || version.len() > MAX_SCHEMA_VERSION_LEN
            || uri.is_empty()
            || uri.len() > MAX_SCHEMA_URI_LEN
        {
            panic_with_error!(env, ErrorCode::ValidationError);
        }
    }

    fn check_attestor(env: &Env, attestor: &Address) {
        if !env
            .storage()
            .persistent()
            .has(&StorageKey::Attestor(attestor.clone()))
        {
            panic_with_error!(env, ErrorCode::AttestorNotRegistered);
        }
    }

    /// Suspended attestors keep their registration and history but cannot act (#1570).
    fn require_attestor_active(env: &Env, attestor: &Address) {
        if env
            .storage()
            .persistent()
            .get::<_, bool>(&StorageKey::AttestorSuspended(attestor.clone()))
            .unwrap_or(false)
        {
            panic_with_error!(env, ErrorCode::AttestorSuspended);
        }
    }

    /// Remove the previous key once its self-service overlap window has ended.
    fn prune_expired_attestation_key(env: &Env, attestor: &Address) {
        let rotation_key = StorageKey::AttestationKeyRotation(attestor.clone());
        let Some(rotation) = env
            .storage()
            .persistent()
            .get::<_, AttestationKeyRotation>(&rotation_key)
        else {
            return;
        };
        if env.ledger().timestamp() < rotation.valid_until {
            return;
        }
        let key = StorageKey::AttestationKey(attestor.clone());
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| Vec::new(env));
        let mut remaining = Vec::new(env);
        for existing in keys.iter() {
            if existing != rotation.old_key {
                remaining.push_back(existing);
            }
        }
        env.storage().persistent().set(&key, &remaining);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        env.storage().persistent().remove(&rotation_key);
    }

    fn clear_attestor_revocation(env: &Env, attestor: &Address) {
        let revoked_key = StorageKey::AttestorRevoked(attestor.clone());
        if env.storage().persistent().has(&revoked_key) {
            let revoked_before_key = StorageKey::AttestorRevokedBefore(attestor.clone());
            if !env.storage().persistent().has(&revoked_before_key) {
                let next_attestation_id: u64 =
                    env.storage().instance().get(&key_counter(env)).unwrap_or(0);
                env.storage()
                    .persistent()
                    .set(&revoked_before_key, &next_attestation_id);
                env.storage().persistent().extend_ttl(
                    &revoked_before_key,
                    PERSISTENT_TTL,
                    PERSISTENT_TTL,
                );
            }
            env.storage().persistent().remove(&revoked_key);
        }
    }

    fn is_attestation_issuer_revoked(env: &Env, attestation: &Attestation) -> bool {
        let revoked_before_key = StorageKey::AttestorRevokedBefore(attestation.issuer.clone());
        let revoked_before = env
            .storage()
            .persistent()
            .get::<_, u64>(&revoked_before_key);
        if revoked_before.is_some() {
            env.storage().persistent().extend_ttl(
                &revoked_before_key,
                PERSISTENT_TTL,
                PERSISTENT_TTL,
            );
        }
        env.storage()
            .persistent()
            .has(&StorageKey::AttestorRevoked(attestation.issuer.clone()))
            || revoked_before
                .map(|revoked_before| attestation.id < revoked_before)
                .unwrap_or(false)
    }

    fn check_timestamp(env: &Env, timestamp: u64) {
        if timestamp == 0 {
            panic_with_error!(env, ErrorCode::InvalidTimestamp);
        }
        let now = env.ledger().timestamp();
        // Read the configured replay window (default 300 s if not set).
        let window: u64 = env
            .storage()
            .instance()
            .get(&key_replay_window(env))
            .unwrap_or(300u64);
        let lower = now.saturating_sub(window);
        if timestamp < lower || timestamp > now {
            panic_with_error!(env, ErrorCode::InvalidTimestamp);
        }
    }

    fn next_attestation_id(env: &Env) -> u64 {
        let inst = env.storage().instance();
        let ck = key_counter(env);
        let id: u64 = inst.get(&ck).unwrap_or(0u64);
        let next = id.saturating_add(1);
        if next == u64::MAX {
            panic_with_error!(env, ErrorCode::AttestationLimitReached);
        }
        inst.set(&ck, &next);
        inst.extend_ttl(INSTANCE_TTL, INSTANCE_TTL);
        id
    }

    fn check_session_expiry(env: &Env, session_id: u64) -> Result<(), ErrorCode> {
        let sess_key = StorageKey::Session(session_id);
        let session: Session = env
            .storage()
            .persistent()
            .get::<_, Session>(&sess_key)
            .unwrap_or_else(|| panic_with_error!(env, ErrorCode::SessionNotFound));
        let now = env.ledger().timestamp();
        if now >= session.expires_at {
            // Publish the event on the error path so it's observable before panic
            env.events().publish_event(&crate::events::AnchorEvent::new(
                (
                    symbol_short!("session"),
                    symbol_short!("expired"),
                    session_id,
                ),
                SessionExpired {
                    session_id,
                    expired_at: now,
                },
            ));
            return Err(ErrorCode::SessionExpired);
        }
        Ok(())
    }

    fn decrement_subject_active_count(env: &Env, subject: &Address) {
        let key = StorageKey::SubjectActiveCount(subject.clone());
        let count: u64 = env.storage().persistent().get(&key).unwrap_or(0);
        if count > 0 {
            env.storage().persistent().set(&key, &(count - 1));
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
    }

    /// Storage placement evaluation (#629): per-attestation records (`Attest`,
    /// `SubjectAttestation`, `SubjectCount`) intentionally remain in
    /// *persistent* storage rather than moving to instance storage. Instance
    /// storage is a single shared entry per contract with a footprint limit;
    /// attestation volume is unbounded and grows per submission, so packing
    /// it into instance storage would blow past that limit and inflate the
    /// rent paid by every contract call, not just attestation reads. The
    /// already-hot, bounded-size counters (`TOTALCNT`, the attestation-id
    /// counter) are kept on instance storage, which is the correct trade-off:
    /// O(1) bounded data on instance, O(n) per-entry data on persistent with
    /// TTL bumped on access (see `get_attestation`, #630).
    fn store_attestation(
        env: &Env,
        id: u64,
        issuer: Address,
        subject: Address,
        timestamp: u64,
        payload_hash: Bytes,
        signature: Bytes,
        expires_at: Option<u64>,
        schema_id: Option<Symbol>,
    ) {
        let attestation = Attestation {
            id,
            issuer: issuer.clone(),
            subject: subject.clone(),
            timestamp,
            payload_hash,
            signature,
            issuer_revoked: false,
            expires_at,
            schema_id,
        };
        let key = StorageKey::Attest(id);
        env.storage().persistent().set(&key, &attestation);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Per-attestor count
        let attestor_count_key = StorageKey::PerAttestorCount(issuer);
        let attestor_count: u64 = env
            .storage()
            .persistent()
            .get(&attestor_count_key)
            .unwrap_or(0);
        env.storage()
            .persistent()
            .set(&attestor_count_key, &(attestor_count + 1));
        env.storage()
            .persistent()
            .extend_ttl(&attestor_count_key, PERSISTENT_TTL, PERSISTENT_TTL);

        // Subject-specific index for pagination support (#215)
        // Store only the ID to save storage space (O(1) extra space)
        let count_key = StorageKey::SubjectCount(subject.clone());
        let count: u64 = env.storage().persistent().get(&count_key).unwrap_or(0);

        let subj_att_key = StorageKey::SubjectAttestation(subject.clone(), count);
        env.storage().persistent().set(&subj_att_key, &id);
        env.storage()
            .persistent()
            .extend_ttl(&subj_att_key, PERSISTENT_TTL, PERSISTENT_TTL);

        env.storage().persistent().set(&count_key, &(count + 1));

        // Active (non-revoked) count exposed to UIs for pagination.
        let active_key = StorageKey::SubjectActiveCount(subject);
        let active_count: u64 = env.storage().persistent().get(&active_key).unwrap_or(0);
        env.storage()
            .persistent()
            .set(&active_key, &(active_count + 1));
        env.storage()
            .persistent()
            .extend_ttl(&active_key, PERSISTENT_TTL, PERSISTENT_TTL);

        let total_key = key_total_count(env);
        let total: u64 = env.storage().instance().get(&total_key).unwrap_or(0);
        env.storage().instance().set(&total_key, &(total + 1));
        env.storage()
            .persistent()
            .extend_ttl(&count_key, PERSISTENT_TTL, PERSISTENT_TTL);
    }

    fn store_span(
        env: &Env,
        request_id: &RequestId,
        operation: String,
        actor: Address,
        now: u64,
        status: String,
    ) {
        let span = TracingSpan {
            request_id: request_id.clone(),
            operation,
            actor,
            started_at: now,
            completed_at: now,
            status,
        };
        let key = StorageKey::Span(request_id.id.clone());
        env.storage().temporary().set(&key, &span);
        env.storage()
            .temporary()
            .extend_ttl(&key, SPAN_TTL, SPAN_TTL);
    }

    /// Verifies that the attestation signature is valid for the given payload hash
    /// using any of the attestation keys registered for the issuer via
    /// `add_attestation_key`. SEP-10 JWT verifying keys are never consulted (#1378).
    ///
    /// Two submission formats are accepted:
    ///
    /// * 64 bytes: a bare ed25519 signature. Every registered key is tried in turn
    ///   (supporting key rotation) using `ed25519-dalek`, which returns a `Result`
    ///   instead of trapping, so a failure on one key does not abort the loop.
    /// * 96 bytes: the 64-byte signature followed by the 32-byte public key that
    ///   produced it (a key hint). The hint must be one of the registered keys; the
    ///   signature is then checked once with the host function
    ///   `env.crypto().ed25519_verify`, which is much cheaper than in-WASM curve
    ///   arithmetic (#1377). The host function traps on a bad signature, which is
    ///   why it is only used when the signer names the key up front.
    ///
    /// `ed25519-dalek` is kept for the bare 64-byte format (and for `sep10_jwt`)
    /// because the host function cannot be used to probe several rotated keys.
    ///
    /// # Panics
    ///
    /// Panics with `ErrorCode::UnauthorizedAttestor` if no valid signature is found,
    /// if the signature format is invalid, or if a key hint is not registered.
    fn verify_attestation_signature(
        env: &Env,
        issuer: &Address,
        subject: &Address,
        timestamp: u64,
        payload_hash: &Bytes,
        signature: &Bytes,
    ) {
        use ed25519_dalek::{Signature, Verifier, VerifyingKey};

        // The signed message binds contract, network, issuer, subject and
        // timestamp as well as the payload hash (see `attestation_signing_digest`).
        let digest = attestation_signing_digest(env, issuer, subject, timestamp, payload_hash);
        let digest_bytes = Bytes::from_array(env, &digest);

        // A rotated-out key is only accepted while its overlap window is open.
        Self::prune_expired_attestation_key(env, issuer);

        // Retrieve the list of registered attestation keys for the issuer.
        let keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&StorageKey::AttestationKey(issuer.clone()))
            .unwrap_or_else(|| panic_with_error!(env, ErrorCode::UnauthorizedAttestor));

        if signature.len() == 96 {
            let mut raw = [0u8; 96];
            signature.copy_into_slice(&mut raw);
            let hint = Bytes::from_slice(env, &raw[64..]);
            if !keys.contains(&hint) {
                panic_with_error!(env, ErrorCode::UnauthorizedAttestor);
            }
            let mut sig_bytes = [0u8; 64];
            sig_bytes.copy_from_slice(&raw[..64]);
            let mut key_bytes = [0u8; 32];
            key_bytes.copy_from_slice(&raw[64..]);
            env.crypto().ed25519_verify(
                &BytesN::from_array(env, &key_bytes),
                &digest_bytes,
                &BytesN::from_array(env, &sig_bytes),
            );
            return;
        }

        if signature.len() != 64 {
            panic_with_error!(env, ErrorCode::UnauthorizedAttestor);
        }
        let mut sig_arr = [0u8; 64];
        signature.copy_into_slice(&mut sig_arr);
        let dalek_sig = Signature::from_bytes(&sig_arr);

        let msg = digest;

        // Try each registered key until one successfully verifies the signature.
        // This allows key rotation: an issuer can have up to MAX_VERIFYING_KEYS active keys,
        // and any one of them can be used to sign attestations.
        for key in keys.iter() {
            if key.len() != 32 {
                continue;
            }
            // Use non-trapping verification: convert to VerifyingKey and call verify(),
            // which returns a Result instead of trapping. This allows the loop to try
            // the next key on failure.
            if let Ok(verifying_key) = VerifyingKey::from_bytes(&key.clone().try_into().unwrap()) {
                if verifying_key.verify(&msg, &dalek_sig).is_ok() {
                    // Signature verified with this key
                    return;
                }
                // Signature did not verify with this key; try the next one
            }
            // Key format invalid; try the next one
        }

        // If we reach this point, no key verified the signature.
        panic_with_error!(env, ErrorCode::UnauthorizedAttestor);
    }

    pub fn get_rate_limit_rejections(env: Env, attestor: Address) -> u64 {
        crate::rate_limiter::RateLimiter::get_rate_limit_rejections(env, attestor)
    }

    /// Update the global rate limit configuration.
    /// Admin-only. Rejects invalid configurations (window_length=0 or max_submissions=0).
    pub fn update_rate_limit_config(
        env: Env,
        config: crate::rate_limiter::RateLimitConfig,
    ) -> Result<(), ErrorCode> {
        Self::require_not_paused(&env);
        let admin = Self::get_admin(env.clone());
        admin.require_auth();
        let contract_admin = Self::get_admin(env.clone());
        if admin != contract_admin {
            return Err(ErrorCode::UnauthorizedAttestor);
        }
        crate::rate_limiter::RateLimiter::update_config(&env, &admin, config, None)?;
        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("rllcfg")),
            RateLimitConfigUpdated { timestamp: now },
        ));
        Ok(())
    }

    /// Configure rate limits for a specific attestor.
    /// Admin-only. Rejects invalid configurations (window_length=0 or max_submissions=0).
    pub fn set_attestor_rate_limit(
        env: Env,
        attestor: Address,
        config: crate::rate_limiter::RateLimitConfig,
    ) -> Result<(), ErrorCode> {
        Self::require_not_paused(&env);
        let admin = Self::get_admin(env.clone());
        admin.require_auth();
        let contract_admin = Self::get_admin(env.clone());
        if admin != contract_admin {
            return Err(ErrorCode::UnauthorizedAttestor);
        }
        crate::rate_limiter::RateLimiter::update_config(&env, &admin, config, Some(&attestor))?;
        // #1361: emit governance event.
        let now = env.ledger().timestamp();
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("arllmt")),
            AttestorRateLimitSet {
                attestor,
                timestamp: now,
            },
        ));
        Ok(())
    }

    /// Reset the rate limit for a specified attestor.
    /// Admin-only. Clears submission_count and window_start_ledger; preserves total_requests.
    pub fn reset_attestor_rate_limit(env: Env, attestor: Address) -> Result<(), ErrorCode> {
        Self::require_not_paused(&env);
        Self::require_admin(&env);
        let admin = Self::get_admin(env.clone());
        crate::rate_limiter::RateLimiter::reset_rate_limit(&env, &admin, &attestor)
    }

    /// Set a credential rotation and encryption policy for an attestor.
    pub fn set_credential_policy(
        env: Env,
        attestor: Address,
        rotation_interval_seconds: u64,
        require_encryption: bool,
    ) {
        Self::require_admin(&env);
        let now = env.ledger().timestamp();
        let policy = CredentialPolicy {
            attestor: attestor.clone(),
            rotation_interval_seconds,
            require_encryption,
            last_rotated: now,
        };
        env.storage()
            .persistent()
            .set(&StorageKey::CredentialPolicy(attestor.clone()), &policy);
        // #1361: emit governance event.
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("credpol")),
            CredentialPolicySet {
                attestor,
                rotation_interval_seconds,
                require_encryption,
                timestamp: now,
            },
        ));
    }

    /// Get the credential policy for an attestor.
    pub fn get_credential_policy(env: Env, attestor: Address) -> Option<CredentialPolicy> {
        let key = StorageKey::CredentialPolicy(attestor);
        let policy = env.storage().persistent().get(&key);
        if policy.is_some() {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL, PERSISTENT_TTL);
        }
        policy
    }

    /// Store an encrypted credential for an attestor.
    pub fn store_encrypted_credential(
        env: Env,
        attestor: Address,
        credential_type: Symbol,
        encrypted_value: String,
        expires_at: u64,
    ) {
        Self::require_admin(&env);
        let now = env.ledger().timestamp();
        let cred = StoredCredential {
            attestor: attestor.clone(),
            credential_type,
            encrypted_value,
            expires_at,
            updated_at: now,
        };
        env.storage()
            .persistent()
            .set(&StorageKey::StoredCredential(attestor.clone()), &cred);
        // #1361: emit governance event.
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("credstr")),
            CredentialStored {
                attestor,
                credential_type: cred.credential_type.clone(),
                expires_at,
                timestamp: now,
            },
        ));
    }

    /// Check whether an attestor's credential needs rotation according to its policy or expiration.
    pub fn check_credential_rotation(env: Env, attestor: Address) -> bool {
        let now = env.ledger().timestamp();
        if let Some(cred) = env
            .storage()
            .persistent()
            .get::<_, StoredCredential>(&StorageKey::StoredCredential(attestor.clone()))
        {
            if cred.expires_at > 0 && now >= cred.expires_at {
                return true;
            }
        }
        if let Some(policy) = env
            .storage()
            .persistent()
            .get::<_, CredentialPolicy>(&StorageKey::CredentialPolicy(attestor))
        {
            if policy.rotation_interval_seconds > 0
                && now.saturating_sub(policy.last_rotated) >= policy.rotation_interval_seconds
            {
                return true;
            }
        }
        false
    }

    /// Rotate a credential for an attestor, updating its encrypted value and expiration.
    pub fn rotate_credential(
        env: Env,
        attestor: Address,
        credential_type: Symbol,
        new_encrypted_value: String,
        expires_at: u64,
    ) {
        Self::require_admin(&env);
        let now = env.ledger().timestamp();
        let cred = StoredCredential {
            attestor: attestor.clone(),
            credential_type,
            encrypted_value: new_encrypted_value,
            expires_at,
            updated_at: now,
        };
        let cred_key = StorageKey::StoredCredential(attestor.clone());
        env.storage().persistent().set(&cred_key, &cred);
        env.storage()
            .persistent()
            .extend_ttl(&cred_key, PERSISTENT_TTL, PERSISTENT_TTL);
        if let Some(mut policy) = env
            .storage()
            .persistent()
            .get::<_, CredentialPolicy>(&StorageKey::CredentialPolicy(attestor.clone()))
        {
            policy.last_rotated = now;
            env.storage()
                .persistent()
                .set(&StorageKey::CredentialPolicy(attestor.clone()), &policy);
        }
        // #1361: emit governance event.
        env.events().publish_event(&crate::events::AnchorEvent::new(
            (symbol_short!("admin"), symbol_short!("credrot")),
            CredentialRotated {
                attestor,
                credential_type: cred.credential_type.clone(),
                expires_at,
                timestamp: now,
            },
        ));
    }
}

impl AnchorKitContract {
    /// Rejects unknown or repeated service codes. Shared by `configure_services`
    /// and `cache_capabilities` (#1432).
    fn validate_service_codes(env: &Env, codes: &Vec<u32>) -> Result<(), ErrorCode> {
        if codes.is_empty() {
            return Err(ErrorCode::InvalidServiceType);
        }
        let mut seen = Vec::new(env);
        for s in codes.iter() {
            if s != SERVICE_DEPOSITS
                && s != SERVICE_WITHDRAWALS
                && s != SERVICE_QUOTES
                && s != SERVICE_KYC
                && s != SERVICE_EXCHANGE_QUOTES
            {
                return Err(ErrorCode::InvalidServiceType);
            }
            if seen.contains(s) {
                return Err(ErrorCode::InvalidServiceType);
            }
            seen.push_back(s);
        }
        Ok(())
    }

    /// One-time migration helper (admin-only): copy the issuer's existing SEP-10
    /// verifying keys into its attestation key set. Keys already present are skipped.
    /// The SEP-10 keys are left in place.
    ///
    /// Kept out of the `#[contractimpl]` block: it is an internal helper, and as an
    /// exported contract function its name exceeded Soroban's 32-character limit.
    pub fn migrate_sep10_keys_to_attestation_keys(env: Env, issuer: Address) {
        Self::require_admin(&env);
        let sep10_keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&StorageKey::Sep10Key(issuer.clone()))
            .unwrap_or_else(|| Vec::new(&env));
        let storage_key = StorageKey::AttestationKey(issuer);
        let mut keys: Vec<Bytes> = env
            .storage()
            .persistent()
            .get(&storage_key)
            .unwrap_or_else(|| Vec::new(&env));
        for k in sep10_keys.iter() {
            if keys.contains(&k) {
                continue;
            }
            if keys.len() >= sep10_jwt::MAX_VERIFYING_KEYS {
                panic_with_error!(&env, ErrorCode::ValidationError);
            }
            keys.push_back(k);
        }
        env.storage().persistent().set(&storage_key, &keys);
        env.storage()
            .persistent()
            .extend_ttl(&storage_key, PERSISTENT_TTL, PERSISTENT_TTL);
    }
}

/// Read the endpoint registered for `attestor` (empty string if unset).
pub fn get_endpoint(env: Env, attestor: Address) -> String {
    AnchorKitContract::get_endpoint(env, attestor)
}

/// Set the endpoint string for `attestor`. Must be called by the attestor.
pub fn set_endpoint(env: Env, attestor: Address, endpoint: String) {
    AnchorKitContract::set_endpoint(env, attestor, endpoint)
}

/// Return the contract admin address (set at deploy time).
pub fn get_admin(env: Env) -> Address {
    AnchorKitContract::get_admin(env)
}

/// Total number of attestations recorded by the contract, across all attestors.
pub fn get_attestation_count(env: Env) -> u64 {
    AnchorKitContract::get_attestation_count(env)
}

/// Number of non-revoked attestations recorded for `subject`.
///
/// Public SDK API wrapper; called only via the generated contract client,
/// so the free-function form itself is not referenced internally.
#[allow(dead_code)]
pub fn get_subject_attestation_count(env: Env, subject: Address) -> u64 {
    AnchorKitContract::get_subject_attestation_count(env, subject)
}

#[cfg(test)]
#[path = "attestation_validation_tests.rs"]
mod attestation_validation_tests;

#[cfg(test)]
#[path = "attestor_event_tests.rs"]
mod attestor_event_tests;

#[cfg(test)]
#[path = "attestor_key_rotation_tests.rs"]
mod attestor_key_rotation_tests;

/// Domain separator for attestation signatures; bump on any format change.
pub const ATTESTATION_SIGNING_DOMAIN: &[u8] = b"anchorkit-attest-v1";

/// The 32 bytes an issuer signs to attest to `(subject, timestamp, payload_hash)`:
///
/// `sha256("anchorkit-attest-v1" || network_id || contract_xdr || issuer_xdr || subject_xdr || timestamp_be8 || payload_hash)`
///
/// where each `*_xdr` is the address's `ScAddress` XDR. Off-chain signers must
/// build the identical message; see `docs/test_vectors.md`.
pub fn attestation_signing_digest(
    env: &Env,
    issuer: &Address,
    subject: &Address,
    timestamp: u64,
    payload_hash: &Bytes,
) -> [u8; 32] {
    use soroban_sdk::xdr::ToXdr;

    let mut msg = Bytes::from_slice(env, ATTESTATION_SIGNING_DOMAIN);
    msg.append(&Bytes::from_array(
        env,
        &env.ledger().network_id().to_array(),
    ));
    msg.append(&env.current_contract_address().to_xdr(env));
    msg.append(&issuer.clone().to_xdr(env));
    msg.append(&subject.clone().to_xdr(env));
    msg.append(&Bytes::from_array(env, &timestamp.to_be_bytes()));
    msg.append(payload_hash);
    env.crypto().sha256(&msg).to_array()
}
