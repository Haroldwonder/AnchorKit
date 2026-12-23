//! CLI-wide settings: target network and deployed contract ID.
//!
//! # Contract ID precedence
//!
//! The contract ID used by `query`, `health`, `attest`, `session` and `audit`
//! (and `export-audit`) is resolved in this order — the first one set wins:
//!
//! 1. the global `--contract-id <CONTRACT_ID>` flag
//! 2. the `ANCHORKIT_CONTRACT_ID` env var
//! 3. the `SOROBAN_CONTRACT_ID` env var
//! 4. the `deployment.contract_id` key of the config file given by the global
//!    `--config <PATH>` flag or, if that is absent, the `ANCHORKIT_CONFIG`
//!    env var (JSON or TOML, e.g. the file written by `anchorkit config init`)

use std::sync::OnceLock;

use crate::validation::validate_contract_id;

pub const VALID_NETWORKS: &[&str] = &["testnet", "mainnet", "futurenet"];

pub const CONTRACT_ID_ENV: &str = "ANCHORKIT_CONTRACT_ID";
pub const CONTRACT_ID_ENV_ALT: &str = "SOROBAN_CONTRACT_ID";
pub const CONFIG_ENV: &str = "ANCHORKIT_CONFIG";

/// Shown wherever a command needs a contract ID but none is configured.
pub const CONTRACT_ID_NOT_CONFIGURED: &str =
    "no contract ID configured — pass --contract-id <CONTRACT_ID>, \
     set ANCHORKIT_CONTRACT_ID (or SOROBAN_CONTRACT_ID), or add `deployment.contract_id` \
     to the config file given by --config / ANCHORKIT_CONFIG";

/// Placeholder printed in generated soroban CLI commands when no contract ID
/// is configured.
pub const CONTRACT_ID_PLACEHOLDER: &str = "<CONTRACT_ID>";

static CONTRACT_ID_FLAG: OnceLock<Option<String>> = OnceLock::new();
static CONFIG_FLAG: OnceLock<Option<String>> = OnceLock::new();

/// Record the global `--contract-id` and `--config` flags. Called once from
/// `main` right after argument parsing.
pub fn init(contract_id: Option<String>, config: Option<String>) {
    let _ = CONTRACT_ID_FLAG.set(contract_id);
    let _ = CONFIG_FLAG.set(config);
}

// ── network ──────────────────────────────────────────────────────────────────

pub fn validate_network_arg(s: &str) -> Result<String, String> {
    if VALID_NETWORKS.contains(&s) {
        Ok(s.to_string())
    } else {
        Err(format!(
            "invalid network '{}'; expected one of: {}",
            s,
            VALID_NETWORKS.join(", ")
        ))
    }
}

/// Resolve the effective network from an optional CLI flag, the
/// `ANCHORKIT_NETWORK` env var, or the "testnet" default (in that order).
pub fn resolve_network(flag: Option<&str>) -> String {
    if let Some(n) = flag {
        return n.to_string();
    }
    std::env::var("ANCHORKIT_NETWORK")
        .or_else(|_| std::env::var("SOROBAN_NETWORK"))
        .unwrap_or_else(|_| "testnet".to_string())
}

// ── contract ID ──────────────────────────────────────────────────────────────

/// Resolve the contract ID using the precedence documented at the top of this
/// module. Returns `Ok(None)` when no source provides one, and `Err` when a
/// source is set but invalid (bad format, unreadable config file, …).
pub fn contract_id() -> Result<Option<String>, String> {
    if let Some(Some(id)) = CONTRACT_ID_FLAG.get() {
        return Ok(Some(id.clone()));
    }

    for var in [CONTRACT_ID_ENV, CONTRACT_ID_ENV_ALT] {
        if let Ok(value) = std::env::var(var) {
            let value = value.trim();
            if !value.is_empty() {
                return validate_contract_id(value)
                    .map(Some)
                    .map_err(|e| format!("{var}: {e}"));
            }
        }
    }

    match config_path() {
        Some(path) => contract_id_from_config(&path),
        None => Ok(None),
    }
}

/// Like [`contract_id`], but treats a missing contract ID as an error.
pub fn require_contract_id() -> Result<String, String> {
    contract_id()?.ok_or_else(|| CONTRACT_ID_NOT_CONFIGURED.to_string())
}

/// Contract ID to show in generated soroban CLI commands: the configured one,
/// or `<CONTRACT_ID>` when none is set. Exits with an error when a source is
/// set but invalid, rather than silently falling back to the placeholder.
pub fn contract_id_or_placeholder() -> String {
    match contract_id() {
        Ok(Some(id)) => id,
        Ok(None) => CONTRACT_ID_PLACEHOLDER.to_string(),
        Err(e) => {
            eprintln!("❌ {}", e);
            std::process::exit(1);
        }
    }
}

fn config_path() -> Option<String> {
    if let Some(Some(path)) = CONFIG_FLAG.get() {
        return Some(path.clone());
    }
    std::env::var(CONFIG_ENV)
        .ok()
        .filter(|p| !p.trim().is_empty())
}

/// Read `deployment.contract_id` from a JSON or TOML config file.
fn contract_id_from_config(path: &str) -> Result<Option<String>, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read config file '{}': {}", path, e))?;

    let config: serde_json::Value = if path.ends_with(".toml") {
        let value: toml::Value = toml::from_str(&content)
            .map_err(|e| format!("invalid TOML in config file '{}': {}", path, e))?;
        serde_json::to_value(value)
            .map_err(|e| format!("cannot read config file '{}': {}", path, e))?
    } else {
        serde_json::from_str(&content)
            .map_err(|e| format!("invalid JSON in config file '{}': {}", path, e))?
    };

    match config.get("deployment").and_then(|d| d.get("contract_id")) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(id)) if id.trim().is_empty() => Ok(None),
        Some(serde_json::Value::String(id)) => validate_contract_id(id.trim())
            .map(Some)
            .map_err(|e| format!("{}: deployment.contract_id: {}", path, e)),
        Some(_) => Err(format!("{}: deployment.contract_id must be a string", path)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Env vars are process-global, so tests that touch them run serially.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    const ID_ENV: &str = "CAAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQC526";
    const ID_ALT: &str = "CABAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAEAQCAIBAFNSZ";
    const ID_CFG: &str = "CABQGAYDAMBQGAYDAMBQGAYDAMBQGAYDAMBQGAYDAMBQGAYDAMBQGCK3";

    const VARS: &[&str] = &[
        CONTRACT_ID_ENV,
        CONTRACT_ID_ENV_ALT,
        CONFIG_ENV,
        "ANCHORKIT_NETWORK",
        "SOROBAN_NETWORK",
        "SOROBAN_RPC_URL",
        "ANCHORKIT_RPC_URL",
    ];

    fn clear_env() {
        for v in VARS {
            std::env::remove_var(v);
        }
    }

    fn write_config(name: &str, content: &str) -> String {
        let path = std::env::temp_dir().join(format!(
            "anchorkit-settings-{}-{}",
            std::process::id(),
            name
        ));
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn json_cfg(id: &str) -> String {
        format!("{{\"deployment\":{{\"contract_id\":\"{id}\"}}}}")
    }

    #[test]
    fn network_defaults_to_testnet() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        assert_eq!(resolve_network(None), "testnet");
    }

    #[test]
    fn network_flag_beats_env_beats_default() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        std::env::set_var("ANCHORKIT_NETWORK", "mainnet");
        assert_eq!(resolve_network(None), "mainnet");
        assert_eq!(resolve_network(Some("futurenet")), "futurenet");
        clear_env();
    }

    #[test]
    fn unknown_network_is_an_error() {
        let err = validate_network_arg("bogusnet").unwrap_err();
        assert!(err.contains("invalid network 'bogusnet'"));
        for n in VALID_NETWORKS {
            assert_eq!(validate_network_arg(n).unwrap(), *n);
        }
    }

    #[test]
    fn network_presets_resolve_rpc_url() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        assert_eq!(
            crate::soroban_rpc::get_rpc_url_for_network("testnet").unwrap(),
            "https://soroban-testnet.stellar.org"
        );
        assert_eq!(
            crate::soroban_rpc::get_rpc_url_for_network("futurenet").unwrap(),
            "https://rpc-futurenet.stellar.org"
        );
        assert!(crate::soroban_rpc::get_rpc_url_for_network("mainnet").is_err());
        assert!(crate::soroban_rpc::get_rpc_url_for_network("bogusnet").is_err());
    }

    #[test]
    fn rpc_url_env_overrides_preset() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        std::env::set_var("SOROBAN_RPC_URL", "http://localhost:8000");
        assert_eq!(
            crate::soroban_rpc::get_rpc_url_for_network("mainnet").unwrap(),
            "http://localhost:8000"
        );
        clear_env();
    }

    #[test]
    fn contract_id_env_beats_alt_env_beats_config() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        let cfg = write_config("precedence.json", &json_cfg(ID_CFG));
        std::env::set_var(CONFIG_ENV, &cfg);
        assert_eq!(contract_id().unwrap().as_deref(), Some(ID_CFG));

        std::env::set_var(CONTRACT_ID_ENV_ALT, ID_ALT);
        assert_eq!(contract_id().unwrap().as_deref(), Some(ID_ALT));

        std::env::set_var(CONTRACT_ID_ENV, ID_ENV);
        assert_eq!(contract_id().unwrap().as_deref(), Some(ID_ENV));

        clear_env();
        let _ = std::fs::remove_file(cfg);
    }

    #[test]
    fn contract_id_default_is_none_and_required_errors() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        assert_eq!(contract_id().unwrap(), None);
        assert_eq!(
            require_contract_id().unwrap_err(),
            CONTRACT_ID_NOT_CONFIGURED
        );
    }

    #[test]
    fn invalid_env_contract_id_is_an_error() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_env();
        std::env::set_var(CONTRACT_ID_ENV, "not-a-contract");
        assert!(contract_id().unwrap_err().starts_with(CONTRACT_ID_ENV));
        clear_env();
    }

    #[test]
    fn config_file_json_and_toml() {
        let json = write_config("ok.json", &json_cfg(ID_CFG));
        let toml = write_config(
            "ok.toml",
            &format!("[deployment]\ncontract_id = \"{ID_CFG}\"\n"),
        );
        assert_eq!(
            contract_id_from_config(&json).unwrap().as_deref(),
            Some(ID_CFG)
        );
        assert_eq!(
            contract_id_from_config(&toml).unwrap().as_deref(),
            Some(ID_CFG)
        );
        let _ = std::fs::remove_file(json);
        let _ = std::fs::remove_file(toml);
    }

    #[test]
    fn config_file_errors_and_empty_values() {
        assert!(contract_id_from_config("/nonexistent/anchorkit.json")
            .unwrap_err()
            .contains("cannot read config file"));

        let bad = write_config("bad.json", "{ not json");
        assert!(contract_id_from_config(&bad)
            .unwrap_err()
            .contains("invalid JSON"));
        let _ = std::fs::remove_file(bad);

        let none = write_config("none.json", "{}");
        assert_eq!(contract_id_from_config(&none).unwrap(), None);
        let _ = std::fs::remove_file(none);

        let num = write_config("num.json", "{\"deployment\":{\"contract_id\":5}}");
        assert!(contract_id_from_config(&num)
            .unwrap_err()
            .contains("must be a string"));
        let _ = std::fs::remove_file(num);

        let invalid = write_config("invalid.json", &json_cfg("abc"));
        assert!(contract_id_from_config(&invalid).is_err());
        let _ = std::fs::remove_file(invalid);
    }
}
