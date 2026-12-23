#![cfg(feature = "std")]

//! AnchorKit CLI entry point.
//!
//! This file only defines the argument parser and dispatches to the
//! per-command modules under `commands/`. Shared output helpers live in
//! `output.rs`, CLI-wide settings (network, contract ID) in `settings.rs`,
//! input validators in `validation.rs` and the Soroban RPC client in
//! `soroban_rpc.rs`.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tracing_subscriber::{fmt, EnvFilter};

// Must stay first: shadows println!/eprintln! for every module below (#1497).
#[macro_use]
mod plain;
mod commands;
mod exit_code;
mod output;
mod secret;
mod settings;
mod soroban_rpc;
mod validation;

use commands::*;
use settings::validate_network_arg;
use validation::validate_contract_id;

/// Resolve the effective log level from the `--log-level` flag, the
/// `ANCHORKIT_LOG_LEVEL` env var, `RUST_LOG`, or the "info" default.
fn resolve_log_level(flag: Option<&str>) -> String {
    if let Some(l) = flag {
        return l.to_string();
    }
    std::env::var("ANCHORKIT_LOG_LEVEL")
        .or_else(|_| std::env::var("RUST_LOG"))
        .unwrap_or_else(|_| "info".to_string())
}

/// Resolve the effective log format from the `--log-format` flag or the
/// `ANCHORKIT_LOG_FORMAT` env var, defaulting to "text".
fn resolve_log_format(flag: Option<&str>) -> String {
    match flag {
        Some(f) if matches!(f, "text" | "json") => f.to_string(),
        _ => match std::env::var("ANCHORKIT_LOG_FORMAT").ok().as_deref() {
            Some("json") => "json".to_string(),
            _ => "text".to_string(),
        },
    }
}

#[derive(Parser)]
#[command(
    name = "anchorkit",
    about = "AnchorKit CLI for Soroban anchor management",
    after_help = exit_code::EXIT_CODES_HELP
)]
struct Cli {
    /// Disable emoji and decorations (also enabled by NO_COLOR or a non-TTY stream)
    #[arg(long, global = true, visible_alias = "no-emoji")]
    plain: bool,
    /// Log output format: text or json
    #[arg(long, value_name = "FORMAT", value_parser = clap::value_parser!(String))]
    log_format: Option<String>,
    /// Log level: trace, debug, info, warn, error (also RUST_LOG)
    #[arg(long, value_name = "LEVEL", value_parser = clap::value_parser!(String))]
    log_level: Option<String>,
    /// Deployed AnchorKit contract ID (starts with C, 56 chars).
    /// Takes precedence over the ANCHORKIT_CONTRACT_ID / SOROBAN_CONTRACT_ID
    /// env vars and the `deployment.contract_id` config file key.
    #[arg(long, global = true, value_name = "CONTRACT_ID", value_parser = validate_contract_id)]
    contract_id: Option<String>,
    /// Config file (JSON or TOML) to read `deployment.contract_id` from.
    /// Defaults to the ANCHORKIT_CONFIG env var.
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<String>,
    /// Read the signing secret key from the OS keyring (service "anchorkit", user "default")
    #[arg(long, global = true)]
    secret_keyring: bool,
    /// File containing the signing secret key. Takes precedence over the
    /// STELLAR_SECRET_KEY / SOROBAN_SECRET_KEY / ANCHORKIT_SECRET_KEY env vars.
    #[arg(long, global = true, value_name = "PATH")]
    secret_file: Option<String>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Build the smart contract
    Build {
        /// Build in release mode
        #[arg(long)]
        release: bool,
    },
    /// Deploy to Stellar network
    Deploy {
        /// Target network (testnet, mainnet)
        #[arg(long, default_value = "testnet", value_parser = validate_network_arg)]
        network: String,
    },
    /// Initialize contract with admin
    Init {
        /// Admin account address
        #[arg(long)]
        admin: String,
        /// Target network (testnet, mainnet, futurenet).
        /// Defaults to the ANCHORKIT_NETWORK env var, then "testnet".
        #[arg(long, value_parser = validate_network_arg)]
        network: Option<String>,
    },
    /// Run environment diagnostics
    Doctor,
    /// Validate configuration files (JSON and TOML)
    Validate {
        /// Path to config file or directory (defaults to configs/)
        #[arg(default_value = "configs")]
        path: String,
    },
    /// Register a new attestor
    Register {
        /// Stellar address of the attestor
        #[arg(long)]
        address: String,
        /// Comma-separated services: deposits, withdrawals, quotes, kyc
        #[arg(long)]
        services: Option<String>,
        /// Attestor endpoint URL
        #[arg(long)]
        endpoint: Option<String>,
        /// Output format: json, text, or table
        #[arg(long, default_value = "text")]
        output: String,
    },
    /// Inspect registered attestors
    Attestors {
        #[command(subcommand)]
        action: AttestorsAction,
    },
    /// Submit attestation
    Attest {
        /// Subject address
        #[arg(long)]
        subject: String,
        /// Payload hash
        #[arg(long)]
        payload_hash: String,
        /// Session ID for tracking
        #[arg(long)]
        session: Option<String>,
        /// Optional registered payload schema ID (e.g. kyc_result_v1)
        #[arg(long)]
        schema_id: Option<String>,
        /// Target network (testnet, mainnet, futurenet).
        /// Defaults to the ANCHORKIT_NETWORK env var, then "testnet".
        #[arg(long, value_parser = validate_network_arg)]
        network: Option<String>,
    },
    /// Query attestation by ID
    Query {
        /// Attestation ID to query (the numeric ID returned by submit_attestation)
        #[arg(long)]
        transaction_id: String,
        /// Output format: json, text, or table
        #[arg(long, default_value = "text")]
        output: String,
        /// Target network (testnet, mainnet, futurenet).
        /// Defaults to the ANCHORKIT_NETWORK env var, then "testnet".
        #[arg(long, value_parser = validate_network_arg)]
        network: Option<String>,
    },
    /// Dry-run transaction routing and print the selected quote
    Quote {
        /// Base asset to sell (for example USDC)
        #[arg(long)]
        base: String,
        /// Quote asset to buy (for example NGN)
        #[arg(long)]
        quote: String,
        /// Amount of the base asset to route
        #[arg(long)]
        amount: u64,
        /// Routing strategy: LowestFee, FastestSettlement, HighestReputation, Balanced, or Weighted
        #[arg(long, default_value = "LowestFee")]
        strategy: String,
        /// Print every eligible quote candidate
        #[arg(long)]
        all_candidates: bool,
        /// Output format: json, text, or table
        #[arg(long, default_value = "text")]
        output: String,
        /// Target network (testnet, mainnet, futurenet).
        #[arg(long, value_parser = validate_network_arg)]
        network: Option<String>,
    },
    /// Check attestor health
    Health {
        /// Specific attestor to check
        #[arg(long)]
        attestor: Option<String>,
        /// Watch mode with continuous monitoring
        #[arg(long)]
        watch: bool,
        /// Interval in seconds for watch mode
        #[arg(long, default_value = "60")]
        interval: u64,
        /// Output format: json, text, or table
        #[arg(long, default_value = "text")]
        output: String,
        /// Target network (testnet, mainnet, futurenet).
        /// Defaults to the ANCHORKIT_NETWORK env var, then "testnet".
        #[arg(long, value_parser = validate_network_arg)]
        network: Option<String>,
    },
    /// Run contract tests
    Test {
        /// Run specific test pattern
        #[arg(long)]
        pattern: Option<String>,
        /// Verbose output
        #[arg(long)]
        verbose: bool,
    },
    /// Export audit logs
    #[command(name = "export-audit")]
    ExportAudit {
        /// Output format: json or csv
        #[arg(long, default_value = "json")]
        format: String,
        /// Output file path
        #[arg(long, short)]
        output: String,
    },
    /// Manage AnchorKit configuration
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    /// Fetch and display audit log entries
    #[command(name = "audit")]
    Audit {
        #[command(subcommand)]
        action: AuditAction,
    },
    /// Manage interaction sessions
    #[command(name = "session")]
    Session {
        #[command(subcommand)]
        action: SessionAction,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Validate configuration files using validate_config.py
    Validate {
        /// Path to a JSON config file or directory (defaults to configs/)
        #[arg(default_value = "configs")]
        path: String,
    },
    /// Interactively create a new validated AnchorKit config file
    Init,
}

#[derive(Subcommand)]
enum AttestorsAction {
    /// List the attestors registered on the contract
    List {
        /// Number of attestors to skip
        #[arg(long, default_value_t = 0)]
        offset: u64,
        /// Maximum number of attestors to return (capped by the contract's page size)
        #[arg(long, default_value_t = 100)]
        limit: u32,
        /// Output format: json, text, or table
        #[arg(long, default_value = "text")]
        output: String,
    },
}

#[derive(Subcommand)]
enum AuditAction {
    /// Fetch and display a single audit log entry by ID
    Get {
        /// Audit log entry ID
        #[arg(value_name = "LOG_ID")]
        log_id: u64,
    },
    /// List audit log entries for a session
    List {
        /// Session ID to filter by
        #[arg(long)]
        session: u64,
        /// Start from this log ID (defaults to 0)
        #[arg(long)]
        from: Option<u64>,
        /// End at this log ID (defaults to latest)
        #[arg(long)]
        to: Option<u64>,
        /// Output format: text (default), json, or csv
        #[arg(long, default_value = "text")]
        format: String,
        /// Pretty-print JSON (only for json format)
        #[arg(long)]
        pretty: bool,
    },
}

#[derive(Subcommand)]
enum SessionAction {
    /// Create a new interaction session
    Create {
        /// Stellar address of the session initiator (optional, uses STELLAR_SECRET_KEY if not provided)
        #[arg(long)]
        initiator: Option<String>,
    },
    /// Retrieve session details by ID
    Get {
        /// Session ID to retrieve
        #[arg(value_name = "SESSION_ID")]
        session_id: u64,
    },
    /// List all active sessions
    List {
        /// Output format: text (default), json, or csv
        #[arg(long, default_value = "text")]
        format: String,
        /// Pretty-print JSON (only for json format)
        #[arg(long)]
        pretty: bool,
        /// Maximum number of sessions to retrieve (defaults to 100)
        #[arg(long)]
        limit: Option<u64>,
    },
}

/// Resolve the signing secret: `--secret-file`, then the env var, then the
/// keyring. Errors never include the secret itself.
fn resolve_secret(
    file: Option<&str>,
    env_value: Option<String>,
    keyring: impl FnOnce() -> Option<String>,
) -> Result<Option<String>, String> {
    if let Some(path) = file {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read secret file {path}: {}", e.kind()))?;
        let secret = raw.trim();
        if secret.is_empty() {
            return Err(format!("secret file {path} is empty"));
        }
        return Ok(Some(secret.to_string()));
    }
    Ok(env_value.filter(|v| !v.trim().is_empty()).or_else(keyring))
}

fn main() {
    let cli = Cli::parse();
    if cli.secret_file.is_some() {
        let env_value = std::env::var("STELLAR_SECRET_KEY").ok();
        match resolve_secret(cli.secret_file.as_deref(), env_value, || None) {
            Ok(Some(secret)) => std::env::set_var("STELLAR_SECRET_KEY", secret),
            Ok(None) => {}
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(exit_code::CONFIG);
            }
        }
    }
    if cli.plain {
        plain::FORCE_PLAIN.store(true, Ordering::Relaxed);
    }

    // ── structured logging (issue #1532) ────────────────────────────────────
    let log_format = resolve_log_format(cli.log_format.as_deref());
    let log_level = resolve_log_level(cli.log_level.as_deref());
    let env_filter = EnvFilter::try_new(&log_level).unwrap_or_else(|_| EnvFilter::new("info"));
    if log_format == "json" {
        fmt()
            .json()
            .with_env_filter(env_filter)
            .with_target(false)
            .init();
    } else {
        fmt().with_env_filter(env_filter).init();
    }
    // ────────────────────────────────────────────────────────────────────────

    settings::init(cli.contract_id, cli.config);
    secret::init(
        cli.secret_file.as_deref().map(PathBuf::from),
        cli.secret_keyring,
    );

    match cli.command {
        Commands::Build { release } => build::run_build(release),
        Commands::Deploy { network } => deploy::run_deploy(&network),
        Commands::Init { admin, network } => init::run_init(&admin, network.as_deref()),
        Commands::Doctor => doctor::run_doctor(),
        Commands::Validate { path } => validate::run_validate(&path),
        Commands::Register {
            address,
            services,
            endpoint,
            output,
        } => register::run_register(&address, services.as_deref(), endpoint.as_deref(), &output),
        Commands::Attestors { action } => match action {
            AttestorsAction::List {
                offset,
                limit,
                output,
            } => attestors::run_attestors_list(offset, limit, &output),
        },
        Commands::Attest {
            subject,
            payload_hash,
            session,
            schema_id,
            network,
        } => attest::run_attest(
            &subject,
            &payload_hash,
            session.as_deref(),
            schema_id.as_deref(),
            network.as_deref(),
        ),
        Commands::Query {
            transaction_id,
            output,
            network,
        } => query::run_query(&transaction_id, &output, network.as_deref()),
        Commands::Quote {
            base,
            quote,
            amount,
            strategy,
            all_candidates,
            output,
            network,
        } => quote::run_quote(
            &base,
            &quote,
            amount,
            &strategy,
            all_candidates,
            &output,
            network.as_deref(),
        ),
        Commands::Health {
            attestor,
            watch,
            interval,
            output,
            network,
        } => health::run_health(
            attestor.as_deref(),
            watch,
            interval,
            &output,
            network.as_deref(),
        ),
        Commands::Test { pattern, verbose } => test::run_test(pattern.as_deref(), verbose),
        Commands::ExportAudit { format, output } => {
            export_audit::run_export_audit(&format, &output)
        }
        Commands::Config { command } => match command {
            ConfigCommands::Validate { path } => config::run_config_validate(&path),
            ConfigCommands::Init => config::run_config_init(),
        },
        Commands::Audit { action } => match action {
            AuditAction::Get { log_id } => audit::run_audit_get(log_id),
            AuditAction::List {
                session,
                from,
                to,
                format,
                pretty,
            } => audit::run_audit_list(session, from, to, &format, pretty),
        },
        Commands::Session { action } => match action {
            SessionAction::Create { initiator } => session::run_session_create(initiator),
            SessionAction::Get { session_id } => session::run_session_get(session_id),
            SessionAction::List {
                format,
                pretty,
                limit,
            } => session::run_session_list(&format, pretty, limit),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, content: &str) -> String {
        let path =
            std::env::temp_dir().join(format!("anchorkit_secret_{}_{name}", std::process::id()));
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn file_wins_over_env_and_keyring() {
        let path = temp_file("order", "SFILE\n");
        let got = resolve_secret(Some(&path), Some("SENV".into()), || Some("SKEY".into()));
        assert_eq!(got.unwrap().as_deref(), Some("SFILE"));
    }

    #[test]
    fn env_wins_over_keyring() {
        let got = resolve_secret(None, Some("SENV".into()), || Some("SKEY".into()));
        assert_eq!(got.unwrap().as_deref(), Some("SENV"));
    }

    #[test]
    fn keyring_is_last_resort() {
        let got = resolve_secret(None, None, || Some("SKEY".into()));
        assert_eq!(got.unwrap().as_deref(), Some("SKEY"));
    }

    #[test]
    fn empty_secret_file_is_rejected() {
        let path = temp_file("empty", "  \n");
        let err = resolve_secret(Some(&path), Some("SENV".into()), || None).unwrap_err();
        assert!(err.contains("empty"));
    }

    #[test]
    fn errors_do_not_leak_secret() {
        let err =
            resolve_secret(Some("/nonexistent/secret"), Some("SENV".into()), || None).unwrap_err();
        assert!(!err.contains("SENV"));
    }
}
