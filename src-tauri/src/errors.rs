use crate::model::{AccessError, AccessErrorKind};

const VPN_PATTERNS: [&str; 6] = [
    "could not resolve hostname",
    "operation timed out",
    "connection timed out",
    "no route to host",
    "network is unreachable",
    "connection refused",
];

const SSH_PATTERNS: [&str; 3] = [
    "permission denied (publickey",
    "host key verification failed",
    "could not read from remote repository",
];

const NOT_FOUND_PATTERNS: [&str; 2] = [
    "repository not found",
    "does not appear to be a git repository",
];

/// Classifies a failed git network operation by its stderr.
pub fn classify(stderr: &str, timed_out: bool) -> AccessError {
    let lower = stderr.to_lowercase();
    let message = first_line(stderr);
    let is_vpn = timed_out || VPN_PATTERNS.iter().any(|p| lower.contains(p));
    let kind = if is_vpn {
        AccessErrorKind::Vpn
    } else if NOT_FOUND_PATTERNS.iter().any(|p| lower.contains(p)) {
        AccessErrorKind::Other
    } else if SSH_PATTERNS.iter().any(|p| lower.contains(p)) {
        AccessErrorKind::SshKey
    } else {
        AccessErrorKind::Other
    };
    let message = match message {
        Some(line) => line,
        None if timed_out => "timeout".to_string(),
        None => String::new(),
    };
    AccessError {
        kind,
        message,
        host: None,
    }
}

fn first_line(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_failure_is_vpn() {
        let e = classify(
            "ssh: Could not resolve hostname git.example.com: nodename nor servname provided, or not known\nfatal: Could not read from remote repository.",
            false,
        );
        assert_eq!(e.kind, AccessErrorKind::Vpn);
        // The caller knows the remote; classify never guesses the host.
        assert_eq!(e.host, None);
        assert!(e.message.starts_with("ssh: Could not resolve hostname"));
    }

    #[test]
    fn timeouts_and_unreachable_are_vpn() {
        for s in [
            "ssh: connect to host x port 22: Operation timed out",
            "ssh: connect to host x port 22: Connection timed out",
            "ssh: connect to host x port 22: No route to host",
            "ssh: connect to host x port 22: Network is unreachable",
            "ssh: connect to host x port 22: Connection refused\nfatal: Could not read from remote repository.",
        ] {
            assert_eq!(classify(s, false).kind, AccessErrorKind::Vpn, "{s}");
        }
    }

    #[test]
    fn timed_out_flag_is_vpn() {
        let e = classify("", true);
        assert_eq!(e.kind, AccessErrorKind::Vpn);
        assert_eq!(e.message, "timeout");
    }

    #[test]
    fn publickey_is_ssh_key() {
        let e = classify(
            "git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository.",
            false,
        );
        assert_eq!(e.kind, AccessErrorKind::SshKey);
        assert_eq!(e.message, "git@github.com: Permission denied (publickey).");
    }

    #[test]
    fn host_key_failure_is_ssh_key() {
        let e = classify(
            "Host key verification failed.\nfatal: Could not read from remote repository.",
            false,
        );
        assert_eq!(e.kind, AccessErrorKind::SshKey);
    }

    #[test]
    fn missing_repository_is_other_not_ssh_key() {
        for s in [
            "ERROR: Repository not found.\nfatal: Could not read from remote repository.\n\nPlease make sure you have the correct access rights\nand the repository exists.",
            "fatal: '/nonexistent/repo.git' does not appear to be a git repository\nfatal: Could not read from remote repository.",
            "remote: Repository not found.\nfatal: repository 'https://github.com/x/y.git/' not found",
        ] {
            assert_eq!(classify(s, false).kind, AccessErrorKind::Other, "{s}");
        }
    }

    #[test]
    fn unknown_error_is_other() {
        let e = classify("\nfatal: something odd happened\n", false);
        assert_eq!(e.kind, AccessErrorKind::Other);
        assert_eq!(e.message, "fatal: something odd happened");
    }
}
