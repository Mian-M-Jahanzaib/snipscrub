//! What the window calls the things the rules find.

/// What looks like text, but nobody could read.
pub const UNREADABLE: &str = "Unreadable text";

/// Rules whose name says too little.
const NAMES: &[(&str, &str)] = &[
    ("connection-string", "Connection string with a password"),
    ("email", "Email address"),
    ("google-oauth", "Google OAuth secret"),
    ("id-number", "ID number"),
    ("jwt", "Web token (JWT)"),
    ("one-time-code", "One-time code"),
    ("own-word", "Your own word"),
    ("session", "Session ID"),
    ("sk-key", "API key"),
    ("url-with-password", "Link with a password"),
];
/// How words are written that don't just start with a capital.
const WORDS: &[(&str, &str)] = &[
    ("1password", "1Password"),
    ("age", "age"),
    ("api", "API"),
    ("aws", "AWS"),
    ("circleci", "CircleCI"),
    ("crates", "crates"),
    ("digitalocean", "DigitalOcean"),
    ("github", "GitHub"),
    ("gitlab", "GitLab"),
    ("ip", "IP"),
    ("jfrog", "JFrog"),
    ("newrelic", "New Relic"),
    ("npm", "npm"),
    ("nuget", "NuGet"),
    ("openshift", "OpenShift"),
    ("planetscale", "PlanetScale"),
    ("pypi", "PyPI"),
    ("rubygems", "RubyGems"),
    ("sendgrid", "SendGrid"),
    ("ssh", "SSH"),
];

/// A name for what `rule` finds: `GitHub token` for `github-token`.
pub fn name(rule: &str) -> String {
    let listed = |list: &[(&str, &'static str)], word: &str| {
        let entry = list.iter().find(|(key, _)| *key == word);
        entry.map(|(_, name)| (*name).to_owned())
    };
    if let Some(name) = listed(NAMES, rule) {
        return name;
    }
    let words = rule.split('-').enumerate().map(|(i, word)| {
        listed(WORDS, word).unwrap_or_else(|| match i {
            0 => word[..1].to_uppercase() + &word[1..],
            _ => word.to_owned(),
        })
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn rules_have_names_people_know() {
        for (rule, want) in [
            ("password", "Password"),
            ("email", "Email address"),
            ("ip-address", "IP address"),
            ("aws-access-key", "AWS access key"),
            ("google-api-key", "Google API key"),
            ("github-token", "GitHub token"),
            ("slack-webhook", "Slack webhook"),
            ("npm-token", "npm token"),
        ] {
            assert_eq!(name(rule), want);
        }
    }
}
