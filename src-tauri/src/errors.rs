use crate::model::{AccessError, AccessErrorKind};

const VPN_PATTERNS: [&str; 5] = [
    "could not resolve hostname",
    "operation timed out",
    "connection timed out",
    "no route to host",
    "network is unreachable",
];

const VPN_PATTERN_REFUSED: &str = "connection refused";

const SSH_PATTERNS: [&str; 3] = [
    "permission denied (publickey",
    "host key verification failed",
    "could not read from remote repository",
];

/// Classifies a failed git network operation by its stderr.
pub fn classify(stderr: &str, timed_out: bool) -> AccessError {
    let lower = stderr.to_lowercase();
    let message = first_line(stderr);
    let is_vpn = timed_out
        || VPN_PATTERNS.iter().any(|p| lower.contains(p))
        || lower.contains(VPN_PATTERN_REFUSED);
    let kind = if is_vpn {
        AccessErrorKind::Vpn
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
    AccessError { kind, message }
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
    fn unknown_error_is_other() {
        let e = classify("\nfatal: something odd happened\n", false);
        assert_eq!(e.kind, AccessErrorKind::Other);
        assert_eq!(e.message, "fatal: something odd happened");
    }
}
