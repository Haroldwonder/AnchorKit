use soroban_sdk::{contracttype, Address, Bytes, String, Symbol};

/// Typed storage keys for all contract state.
///
/// Using an enum prevents typos in raw string literals and makes every
/// storage access site self-documenting.
///
/// Note: the admin address is stored under the `key_admin(env)` Vec<Symbol>
/// key in instance storage (see the helper below). There is no `Admin` variant
/// here to avoid having two representations for the same logical key.
#[contracttype]
#[derive(Clone)]
pub enum StorageKey {
    /// SEP-10 JWT verifying key for an attestor (persistent).
    Sep10Key(Address),
    /// Ed25519 attestation-signing keys for an issuer (persistent). Kept separate
    /// from `Sep10Key` so web-auth key rotation never affects attestation signing.
    AttestationKey(Address),
    /// Active self-service attestation key rotation (old key + overlap expiry).
    AttestationKeyRotation(Address),
    /// Whether an address is a registered attestor (persistent).
    Attestor(Address),
    /// Revocation marker for an attestor — present when the attestor has been
    /// revoked. Used by `get_attestation` to populate `issuer_revoked` without
    /// rewriting every stored attestation (persistent).
    AttestorRevoked(Address),
    /// First attestation ID not covered by the attestor's latest revocation.
    /// Attestations with a lower ID remain revoked after re-registration.
    AttestorRevokedBefore(Address),
    /// Admin suspension flag: freezes an attestor without revoking it (#1570).
    AttestorSuspended(Address),
    /// HTTPS endpoint URL for an attestor (persistent).
    Endpoint(Address),
    /// Supported services record for an anchor (persistent).
    Services(Address),
    /// Replay-protection flag for a payload hash (persistent).
    Used(Bytes),
    /// Attestation record by ID (persistent).
    Attest(u64),
    /// Per-subject attestation index high-water mark (persistent).
    SubjectCount(Address),
    /// Active (non-revoked) attestation count for a subject (persistent).
    SubjectActiveCount(Address),
    /// Per-subject attestation index entry (persistent).
    SubjectAttestation(Address, u64),
    /// Tracing span keyed by request-ID bytes (temporary).
    Span(Bytes),
    /// Session record by session ID (persistent).
    Session(u64),
    /// Session operation count by session ID (persistent).
    SessionOpCount(u64),
    /// Audit log entry by log ID (persistent).
    AuditLog(u64),
    /// Maximum number of audit log entries to retain (instance storage).
    AuditLogMaxSize,
    /// Maximum page size allowed when listing attestations (instance storage).
    MaxPageSize,
    /// Admin-configured session lifetime in seconds (instance storage).
    SessionTtlSeconds,
    /// Quote record keyed by anchor + quote ID (persistent).
    Quote(Address, u64),
    /// Latest quote ID for an anchor (persistent).
    LatestQuote(Address),
    /// Cancellation marker for an anchor's quote (persistent, #1508).
    QuoteCancelled(Address, u64),
    /// Index of an anchor's active quote IDs, pruned on expiry/cancel (persistent, #1510).
    AnchorQuotes(Address),
    /// Anchors whose latest quote covers `(base_asset, quote_asset)` (persistent, #1511).
    PairAnchors(String, String),
    /// Metadata cache for an anchor (temporary).
    MetadataCache(Address),
    /// Capabilities cache for an anchor (temporary).
    CapabilitiesCache(Address),
    /// Health status for an anchor (persistent).
    Health(Address),
    /// Routing metadata for an anchor (persistent).
    AnchorMeta(Address),
    /// ISO 3166-1 alpha-3 jurisdiction for an anchor (persistent).
    AnchorJurisdiction(Address),
    /// Stellar.toml cache for an anchor (temporary).
    TomlCache(Address),
    /// Running count of registered attestors (instance storage via key_attestor_count).
    AttestorCount,
    /// Per-attestor rate-limit state — submission count + window start (persistent).
    RateLimitState(Address),
    /// Per-attestor rate-limit configuration override (persistent).
    RateLimitOverride(Address),
    /// Per-attestor attestation count (persistent).
    PerAttestorCount(Address),
    /// Revocation marker for an individual attestation (persistent).
    AttestationRevoked(u64),
    /// Marker that `QuoteExpiredEvent` was already emitted for an anchor's quote (persistent).
    ExpiredNotified(Address, u64),
    /// Contract pause state (instance storage).
    IsPaused,
    /// Credential policy for an attestor (persistent).
    CredentialPolicy(Address),
    /// Stored credential for an attestor (persistent).
    StoredCredential(Address),
    /// Contract code version, bumped by every `upgrade` (instance storage).
    ContractVersion,
    /// Admin-managed attestation payload schema registry (#1514, persistent).
    AttestationSchema(Symbol),
    // --- Instance-storage counters (stored as Vec<Symbol> keys) ---
    // These are kept as plain symbol_short! vecs because instance storage
    // requires a Vec<Symbol> key; they are defined as named constants below.
}

// Instance-storage counter keys (Vec<Symbol>).
// Defined as functions returning the canonical key to avoid repetition.
use soroban_sdk::{symbol_short, Env, Vec};

pub fn key_admin(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("ADMIN")]
}
pub fn key_counter(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("ATST_CNT")]
}
pub fn key_session_counter(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("SESS_CNT")]
}
pub fn key_quote_counter(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("QUOT_CNT")]
}
pub fn key_audit_counter(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("AUD_CNT")]
}
pub fn key_total_count(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("TOTALCNT")]
}
pub fn key_audit_log_offset(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("AUD_OFF")]
}
pub fn key_anchor_list(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("ANCHORS")]
}
pub fn key_health_threshold(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("HLTH_TR")]
}
pub fn key_replay_window(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("REPL_WIN")]
}
pub fn key_clock_skew(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("CLK_SKEW")]
}
pub fn key_attestor_count(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("ATTCNT")]
}
pub fn key_attestor_list(env: &Env) -> Vec<Symbol> {
    soroban_sdk::vec![env, symbol_short!("ATTLST")]
}
