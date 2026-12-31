//! The formats of keys and tokens that `keys` knows: what each starts with,
//! and what the rest is made of, as the services or public secret scanners
//! describe them. What isn't secret by itself, such as a publishable key
//! (`pk_live_`) or an account's id (`AC...`), is left out.

use super::keys::WEB_TOKEN;

/// How many characters the keys have after the prefix that always have the
/// same number, to tell whether one goes on in the next row.
pub(super) const LENGTHS: &[(&str, usize)] = &[
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 35),
    ("GOCSPX-", 28),
    ("dop_v1_", 64),
    ("doo_v1_", 64),
    ("dor_v1_", 64),
    ("sbp_", 40),
    ("ghp_", 36),
    ("gho_", 36),
    ("ghu_", 36),
    ("ghr_", 36),
    ("github_pat_", 82),
    ("npm_", 36),
    ("shpat_", 32),
    ("shpss_", 32),
    ("shpca_", 32),
    ("shppa_", 32),
    ("SG.", 66),
    ("lin_api_", 40),
    ("hf_", 34),
];

pub(super) struct Format {
    pub rule: &'static str,
    /// Any of these starts the key, matched loosely (see `keys::prefix_end`).
    pub prefixes: &'static [&'static str],
    /// Characters of the rest of the key, besides letters and digits.
    pub extra: &'static str,
    /// Fewest and most characters after the prefix. The fewest is a few
    /// under the usual length, so a dropped character doesn't hide a key.
    pub min: usize,
    pub max: usize,
}

const ANY: usize = usize::MAX;

const fn format(
    rule: &'static str,
    prefixes: &'static [&'static str],
    extra: &'static str,
    min: usize,
    max: usize,
) -> Format {
    Format {
        rule,
        prefixes,
        extra,
        min,
        max,
    }
}

/// The first that matches wins.
#[rustfmt::skip]
pub(super) const FORMATS: &[Format] = &[
    // Clouds and hosting
    format("aws-access-key", &["AKIA", "ASIA"], "", 14, 20),
    // `AKIA...` in base64, as Kubernetes shows secrets
    format("aws-access-key", &["QUtJQ"], "=", 21, 24),
    // The start of every session token, `!` and `origin` in base64
    format("aws-session-token", &["IQoJb3JpZ2lu"], "+/=", 40, ANY),
    format("aws-api-key", &["ABSK"], "+/=", 90, ANY),
    format("google-api-key", &["AIza"], "_-", 30, ANY),
    format("google-oauth", &["GOCSPX-"], "_-", 24, ANY),
    format("google-oauth", &["ya29."], "_-.", 40, ANY),
    format("google-oauth", &["1//0"], "_-", 50, ANY),
    format("digitalocean-token", &["dop_v1_", "doo_v1_", "dor_v1_"], "", 56, ANY),
    format("heroku-key", &["HRKU-"], "_-", 34, ANY),
    format("fly-token", &["fo1_", "fm1r_", "fm1a_", "fm2_"], "_+/=", 36, ANY),
    format("netlify-token", &["nfp_"], "", 32, ANY),
    format("supabase-key", &["sbp_"], "", 36, ANY),
    format("supabase-key", &["sb_secret_"], "_-", 28, ANY),
    format("planetscale-token", &["pscale_tkn_", "pscale_oauth_", "pscale_pw_"], "_=.-", 28, ANY),
    format("databricks-token", &["dapi"], "", 28, 36),
    format("tailscale-key", &["tskey-"], "-", 20, ANY),
    format("openshift-token", &["sha256~"], "_-", 38, ANY),

    // Code, builds and packages
    format("github-token", &["github_pat_"], "_", 60, ANY),
    format("github-token", &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"], "", 30, ANY),
    format("gitlab-token", &[
        "glpat-", "gldt-", "glft-", "glffct-", "glrt-", "glsoat-", "glimt-", "glagent-", "gloas-",
        "glptt-", "glcbt-",
    ], "_-.", 16, ANY),
    format("atlassian-token", &["ATATT3", "ATCTT3"], "_-=", 40, ANY),
    format("atlassian-token", &["ATBB"], "", 28, 44),
    format("npm-token", &["npm_"], "", 30, 44),
    format("pypi-token", &["pypi-AgE"], "_-", 50, ANY),
    format("rubygems-key", &["rubygems_"], "", 40, ANY),
    format("crates-io-token", &["cio"], "", 30, 34),
    format("nuget-key", &["oy2"], "", 41, 45),
    format("docker-token", &["dckr_pat_", "dckr_oat_"], "_-", 24, ANY),
    format("jfrog-token", &["AKCp"], "", 60, ANY),
    format("circleci-token", &["CCIPAT_", "CCIPRJ_"], "_", 36, ANY),
    format("buildkite-token", &["bkua_"], "", 36, ANY),
    format("sonar-token", &["squ_", "sqp_", "sqa_"], "", 36, ANY),
    format("sourcegraph-token", &["sgp_"], "_", 36, ANY),
    format("pulumi-token", &["pul-"], "", 36, 44),

    // Keeping secrets
    format("vault-token", &["hvs.", "hvb.", "hvr."], "_-", 20, ANY),
    format("doppler-token", &["dp.pt.", "dp.st.", "dp.ct.", "dp.sa."], "_-.", 36, ANY),
    format("1password-key", &["A3-"], "-", 30, 40),
    format("1password-key", &["ops_eyJ"], "_-", 50, ANY),
    format("age-key", &["AGE-SECRET-KEY-1"], "", 50, 62),

    // Payments and shops
    format("stripe-key", &[
        "sk_live_", "sk_test_", "sk_prod_", "rk_live_", "rk_test_", "rk_prod_", "whsec_",
    ], "", 16, ANY),
    format("square-token", &["sq0atp-", "sq0csp-"], "_-", 20, ANY),
    format("shopify-token", &["shpat_", "shpss_", "shpca_", "shppa_"], "", 28, ANY),

    // Messages and mail
    format("slack-token", &["xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-", "xoxe-", "xapp-"], "-", 10, ANY),
    format("slack-webhook", &[
        "https://hooks.slack.com/services/", "hooks.slack.com/services/",
        "https://hooks.slack.com/workflows/", "hooks.slack.com/workflows/",
        "https://hooks.slack.com/triggers/", "hooks.slack.com/triggers/",
    ], "/", 20, ANY),
    format("discord-webhook", &[
        "https://discord.com/api/webhooks/", "discord.com/api/webhooks/",
        "https://discordapp.com/api/webhooks/", "discordapp.com/api/webhooks/",
    ], "/_-", 60, ANY),
    format("teams-webhook", &["webhook.office.com/webhookb2/"], "/-@", 60, ANY),
    format("sendgrid-key", &["SG."], "_.-", 55, ANY),
    format("brevo-key", &["xkeysib-"], "-", 60, ANY),
    format("facebook-token", &["EAA"], "", 100, ANY),

    // Dashboards, docs and tools
    format("grafana-token", &["glsa_"], "_", 36, ANY),
    format("grafana-token", &["glc_"], "+/=", 32, ANY),
    format("newrelic-key", &["NRAK-", "NRII-", "NRJS-"], "_-", 17, ANY),
    format("sentry-token", &["sntrys_", "sntryu_"], "_+/=", 56, ANY),
    format("linear-key", &["lin_api_", "lin_oauth_"], "", 34, ANY),
    format("notion-token", &["ntn_"], "", 40, ANY),
    format("notion-token", &["secret_"], "", 40, 46),
    format("figma-token", &["figd_", "figp_"], "_=-", 36, ANY),
    format("postman-key", &["PMAK-"], "-", 50, ANY),
    format("contentful-token", &["CFPAT-"], "_-", 38, ANY),
    format("dropbox-token", &["sl."], "_-.", 100, ANY),

    // Many services
    // A cookie that Node's Express signed: `s:` and the session's id
    format("session-cookie", &["s%3A"], "_-.%", 24, ANY),
    format("sk-key", &["sk-"], "_-", 20, ANY),
    format("api-token", &["hf_", "api_org_", "r8_", "aio_", "pnu_"], "", 26, ANY),
    format("api-token", &["gsk_", "xai-", "pplx-", "rdme_"], "", 40, ANY),
    format("api-token", &["lsv2_pt_", "lsv2_sk_", "pcsk_", "tfp_"], "_-", 36, ANY),
    // A JSON web token: base64 of `{"`, then the rest of its three parts
    format(WEB_TOKEN, &["eyJ"], "_.-", 27, ANY),
    // An SSH key's fingerprint, as `ssh-keygen -l` and `ssh` print it. The
    // most keeps out the 64-character hex digests of container images.
    format("ssh-fingerprint", &["SHA256:"], "+/", 38, 46),
];
