//! The GitHub token lives in the macOS Keychain, never in settings.json.
//! Goes through `/usr/bin/security`: an ad hoc signed app would get a Keychain
//! prompt after every rebuild if it owned the item itself.

use std::process::Stdio;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const SECURITY: &str = "/usr/bin/security";
const SERVICE: &str = "com.piecioshka.git-events-monitor.github";
const ACCOUNT: &str = "token";
const MAX_TOKEN_LENGTH: usize = 255;

/// GitHub tokens are alphanumeric plus `_`; anything else could also break out
/// of the `security` and `curl` command lines built from the token.
pub fn is_valid_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= MAX_TOKEN_LENGTH
        && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

async fn read_from(service: &str) -> Option<String> {
    let output = Command::new(SECURITY)
        .args(["find-generic-password", "-s", service, "-a", ACCOUNT, "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let token = String::from_utf8_lossy(&output.stdout).trim().to_string();
    is_valid_token(&token).then_some(token)
}

/// The token goes over stdin, so it never shows up in the process list.
async fn store_in(service: &str, token: &str) -> Result<(), String> {
    let mut child = Command::new(SECURITY)
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| e.to_string())?;
    let line = format!("add-generic-password -U -s {service} -a {ACCOUNT} -w {token}\n");
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }
    child.wait().await.map_err(|e| e.to_string())?;
    // `security -i` exits with 0 even when the command inside it failed.
    if read_from(service).await.as_deref() == Some(token) {
        Ok(())
    } else {
        Err("could not save the token in the Keychain".into())
    }
}

async fn delete_from(service: &str) {
    let _ = Command::new(SECURITY)
        .args(["delete-generic-password", "-s", service, "-a", ACCOUNT])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

pub async fn read_token() -> Option<String> {
    read_from(SERVICE).await
}

pub async fn store_token(token: &str) -> Result<(), String> {
    store_in(SERVICE, token).await
}

pub async fn delete_token() {
    delete_from(SERVICE).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_format_is_checked() {
        assert!(is_valid_token("ghp_abc123"));
        assert!(is_valid_token("github_pat_11AA_bb"));
        assert!(!is_valid_token(""));
        assert!(!is_valid_token("abc def"));
        assert!(!is_valid_token("abc\"\nheader = \"X: y"));
        assert!(!is_valid_token(&"a".repeat(MAX_TOKEN_LENGTH + 1)));
    }

    /// Touches the real login Keychain, so it runs only on request.
    #[tokio::test]
    #[ignore]
    async fn token_round_trip_in_the_keychain() {
        let service = "com.piecioshka.git-events-monitor.test";
        delete_from(service).await;
        assert_eq!(read_from(service).await, None);
        store_in(service, "fake_token_1").await.unwrap();
        store_in(service, "fake_token_2").await.unwrap();
        assert_eq!(read_from(service).await.as_deref(), Some("fake_token_2"));
        delete_from(service).await;
        assert_eq!(read_from(service).await, None);
    }
}
