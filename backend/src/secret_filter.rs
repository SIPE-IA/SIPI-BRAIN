//! Last barrier against storing credentials in shared memory.
// shortcut: matches the common shapes only (PEM, bearer, password=, URL credentials), add a scanner if real leaks show other shapes.

pub fn looks_like_secret(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.contains("private key-----") {
        return true;
    }
    let words: Vec<&str> = lower.split_whitespace().collect();
    let bearer = words.windows(2).any(|pair| {
        pair[0].ends_with("bearer")
            && pair[1].len() >= 16
            && pair[1].chars().any(|c| c.is_ascii_digit())
    });
    let assigned = ["password=", "pwd=", "password:", "pwd:"].iter().any(|key| {
        lower
            .match_indices(key)
            .any(|(at, _)| !lower[at + key.len()..].trim_start().is_empty())
    });
    let url_credentials = words.iter().any(|word| {
        word.split_once("://").is_some_and(|(_, rest)| {
            let authority = rest.split('/').next().unwrap_or("");
            authority
                .rsplit_once('@')
                .is_some_and(|(user, _)| user.contains(':'))
        })
    });
    bearer || assigned || url_credentials
}

#[cfg(test)]
mod tests {
    use super::looks_like_secret;

    #[test]
    fn detects_credentials() {
        for text in [
            "-----BEGIN RSA PRIVATE KEY-----\nabc",
            "Authorization: Bearer abcdef0123456789abcdef",
            "use password=Sup3rSecret",
            "PWD=abc;Server=x",
            "postgres://app:s3cret@db.internal/main",
        ] {
            assert!(looks_like_secret(text), "{text}");
        }
    }

    #[test]
    fn accepts_normal_text() {
        for text in [
            "We decided to reconcile bank statements every night.",
            "The API uses bearer tokens issued by the gateway.",
            "See https://example.com/docs and write to team@example.com",
            "Users must reset their password every 90 days.",
        ] {
            assert!(!looks_like_secret(text), "{text}");
        }
    }
}
