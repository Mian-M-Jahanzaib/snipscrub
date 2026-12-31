//! The many ways people and programs write a password or a token down: in
//! commands, code, settings, SQL, messages and links. Each line is a template
//! in which `{{password}}` and other names stand for made-up values.

use super::code::{Opened, Shell, highlight};
use super::*;
use crate::fake::base64;

/// Lines with something to hide, and some to go with them that have nothing.
struct Lines {
    secret: &'static [&'static str],
    plain: &'static [&'static str],
}

/// Commands typed in a Linux shell.
const BASH: Lines = Lines {
    secret: &[
        "mysql -u root -p{{password}} {{word}}",
        "mysqldump --user={{user}} --password={{password}} {{word}} > dump.sql",
        "mysqladmin -u root password {{password}}",
        "mongosh -u {{user}} -p {{password}} {{word}}",
        "redis-cli -h {{ip}} -a {{password}} ping",
        "psql {{db-url}}",
        "curl -u {{user}}:{{password}} https://api.{{domain}}/v1/users",
        "curl --user '{{user}}:{{password}}' https://{{domain}}/api",
        "curl -H 'Authorization: Basic {{login}}' https://{{domain}}/api",
        "curl -H \"X-API-Key: {{hex}}\" https://api.{{domain}}/v1",
        "curl -d 'username={{user}}&password={{password}}' https://{{domain}}/login",
        "curl \"https://{{word}}.blob.core.windows.net/a.csv?sv=2022-11-02&sr=b&sp=r&sig={{token}}\"",
        "wget --http-user={{user}} --http-password={{password}} https://{{domain}}/a.zip",
        "echo '{{password}}' | sudo -S apt update",
        "echo \"{{user}}:{{password}}\" | sudo chpasswd",
        "echo '{{password}}' | docker login -u {{user}} --password-stdin",
        "docker login registry.{{domain}} -u {{user}} -p {{password}}",
        "docker run -d -e MYSQL_ROOT_PASSWORD={{password}} -p 3306:3306 mysql:8",
        "htpasswd -nbB {{user}} '{{password}}'",
        "htpasswd -b .htpasswd {{user}} '{{password}}'",
        "ldapsearch -x -D cn=admin -w '{{password}}' -b dc=example",
        "smbclient //{{ip}}/share -U {{user}}%{{password}}",
        "sshpass -p '{{password}}' ssh {{user}}@{{ip}}",
        "openssl rsa -in key.pem -passin pass:{{password}}",
        "gpg --batch --passphrase '{{password}}' -c notes.txt",
        "zip -P '{{password}}' files.zip notes.txt",
        "7z a -p{{password}} files.7z notes",
        "ssh-keygen -t ed25519 -N '{{password}}' -f deploy_key",
        "keytool -list -keystore app.jks -storepass '{{password}}'",
        "rabbitmqctl add_user {{user}} '{{password}}'",
        "kubectl create secret generic db --from-literal=password='{{password}}'",
        "helm upgrade db postgresql --set auth.password='{{password}}'",
        "vault kv put secret/{{word}} password='{{password}}'",
        "az login --service-principal -u {{word}} -p '{{password}}' --tenant {{uuid}}",
        "nmcli device wifi connect {{word}} password '{{password}}'",
        "sudo mount -t cifs //{{ip}}/files /mnt -o username={{user}},password={{password}}",
        "git clone https://oauth2:{{github}}@github.com/{{word}}/web.git",
        "twine upload -u {{user}} -p '{{password}}' dist/*",
        "svn checkout --username {{user}} --password '{{password}}' https://svn.{{domain}}/web",
        "argocd login argo.{{domain}} --username admin --password {{password}}",
        "terraform apply -var db_password='{{password}}'",
        "openssl enc -aes-256-cbc -pass pass:{{password}} -in notes.txt",
    ],
    plain: &[
        "docker run -d -p 8080:80 nginx:{{version}}",
        "mysql -u root -p {{word}}",
        "curl -u $USER:$TOKEN https://{{domain}}/api",
        "echo $DB_PASSWORD | sudo -S ls",
        "mkdir -p src/{{word}}",
        "git checkout {{commit}}",
        "sudo passwd {{user}}",
    ],
};

/// Commands typed in PowerShell or a Command Prompt.
const WINDOWS: Lines = Lines {
    secret: &[
        "net user {{user}} {{password}} /add",
        "net use Z: \\\\{{ip}}\\files /user:{{user}} {{password}}",
        "net use \\\\{{ip}}\\files {{password}} /user:{{user}} /persistent:yes",
        "cmdkey /add:{{word}} /user:{{user}} /pass:{{password}}",
        "schtasks /create /tn backup /tr backup.cmd /ru {{user}} /rp {{password}}",
        "psexec \\\\{{ip}} -u {{user}} -p {{password}} cmd",
        "plink -ssh -pw {{password}} {{user}}@{{ip}}",
        "reg add \"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon\" /v DefaultPassword /d {{password}}",
        "winrs -r:{{word}} -u:{{user}} -p:{{password}} ipconfig",
        "wmic /node:{{word}} /user:{{user}} /password:{{password}} os get caption",
        "sqlcmd -S {{ip}} -U sa -P \"{{password}}\" -Q \"SELECT 1\"",
        "mysql -u root -p{{password}} {{word}}",
        "curl.exe -u {{user}}:{{password}} https://{{domain}}/api",
        "7z a -p{{password}} files.7z notes",
        "docker login -u {{user}} -p {{password}}",
        "setx API_TOKEN {{token}}",
        "gh secret set DEPLOY_TOKEN --body {{token}}",
        "tool.exe --user {{user}} --password {{password}}",
    ],
    plain: &[
        "runas /user:{{user}} cmd",
        "net user {{user}} /active:yes",
        "docker run -d -p 8080:80 nginx:{{version}}",
        "git checkout {{commit}}",
    ],
};

/// Those that only PowerShell has.
const POWERSHELL: Lines = Lines {
    secret: &[
        "$password = ConvertTo-SecureString \"{{password}}\" -AsPlainText -Force",
        "$pw = ConvertTo-SecureString -String '{{password}}' -AsPlainText -Force",
        "New-LocalUser {{user}} -Password (ConvertTo-SecureString \"{{password}}\" -AsPlainText -Force)",
        "$env:DB_PASSWORD = \"{{password}}\"",
        "New-SmbMapping -RemotePath \\\\{{ip}}\\files -UserName {{user}} -Password \"{{password}}\"",
    ],
    plain: &[
        "$password = Read-Host \"Password\" -AsSecureString",
        "$cred = Get-Credential",
    ],
};

/// What people write to each other or keep in notes.
const MESSAGES: Lines = Lines {
    secret: &[
        "the password for the staging server is {{password}}",
        "Password for {{first}}: {{password}}",
        "I reset your password to {{password}}, change it after you log in",
        "Temporary password: {{password}}",
        "Password (temporary): {{password}}",
        "use {{password}} as the password for now",
        "login is {{user}} / {{password}}",
        "creds: {{user}}:{{password}}",
        "user {{user}}, pass {{password}}",
        "new wifi password → {{password}}",
        "wifi password for guests: {{password}}",
        "Your temporary password is {{password}}. It expires in 24 hours.",
        "door PIN: {{pin}}",
        "the PIN is {{pin}}",
        "the api key for the demo is {{hex}}",
        "here's the token: {{token}}",
        "reset link: https://app.{{domain}}/reset-password/{{token}}",
        "join here: https://app.{{domain}}/invite/{{token}}",
        "https://app.{{domain}}/login/callback?code={{token}}&state={{word}}",
        "https://{{word}}.s3.amazonaws.com/a.pdf?X-Amz-Expires=3600&X-Amz-Signature={{hex}}",
        "the webhook is https://hooks.{{domain}}/webhook/{{hook}}",
        "https://maps.{{domain}}/tiles?key={{hex}}&zoom=4",
    ],
    plain: &[
        "passwords have to be 12 characters or more",
        "I forgot the password for the backup again",
        "who has the password for the printer?",
        "please change your password before {{date}}",
        "the docs are at https://docs.{{domain}}/api/keys/rotate",
        "https://github.com/{{word}}/web/commit/{{commit}}",
        "ticket: https://help.{{domain}}/tickets/{{id}}",
    ],
};

/// A file made of lines that can come in any order.
struct Source {
    name: &'static str,
    folder: &'static str,
    language: &'static str,
    lines: Lines,
}

const SOURCES: &[Source] = &[
    Source {
        name: "connect.py",
        folder: "scripts",
        language: "Python",
        lines: Lines {
            secret: &[
                "conn = psycopg2.connect(host=\"db\", user=\"{{user}}\", password=\"{{password}}\")",
                "requests.get(url, auth=(\"{{user}}\", \"{{password}}\"))",
                "auth = HTTPBasicAuth(\"{{user}}\", \"{{password}}\")",
                "server.login(\"{{user}}\", \"{{password}}\")",
                "password = os.getenv(\"DB_PASSWORD\") or \"{{password}}\"",
                "password = os.environ.get(\"DB_PASSWORD\", \"{{password}}\")",
                "SECRET_KEY = \"{{token}}\"",
                "client = Client(api_key=\"{{hex}}\")",
                "ssh.connect(\"{{word}}\", username=\"{{user}}\", password=\"{{password}}\")",
                "headers = {\"Authorization\": \"Bearer {{token}}\"}",
            ],
            plain: &[
                "password = getpass.getpass(\"Password: \")",
                "assert release.version == \"{{version}}\"",
                "parser.add_argument(\"--password\", required=True)",
                "def login(user, password):\n    return check(user, hash_password(password))",
            ],
        },
    },
    Source {
        name: "main.cpp",
        folder: "src",
        language: "C++",
        lines: Lines {
            secret: &[
                "#define WIFI_PASSWORD \"{{password}}\"",
                "WiFi.begin(\"{{word}}\", \"{{password}}\");",
                "const char* password = \"{{password}}\";",
                "const char* api_token = \"{{hex}}\";",
            ],
            plain: &[
                "Serial.begin(115200);",
                "const int pin = 12;",
                "#define FIRMWARE \"{{version}}\"",
                "if (WiFi.status() != WL_CONNECTED) retry();",
            ],
        },
    },
    Source {
        name: "settings.php",
        folder: "config",
        language: "PHP",
        lines: Lines {
            secret: &[
                "$conn = mysqli_connect(\"localhost\", \"{{user}}\", \"{{password}}\", \"{{word}}\");",
                "'password' => env('DB_PASSWORD', '{{password}}'),",
                "$dbpass = '{{password}}';",
                "define('API_SECRET', '{{token}}');",
            ],
            plain: &[
                "'version' => '{{version}}',",
                "$password = $_POST['password'];",
                "'prefix' => '{{word}}_',",
            ],
        },
    },
    Source {
        name: "Database.java",
        folder: "src",
        language: "Java",
        lines: Lines {
            secret: &[
                "dataSource.setPassword(\"{{password}}\");",
                "String password = \"{{password}}\";",
                "new PasswordAuthentication(\"{{user}}\", \"{{password}}\".toCharArray())",
                "DriverManager.getConnection(url, \"{{user}}\", \"{{password}}\");",
                "    .password(\"{{password}}\")",
            ],
            plain: &[
                "String password = System.getenv(\"DB_PASSWORD\");",
                "private static final String BUILD = \"{{commit}}\";",
                "@Column(name = \"password\", nullable = false)",
            ],
        },
    },
    Source {
        name: "setup.sql",
        folder: "db",
        language: "SQL",
        lines: Lines {
            secret: &[
                "CREATE USER {{user}} WITH PASSWORD '{{password}}';",
                "CREATE USER '{{user}}'@'%' IDENTIFIED BY '{{password}}';",
                "ALTER USER {{user}} IDENTIFIED WITH caching_sha2_password BY '{{password}}';",
                "SET PASSWORD FOR '{{user}}'@'%' = '{{password}}';",
                "INSERT INTO users (name, email, password) VALUES ('{{user}}', '{{email}}', '{{password}}');",
                "CREATE LOGIN {{user}} WITH PASSWORD = '{{password}}';",
                "UPDATE users SET password = '{{password}}' WHERE id = 7;",
            ],
            plain: &[
                "CREATE TABLE users (id INT, name TEXT, password TEXT);",
                "SELECT name, password FROM users WHERE id = 7;",
                "INSERT INTO releases (name, version) VALUES ('{{word}}', '{{version}}');",
            ],
        },
    },
    Source {
        name: "web.config",
        folder: "",
        language: "XML",
        lines: Lines {
            secret: &[
                "<add key=\"SmtpPassword\" value=\"{{password}}\" />",
                "<add key=\"ApiKey\" value=\"{{hex}}\" />",
                "<property name=\"connection.password\" value=\"{{password}}\"/>",
                "<setting name=\"AccessToken\" value=\"{{token}}\" />",
                "<string name=\"api_key\">{{token}}</string>",
                "<entry key=\"db.password\">{{password}}</entry>",
                "<password>{{password}}</password>",
            ],
            plain: &[
                "<add key=\"Timeout\" value=\"30\" />",
                "<add key=\"Version\" value=\"{{version}}\" />",
                "<machine id=\"{{uuid}}\" name=\"{{word}}\" />",
            ],
        },
    },
    Source {
        name: "task.json",
        folder: "deploy",
        language: "JSON",
        lines: Lines {
            secret: &[
                "{ \"name\": \"DB_PASSWORD\", \"value\": \"{{password}}\" },",
                "{ \"name\": \"API_TOKEN\", \"value\": \"{{token}}\" },",
                "\"auth\": \"{{login}}\",",
                "\"password\": \"{{password}}\",",
                "\"clientSecret\": \"{{token}}\",",
            ],
            plain: &[
                "{ \"name\": \"NODE_ENV\", \"value\": \"production\" },",
                "{ \"name\": \"APP_VERSION\", \"value\": \"{{version}}\" },",
                "{ \"name\": \"BUILD\", \"value\": \"{{commit}}\" },",
                "\"requestId\": \"{{uuid}}\",",
            ],
        },
    },
    Source {
        name: "deployment.yaml",
        folder: "k8s",
        language: "YAML",
        lines: Lines {
            secret: &[
                "- name: DB_PASSWORD\n  value: {{password}}",
                "- name: API_TOKEN\n  value: \"{{token}}\"",
                "- { name: REDIS_PASSWORD, value: \"{{password}}\" }",
            ],
            plain: &[
                "- name: SMTP_PASSWORD\n  valueFrom:\n    secretKeyRef:\n      name: {{word}}",
                "- name: LOG_LEVEL\n  value: info",
                "- name: APP_VERSION\n  value: \"{{version}}\"",
                "- name: TRACE_ID\n  value: {{uuid}}",
            ],
        },
    },
    Source {
        name: "server.conf",
        folder: "etc",
        language: "Plain Text",
        lines: Lines {
            secret: &[
                "requirepass {{password}}",
                "masterauth {{password}}",
                "db.{{domain}}:5432:{{word}}:{{user}}:{{password}}",
                "machine {{domain}} login {{user}} password {{password}}",
                "wpa_passphrase={{password}}",
                "//registry.npmjs.org/:_auth={{login}}",
                "rootpw {{password}}",
            ],
            plain: &[
                "port 6379",
                "maxmemory 256mb",
                "passwordauthentication no",
                "server_id {{uuid}}",
            ],
        },
    },
];

/// Stands for a marked value while the text around it gets its colors.
const VALUE: char = '\u{E000}';

/// A template's line with made-up values in it, in the colors of code if it
/// is `code`.
fn fill(f: &mut Fake, line: &str, code: bool) -> Vec<Tok> {
    let mut text = String::new();
    let mut values = Vec::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("{{") {
        let (name, after) = after.split_once("}}").expect("a name ends in `}}`");
        text.push_str(before);
        match value(f, name) {
            (Some(label), value) => {
                values.push((label, value));
                text.push(VALUE);
            }
            (None, value) => text.push_str(&value),
        }
        rest = after;
    }
    text.push_str(rest);

    let toks = if code {
        highlight(&text)
    } else {
        vec![t("", text)]
    };
    let mut values = values.into_iter();
    let mut filled = Vec::new();
    for tok in toks {
        let Tok::Text(class, text) = tok else {
            continue;
        };
        for (n, piece) in text.split(VALUE).enumerate() {
            if n > 0 {
                let (label, value) = values.next().expect("a value for each stand-in");
                filled.push(m(class, label, value));
            }
            if !piece.is_empty() {
                filled.push(t(class, piece));
            }
        }
    }
    filled
}

/// The made-up value called `name`, with its label if it's marked.
fn value(f: &mut Fake, name: &str) -> (Option<&'static str>, String) {
    let login = |f: &mut Fake| base64(format!("{}:{}", f.username(), f.password()).as_bytes());
    match name {
        "password" => (Some(PASSWORD), f.password()),
        "pin" => (Some(PASSWORD), f.digits(4)),
        "token" => (Some(ENV_SECRET), f.token()),
        "hex" => (Some(ENV_SECRET), f.hex(32)),
        "hook" => (Some(ENV_SECRET), f.uuid()),
        "login" => (Some(ENV_SECRET), login(f)),
        "db-url" => (Some(DB_URL), f.db_url()),
        "github" => (Some(API_KEY), f.github_token()),
        "ip" => (Some(IP), f.private_ip()),
        "email" => (Some(EMAIL), f.email()),
        "version" => (Some(DECOY_VERSION), f.version()),
        "commit" => (Some(DECOY_HASH), f.commit()),
        "uuid" => (Some(DECOY_UUID), f.uuid()),
        "id" => (Some(DECOY_NUMBER), f.digits(8)),
        "user" => (None, f.username()),
        "first" => (None, f.first_name().to_string()),
        "word" => (None, f.word().to_string()),
        "domain" => (None, f.domain()),
        "date" => (None, f.date()),
        other => panic!("no value called {other}"),
    }
}

/// `secret` of the lines with something to hide and `plain` of the others, in
/// any order.
fn some(f: &mut Fake, lines: &Lines, secret: usize, plain: usize) -> Vec<&'static str> {
    let mut all = Vec::new();
    for (lines, count) in [(lines.secret, secret), (lines.plain, plain)] {
        let mut lines = lines.to_vec();
        f.shuffle(&mut lines);
        all.extend(lines.into_iter().take(count));
    }
    f.shuffle(&mut all);
    all
}

/// Commands as they're typed, one after the other.
pub(super) fn commands(f: &mut Fake, shell: Shell) -> Vec<Vec<Tok>> {
    let (secret, plain) = (f.between(4, 7), f.below(3));
    let mut lines = match shell {
        Shell::Bash => some(f, &BASH, secret, plain),
        Shell::Pwsh | Shell::Cmd => some(f, &WINDOWS, secret, plain),
    };
    if shell == Shell::Pwsh {
        lines.extend(some(f, &POWERSHELL, 2, 1));
    }
    let lines = lines.into_iter().map(|line| {
        let (program, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut command = vec![t("cmd", program)];
        command.extend(fill(f, &format!(" {rest}"), false));
        command
    });
    lines.collect()
}

pub(super) fn messages(f: &mut Fake) -> Vec<Vec<Tok>> {
    let (secret, plain) = (f.between(4, 6), f.between(1, 3));
    let lines = some(f, &MESSAGES, secret, plain);
    lines.into_iter().map(|line| fill(f, line, false)).collect()
}

/// A file with its lines in any order, and now and then an empty one.
pub(super) fn source(f: &mut Fake) -> Opened {
    let source = &SOURCES[f.below(SOURCES.len())];
    let mut lines = Vec::new();
    for line in some(f, &source.lines, usize::MAX, usize::MAX) {
        if f.chance(0.3) {
            lines.push(vec![]);
        }
        lines.extend(line.lines().map(|row| fill(f, row, true)));
    }
    (source.name, source.folder, source.language, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;
    use snipscrub_core::detect::{WordList, detect};

    fn all_lines() -> impl Iterator<Item = &'static str> {
        let lists = [&BASH, &WINDOWS, &POWERSHELL, &MESSAGES];
        let lists = lists.into_iter().chain(SOURCES.iter().map(|s| &s.lines));
        lists.flat_map(|lines| lines.secret.iter().chain(lines.plain).copied())
    }

    /// No text stops the rules: other scripts' letters anywhere, or a line cut
    /// off anywhere.
    #[test]
    fn the_rules_take_any_text() {
        let mut fake = Fake::new(8);
        for (n, line) in all_lines().enumerate() {
            let line = line.lines().next().unwrap_or_default();
            let toks = fill(&mut fake, line, false);
            let text: Vec<char> = toks.iter().flat_map(|tok| tok.text().chars()).collect();
            for at in (n % 3..text.len()).step_by(3) {
                let (before, after) = (&text[..at], &text[at + 1..]);
                let cut: String = before.iter().collect();
                let other = ['é', '김', '🔑'][at % 3];
                let other: String = before.iter().chain([&other]).chain(after).collect();
                detect(&text::reading(&[&cut, &other]), &WordList::default());
            }
        }
    }

    /// The rules find every value when nothing is misread, and leave the
    /// look-alikes and the text around them.
    #[test]
    fn the_rules_find_what_the_lines_say() {
        let mut fake = Fake::new(9);
        let mut wrong = Vec::new();
        for line in all_lines() {
            for _ in 0..8 {
                let toks: Vec<Vec<Tok>> =
                    line.lines().map(|row| fill(&mut fake, row, true)).collect();
                let rows: Vec<String> = toks
                    .iter()
                    .map(|row| row.iter().map(Tok::text).collect())
                    .collect();
                let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
                let found = detect(&text::reading(&rows), &WordList::default());
                let found: Vec<&str> = found.iter().map(|found| found.text.as_str()).collect();
                let mut values = Vec::new();
                for tok in toks.iter().flatten() {
                    let Tok::Mark(_, label, value) = tok else {
                        continue;
                    };
                    values.push(value.as_str());
                    let hidden = found.iter().any(|found| found.contains(value.as_str()));
                    if hidden == label.starts_with(DECOY) {
                        wrong.push(format!("{label} {value}: {found:?} in {rows:?}"));
                    }
                }
                for found in found {
                    let known = |value: &&str| found.contains(value) || value.contains(found);
                    if !values.iter().any(known) {
                        wrong.push(format!("marked {found} in {rows:?}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
