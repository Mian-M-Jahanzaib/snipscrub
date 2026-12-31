# 0018 - Known key formats are a table, and a session's cookie is a secret

- Status: accepted
- Date: 2026-12-31

## Context

v0.1 hides keys and tokens with known formats ([0004](0004-v0-1-detects-a-short-list.md)). [0010](0010-rules-match-shapes-in-joined-text.md) started with 13 of them, written into the code that matches them. Many more services start their keys with a prefix by now, so that a leaked one can be found.

In a browser's developer tools, the secret worth the most has no prefix at all: the cookie that keeps someone logged in.

## Decision

- **A table.** The formats are in `crates/core/src/detect/formats.rs`, one line each: what a key starts with, what the rest is made of, and how long that is. They're as the services or public secret scanners describe them.
- **What's in it:** what is a secret by itself. Publishable keys and account ids stay out. So do prefixes too ordinary to tell a key from a word, such as `key-`: those keys are found by the name in front of them ([0013](0013-names-give-secrets-away.md)).
- **Chat bots' tokens** (Telegram, Discord) have no prefix, but parts of a known length. They're often written right into a call, with no name in front, so they get a check of their own.
- **What looks like a key and isn't:** a filled-in place such as `ghp_xxxxxxxx`, with only one or two different letters, and a long name in code. After a prefix made of letters alone, 30 characters or more without a digit are a name.
- **Session cookies** are secrets. After a name like `PHPSESSID` or `session_id`, a value counts from 12 characters on if it has a digit, unless it's a UUID: that is most often a session's number in a list. After `session`, `cookie` or `connect.sid` alone it has to look random.

## Results

In the public text from [0017](0017-test-rules-on-what-they-werent-made-for.md), 9.8 million lines, none of the new formats marks anything. The new rule for cookies makes four marks, all of them right. On the generated sets nothing changes, as they hold none of these yet.

Four times as many formats take no more time: the rules need about 0.6 ms per image, as before.

## Consequences

- Services change their formats and add new ones. A new one is one more line in the table, and one more in its test.
- The new formats are only tested with made-up keys of the right shape. No real key was used.
- A session's UUID that is its key stays.
