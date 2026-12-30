//! Made-up values for generated test screenshots. Nothing here belongs to
//! anyone: email domains are reserved for examples (RFC 2606), IP addresses
//! come from documentation and private ranges, phone numbers from ranges set
//! aside for fiction, card numbers are payment providers' published test
//! numbers, and keys are random characters in each provider's format.

const UPPER_BASE32: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const ALNUM: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const BASE64: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const LOWER_DIGITS: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
const UPPER_DIGITS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const DIGITS: &str = "0123456789";
const HEX: &str = "0123456789abcdef";
const PASSWORD: &str = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!#$%*+-_";

const FIRST_NAMES: &[&str] = &[
    "Dana", "Priya", "Tomás", "Aiko", "Kwame", "Lena", "Mateo", "Noor", "Oskar", "Yara", "Ravi",
    "Sofia", "Hiroshi", "Amara", "Jonas", "Leila", "Marcus", "Ingrid", "Chen", "Fatima", "Diego",
    "Elif", "Samuel", "Zara", "Bilal", "Hana", "Ivan", "Grace", "Omar", "Mei",
];
const LAST_NAMES: &[&str] = &[
    "Fields",
    "Shah",
    "Walsh",
    "Tanaka",
    "Mensah",
    "Novak",
    "Rossi",
    "Haddad",
    "Lindqvist",
    "Larsson",
    "Iyer",
    "Moreau",
    "Okafor",
    "Brennan",
    "Kowalski",
    "Nakamura",
    "Petrov",
    "Duarte",
    "Abebe",
    "Fischer",
    "Quinn",
    "Sato",
    "Varga",
    "Yilmaz",
    "Costa",
    "Hughes",
    "Malik",
    "Andersen",
    "Kim",
    "Ortiz",
];
const WORDS: &[&str] = &[
    "brightmoor",
    "quartz",
    "verdant",
    "kepler",
    "harbor",
    "juniper",
    "cobalt",
    "granite",
    "plumeria",
    "riverstone",
    "saffron",
    "tidewater",
    "lumen",
    "aster",
    "copperleaf",
    "halcyon",
    "ironbark",
    "meridian",
    "bluefin",
    "larkspur",
];
const BUSINESSES: &[&str] = &[
    "Analytics",
    "Energy",
    "Foods",
    "Labs",
    "Logistics",
    "Health",
    "Robotics",
    "Insurance",
    "Realty",
    "Bio",
    "Systems",
    "Media",
    "Freight",
    "Capital",
    "Studios",
];
const PROJECTS: &[&str] = &[
    "billing-api",
    "web",
    "dashboard",
    "payments",
    "checkout",
    "infra",
    "mobile-backend",
    "data-pipeline",
    "auth-service",
    "website",
];
/// Payment providers' published test card numbers (all pass the Luhn check).
const TEST_CARDS: &[&str] = &[
    "4242424242424242",
    "4111111111111111",
    "4012888888881881",
    "5555555555554444",
    "5105105105105100",
    "2223003122003222",
    "5200828282828210",
    "378282246310005",
    "371449635398431",
    "6011111111111117",
    "3530111333300000",
];
const KNOWN_PASSWORDS: &[&str] = &[
    "Tr0ub4dor&3",
    "Winter2026!",
    "hunter2-prod",
    "P@ssw0rd-Staging",
    "correct-horse-battery-9",
    "Qw3rty!2026",
    "S3cure#Admin",
    "Summer-Breeze-41",
    "letmein_2026",
    "Dr4gon$Fly",
];

/// An API key or token and the variable it usually lives in.
pub struct Key {
    pub name: &'static str,
    pub value: String,
    /// Whether the value gives itself away (a known prefix or shape). If
    /// not, only the variable name next to it says it's a secret.
    pub known_format: bool,
}

/// The lines of a PEM private key file.
pub struct PrivateKey {
    /// What the BEGIN and END lines name, like `RSA PRIVATE KEY`.
    pub kind: &'static str,
    pub body: Vec<String>,
}

/// A seeded source of fake values: the same seed always gives the same values.
pub struct Fake {
    state: u64,
}

impl Fake {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x2545_F491_4F6C_DD1D,
        }
    }

    /// SplitMix64.
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from `0` to `n - 1`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    /// A number from `low` to `high`, both included.
    pub fn between(&mut self, low: usize, high: usize) -> usize {
        low + self.below(high - low + 1)
    }

    pub fn chance(&mut self, p: f64) -> bool {
        ((self.next() >> 11) as f64 / (1u64 << 53) as f64) < p
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }

    fn chars(&mut self, alphabet: &str, len: usize) -> String {
        let alphabet: Vec<char> = alphabet.chars().collect();
        (0..len)
            .map(|_| alphabet[self.below(alphabet.len())])
            .collect()
    }

    pub fn hex(&mut self, len: usize) -> String {
        self.chars(HEX, len)
    }

    pub fn digits(&mut self, len: usize) -> String {
        self.chars(DIGITS, len)
    }

    // People, places and projects

    pub fn first_name(&mut self) -> &'static str {
        self.pick(FIRST_NAMES)
    }

    pub fn person(&mut self) -> String {
        format!("{} {}", self.first_name(), self.pick(LAST_NAMES))
    }

    pub fn company(&mut self) -> String {
        let word = self.word();
        let business = self.pick(BUSINESSES);
        format!("{}{} {business}", word[..1].to_uppercase(), &word[1..])
    }

    /// A domain under a name reserved for examples.
    pub fn domain(&mut self) -> String {
        let word = self.word();
        match self.below(5) {
            0 => format!("{word}.example.com"),
            1 => format!(
                "{word}-{}.example.net",
                self.pick(BUSINESSES).to_lowercase()
            ),
            2 => format!("{word}.example.org"),
            3 => format!("{word}.test"),
            _ => "example.com".to_string(),
        }
    }

    /// A lowercase user name, as in a home folder.
    pub fn username(&mut self) -> String {
        ascii(self.first_name())
    }

    pub fn hostname(&mut self) -> String {
        let kind = self.pick(&["DESKTOP", "DESKTOP", "LAPTOP"]);
        format!("{kind}-{}", self.chars(UPPER_DIGITS, 7))
    }

    pub fn project(&mut self) -> &'static str {
        self.pick(PROJECTS)
    }

    pub fn word(&mut self) -> &'static str {
        self.pick(WORDS)
    }

    // What v0.1 must find

    pub fn email(&mut self) -> String {
        let name = self.person();
        self.email_for(&name)
    }

    /// An address for this person, in one of the usual shapes.
    pub fn email_for(&mut self, name: &str) -> String {
        let mut parts = name.split_whitespace().map(ascii);
        let first = parts.next().unwrap_or_default();
        let last = parts.next().unwrap_or_default();
        let local = match self.below(7) {
            0 | 1 => format!("{first}.{last}"),
            2 => first.clone(),
            3 => format!("{}{last}", &first[..1]),
            4 => format!("{first}_{last}"),
            5 => format!("{first}.{last}{}", self.between(1, 99)),
            _ => self
                .pick(&[
                    "billing", "admin", "support", "ops", "security", "devops", "accounts",
                ])
                .to_string(),
        };
        format!("{local}@{}", self.domain())
    }

    /// A phone number from a range kept for fiction: 555-0100 to 555-0199 in
    /// North America, 020 7946 0xxx and 07700 900xxx in the UK.
    pub fn phone(&mut self) -> String {
        let area = self.pick(&[
            "212", "415", "312", "206", "617", "303", "512", "646", "202",
        ]);
        let line = self.between(100, 199);
        match self.below(7) {
            0 | 1 => format!("({area}) 555-0{line}"),
            2 => format!("{area}-555-0{line}"),
            3 => format!("+1 {area} 555 0{line}"),
            4 => format!("+1-{area}-555-0{line}"),
            5 => format!("+44 20 7946 0{:03}", self.below(1000)),
            _ => format!("07700 900{:03}", self.below(1000)),
        }
    }

    /// A payment test card number, grouped the way people write them.
    pub fn card(&mut self) -> String {
        let digits = if self.chance(0.5) {
            self.pick(TEST_CARDS).to_string()
        } else {
            // Stripe's test range: 4000 0000 0000 xxxx.
            let body = format!("400000000000{:03}", self.below(1000));
            let check = luhn_check_digit(&body);
            format!("{body}{check}")
        };
        let separator = self.pick(&[" ", " ", "-", ""]);
        group_card(&digits, separator)
    }

    pub fn expiry(&mut self) -> String {
        format!("{:02}/{}", self.between(1, 12), self.between(27, 31))
    }

    /// An address from the ranges set aside for documentation.
    pub fn public_ip(&mut self) -> String {
        let prefix = self.pick(&["192.0.2", "198.51.100", "203.0.113"]);
        format!("{prefix}.{}", self.between(1, 254))
    }

    /// An address from the ranges used inside home and office networks.
    pub fn private_ip(&mut self) -> String {
        match self.below(3) {
            0 => format!(
                "10.{}.{}.{}",
                self.below(256),
                self.below(256),
                self.between(2, 254)
            ),
            1 => format!(
                "172.{}.{}.{}",
                self.between(16, 31),
                self.below(256),
                self.between(2, 254)
            ),
            _ => format!("192.168.{}.{}", self.below(256), self.between(2, 254)),
        }
    }

    pub fn ip(&mut self) -> String {
        if self.chance(0.5) {
            self.public_ip()
        } else {
            self.private_ip()
        }
    }

    pub fn aws_key_id(&mut self) -> String {
        format!("AKIA{}", self.chars(UPPER_BASE32, 16))
    }

    pub fn aws_secret(&mut self) -> String {
        self.chars(BASE64, 40)
    }

    pub fn github_token(&mut self) -> String {
        format!("ghp_{}", self.chars(ALNUM, 36))
    }

    pub fn stripe_key(&mut self) -> String {
        let kind = self.pick(&["sk_live", "sk_live", "rk_live", "sk_test"]);
        let len = self.between(24, 40);
        format!("{kind}_{}", self.chars(ALNUM, len))
    }

    pub fn stripe_webhook_secret(&mut self) -> String {
        format!("whsec_{}", self.chars(ALNUM, 32))
    }

    /// Any of the keys v0.1 knows, with its usual variable name.
    pub fn api_key(&mut self) -> Key {
        let (name, value, known_format) = match self.below(13) {
            0 => ("AWS_ACCESS_KEY_ID", self.aws_key_id(), true),
            1 => ("AWS_SECRET_ACCESS_KEY", self.aws_secret(), false),
            2 => ("GITHUB_TOKEN", self.github_token(), true),
            3 => (
                "GITLAB_TOKEN",
                format!("glpat-{}", self.chars(URL_SAFE, 20)),
                true,
            ),
            4 => ("STRIPE_SECRET_KEY", self.stripe_key(), true),
            5 => (
                "SLACK_BOT_TOKEN",
                format!(
                    "xoxb-{}-{}-{}",
                    self.chars(DIGITS, 12),
                    self.chars(DIGITS, 13),
                    self.chars(ALNUM, 24)
                ),
                true,
            ),
            6 => (
                "SLACK_WEBHOOK_URL",
                format!(
                    "https://hooks.slack.com/services/T{}/B{}/{}",
                    self.chars(UPPER_DIGITS, 9),
                    self.chars(UPPER_DIGITS, 9),
                    self.chars(ALNUM, 24)
                ),
                true,
            ),
            7 => {
                let len = self.between(40, 56);
                (
                    "PROJECT_API_KEY",
                    format!("sk-proj-{}", self.chars(URL_SAFE, len)),
                    true,
                )
            }
            8 => (
                "GOOGLE_API_KEY",
                format!("AIza{}", self.chars(URL_SAFE, 35)),
                true,
            ),
            9 => (
                "SENDGRID_API_KEY",
                format!(
                    "SG.{}.{}",
                    self.chars(URL_SAFE, 22),
                    self.chars(URL_SAFE, 43)
                ),
                true,
            ),
            10 => ("NPM_TOKEN", format!("npm_{}", self.chars(ALNUM, 36)), true),
            11 => ("TWILIO_AUTH_TOKEN", self.chars(HEX, 32), false),
            _ => (
                "SHOPIFY_ACCESS_TOKEN",
                format!("shpat_{}", self.chars(HEX, 32)),
                true,
            ),
        };
        Key {
            name,
            value,
            known_format,
        }
    }

    /// A JSON web token with a short payload.
    pub fn jwt(&mut self) -> String {
        let header = base64_url(br#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = format!(r#"{{"sub":"{}"}}"#, self.chars(UPPER_DIGITS, 8));
        format!(
            "{header}.{}.{}",
            base64_url(payload.as_bytes()),
            self.chars(URL_SAFE, 43)
        )
    }

    pub fn private_key(&mut self) -> PrivateKey {
        let (kind, start, width, lines) = match self.below(4) {
            0 => (
                "RSA PRIVATE KEY",
                "MIIEowIBAAKCAQEA",
                64,
                self.between(10, 26),
            ),
            1 => (
                "PRIVATE KEY",
                "MIIEvQIBADANBgkqhkiG9w0BAQEFAASC",
                64,
                self.between(10, 26),
            ),
            2 => (
                "OPENSSH PRIVATE KEY",
                "b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQ",
                70,
                self.between(5, 7),
            ),
            _ => ("EC PRIVATE KEY", "MHcCAQEEI", 64, 3),
        };
        let mut body: Vec<String> = (0..lines).map(|_| self.chars(BASE64, width)).collect();
        body[0] = format!("{start}{}", &body[0][start.len()..]);
        let last = self.between(8, width - 4);
        body[lines - 1] = format!("{}=", &body[lines - 1][..last]);
        PrivateKey { kind, body }
    }

    pub fn password(&mut self) -> String {
        match self.below(3) {
            0 => self.pick(KNOWN_PASSWORDS).to_string(),
            1 => format!(
                "{}{}{}{}",
                self.pick(&["Blue", "Swift", "Lucky", "Rapid", "Silver", "Mighty"]),
                self.pick(&["Falcon", "River", "Tiger", "Comet", "Maple", "Otter"]),
                self.between(10, 9999),
                self.pick(&["!", "#", "$", "*", ""])
            ),
            _ => {
                let len = self.between(12, 20);
                self.chars(PASSWORD, len)
            }
        }
    }

    /// A password safe to put inside a URL.
    fn url_password(&mut self) -> String {
        let len = self.between(10, 18);
        self.chars(ALNUM, len)
    }

    fn db_host(&mut self) -> String {
        if self.chance(0.4) {
            self.private_ip()
        } else {
            format!("db.{}", self.domain())
        }
    }

    pub fn postgres_url(&mut self) -> String {
        let user = self.pick(&["admin", "app", "postgres", "billing_svc", "deploy"]);
        let password = self.url_password();
        let host = self.db_host();
        let database = self.pick(&["billing", "app", "prod", "analytics", "users"]);
        if self.chance(0.5) {
            format!("postgres://{user}:{password}@{host}:5432/{database}")
        } else {
            format!("postgresql://{user}:{password}@{host}/{database}?sslmode=require")
        }
    }

    /// A database connection string that includes its password.
    pub fn db_url(&mut self) -> String {
        let user = self.pick(&["admin", "app", "root", "billing_svc", "deploy"]);
        let password = self.url_password();
        let database = self.pick(&["billing", "app", "prod", "analytics", "users"]);
        match self.below(5) {
            0 | 1 => self.postgres_url(),
            2 => format!(
                "mysql://{user}:{password}@{}:3306/{database}",
                self.db_host()
            ),
            3 => format!(
                "mongodb+srv://{user}:{password}@cluster0.{}.mongodb.net/{database}",
                self.chars(LOWER_DIGITS, 5)
            ),
            _ => format!("redis://default:{password}@{}:6379/0", self.db_host()),
        }
    }

    /// A .NET-style connection string with its password.
    pub fn connection_string(&mut self) -> String {
        let host = self.db_host();
        let database = self.pick(&["Billing", "Orders", "Crm", "Inventory"]);
        let user = self.pick(&["sa", "app_user", "svc_billing"]);
        let password = self.url_password();
        format!("Server={host};Database={database};User Id={user};Password={password};")
    }

    /// A random secret with no known format, as apps make their own.
    pub fn env_secret(&mut self) -> String {
        if self.chance(0.5) {
            self.chars(HEX, 64)
        } else {
            self.chars(URL_SAFE, 43)
        }
    }

    // Look-alikes that must NOT be flagged

    /// Four numbers with dots, like an IP address.
    pub fn version(&mut self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.between(1, 9),
            self.below(20),
            self.below(30),
            self.below(300)
        )
    }

    pub fn uuid(&mut self) -> String {
        format!(
            "{}-{}-4{}-{}{}-{}",
            self.chars(HEX, 8),
            self.chars(HEX, 4),
            self.chars(HEX, 3),
            self.pick(&["8", "9", "a", "b"]),
            self.chars(HEX, 3),
            self.chars(HEX, 12)
        )
    }

    pub fn commit(&mut self) -> String {
        self.chars(HEX, 40)
    }

    pub fn short_commit(&mut self) -> String {
        self.chars(HEX, 7)
    }

    pub fn publishable_key(&mut self) -> String {
        format!("pk_live_{}", self.chars(ALNUM, 24))
    }

    /// A card number with all but the last four digits hidden.
    pub fn masked_card(&mut self) -> String {
        let last4 = self.chars(DIGITS, 4);
        match self.below(3) {
            0 => format!("•••• {last4}"),
            1 => format!("**** **** **** {last4}"),
            _ => format!("ending in {last4}"),
        }
    }

    /// A key with all but its prefix and last four characters hidden.
    pub fn masked_key(&mut self) -> String {
        let prefix = self.pick(&["sk_live_", "rk_live_", "sk_test_"]);
        let dots = if self.chance(0.5) {
            "••••••••"
        } else {
            "..."
        };
        format!("{prefix}{dots}{}", self.chars(ALNUM, 4))
    }

    /// Twelve digits in groups, like a card number but not one.
    pub fn order_number(&mut self) -> String {
        format!(
            "{}-{}-{}",
            self.chars(DIGITS, 4),
            self.chars(DIGITS, 4),
            self.chars(DIGITS, 4)
        )
    }

    pub fn clock(&mut self) -> String {
        let hour = self.between(1, 12);
        let ampm = self.pick(&["AM", "PM"]);
        format!("{hour}:{:02} {ampm}", self.below(60))
    }

    pub fn date(&mut self) -> String {
        format!("2026-{:02}-{:02}", self.between(1, 12), self.between(1, 28))
    }

    pub fn timestamp(&mut self) -> String {
        format!(
            "{}T{:02}:{:02}:{:02}.{:03}Z",
            self.date(),
            self.below(24),
            self.below(60),
            self.below(60),
            self.below(1000)
        )
    }

    pub fn money(&mut self) -> String {
        format!("${}.{:02}", self.between(9, 480), self.below(100))
    }
}

/// The first letters of the first two words.
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect()
}

/// The name in lowercase without accents, for addresses and folders.
fn ascii(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'á' | 'à' | 'å' | 'ä' => 'a',
            'é' | 'è' => 'e',
            'í' => 'i',
            'ó' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect::<String>()
        .to_lowercase()
}

pub fn luhn_check_digit(body: &str) -> u32 {
    let sum: u32 = body
        .chars()
        .rev()
        .filter_map(|c| c.to_digit(10))
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 0 {
                let doubled = d * 2;
                if doubled > 9 { doubled - 9 } else { doubled }
            } else {
                d
            }
        })
        .sum();
    (10 - sum % 10) % 10
}

/// Groups a card number the way it's printed: 4-6-5 for 15 digits, fours otherwise.
fn group_card(digits: &str, separator: &str) -> String {
    let sizes: &[usize] = if digits.len() == 15 {
        &[4, 6, 5]
    } else {
        &[4, 4, 4, 4]
    };
    let mut groups = Vec::new();
    let mut start = 0;
    for &size in sizes {
        groups.push(&digits[start..start + size]);
        start += size;
    }
    groups.join(separator)
}

fn base64_url(bytes: &[u8]) -> String {
    let alphabet = URL_SAFE.as_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(alphabet[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luhn_valid(number: &str) -> bool {
        let digits: String = number.chars().filter(char::is_ascii_digit).collect();
        let (body, check) = digits.split_at(digits.len() - 1);
        luhn_check_digit(body).to_string() == check
    }

    #[test]
    fn test_cards_pass_luhn() {
        for card in TEST_CARDS {
            assert!(luhn_valid(card), "{card}");
        }
        let mut fake = Fake::new(7);
        for _ in 0..50 {
            let card = fake.card();
            assert!(luhn_valid(&card), "{card}");
        }
    }

    #[test]
    fn same_seed_same_values() {
        let (mut a, mut b) = (Fake::new(3), Fake::new(3));
        assert_eq!(a.email(), b.email());
        assert_eq!(a.api_key().value, b.api_key().value);
        assert_ne!(Fake::new(3).jwt(), Fake::new(4).jwt());
    }

    #[test]
    fn emails_use_reserved_domains() {
        let mut fake = Fake::new(11);
        for _ in 0..100 {
            let email = fake.email();
            let domain = email.split('@').nth(1).unwrap();
            assert!(
                domain.ends_with("example.com")
                    || domain.ends_with("example.net")
                    || domain.ends_with("example.org")
                    || domain.ends_with(".test"),
                "{email}"
            );
        }
    }

    #[test]
    fn base64_url_matches_known_jwt_header() {
        assert_eq!(
            base64_url(br#"{"alg":"HS256","typ":"JWT"}"#),
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9"
        );
    }

    #[test]
    fn cards_are_grouped_like_print() {
        assert_eq!(group_card("378282246310005", " "), "3782 822463 10005");
        assert_eq!(group_card("4242424242424242", "-"), "4242-4242-4242-4242");
    }

    #[test]
    fn private_keys_keep_their_shape() {
        let mut fake = Fake::new(5);
        for _ in 0..20 {
            let key = fake.private_key();
            assert!(key.body.last().unwrap().ends_with('='));
            assert!(key.body.iter().all(|line| line.len() <= 70));
        }
    }
}
