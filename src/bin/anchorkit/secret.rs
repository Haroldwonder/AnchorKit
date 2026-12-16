//! Signing secret key resolution.
//!
//! The first source set wins:
//!
//! 1. the global `--secret-file <PATH>` flag
//! 2. the global `--secret-keyring` flag (OS keyring)
//! 3. the `STELLAR_SECRET_KEY`, `SOROBAN_SECRET_KEY` or
//!    `ANCHORKIT_SECRET_KEY` env vars, in that order
//!
//! There is deliberately no `--secret-key` flag: command-line arguments are
//! visible in shell history and process lists.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const ENV_VARS: &[&str] = &["STELLAR_SECRET_KEY", "SOROBAN_SECRET_KEY", "ANCHORKIT_SECRET_KEY"];
const KEYRING_SERVICE: &str = "anchorkit";
const KEYRING_USER: &str = "default";

enum Source {
    File(PathBuf),
    Keyring,
    Env,
}

static SOURCE: OnceLock<Source> = OnceLock::new();

/// Record the global secret flags. Called once from `main` after parsing.
pub fn init(file: Option<PathBuf>, keyring: bool) {
    let source = match file {
        Some(path) => Source::File(path),
        None if keyring => Source::Keyring,
        None => Source::Env,
    };
    let _ = SOURCE.set(source);
}

/// Whether the secret comes from an explicit flag rather than the environment.
pub fn is_flag_set() -> bool {
    matches!(SOURCE.get(), Some(Source::File(_) | Source::Keyring))
}

/// Resolve the signing secret key from the configured source.
pub fn resolve() -> Result<String, String> {
    match SOURCE.get() {
        Some(Source::File(path)) => from_file(path),
        Some(Source::Keyring) => from_keyring(),
        Some(Source::Env) | None => ENV_VARS
            .iter()
            .find_map(|var| std::env::var(var).ok())
            .ok_or_else(|| {
                "STELLAR_SECRET_KEY, SOROBAN_SECRET_KEY, or ANCHORKIT_SECRET_KEY not set \
                 (or pass --secret-file / --secret-keyring)"
                    .to_string()
            }),
    }
}

fn from_file(path: &Path) -> Result<String, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("Could not read secret file {}: {e}", path.display()))?;
    let secret = contents.trim();
    if secret.is_empty() {
        return Err(format!("Secret file {} is empty", path.display()));
    }
    Ok(secret.to_string())
}

fn from_keyring() -> Result<String, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .and_then(|entry| entry.get_password())
        .map_err(|e| format!("Could not read the secret key from the OS keyring: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, contents: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("anchorkit-{}-{name}", std::process::id()));
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn secret_file_is_trimmed() {
        let path = temp_file("secret", "  SSECRET\n");
        let result = from_file(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(result.unwrap(), "SSECRET");
    }

    #[test]
    fn empty_or_missing_secret_file_is_an_error() {
        let path = temp_file("empty", " \n");
        let result = from_file(&path);
        std::fs::remove_file(&path).unwrap();
        assert!(result.unwrap_err().contains("is empty"));
        assert!(from_file(&path).unwrap_err().contains("Could not read secret file"));
    }
}
