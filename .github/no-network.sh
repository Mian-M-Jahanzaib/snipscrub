#!/usr/bin/env bash
# Fails when something in the build could use the network, which SnipScrub never does
# (docs/decisions/0007). On Windows, run it in Git Bash.
set -euo pipefail
cd "$(dirname "$0")/.."

# What HTTP, WebSocket and other clients are called, and what they're built on.
libraries='reqwest|hyper|hyper-util|h2|h3|ureq|curl|isahc|surf|attohttpc|minreq|awc|actix-http'
libraries+='|tungstenite|tokio-tungstenite|websocket|quinn|libp2p|lettre|ssh2|git2|sentry'
libraries+='|rustls|native-tls|openssl|openssl-sys|schannel|socket2|mio|async-net|async-io|async-std|smol'
libraries+='|hickory-resolver|tauri-plugin-(http|upload|updater|websocket|localhost)'
# Networking that comes as part of a bigger library: name [its features].
features='tokio .*[[,]net[],]|windows(-sys)? .*(Networking|WinHttp|WinInet|Web_Http)'

tree=$(cargo tree --color never --workspace --locked --target x86_64-pc-windows-msvc \
  --edges normal,build --prefix none --format '{p} [{f}]' | sed 's/ (\*)$//' | sort -u)
found=$(grep -E "^(($libraries) |$features)" <<<"$tree" || true)
# The standard library needs no other to open a connection.
found+=$(git grep -nE 'std::net|Tcp(Stream|Listener)|UdpSocket' -- '*.rs' || true)

if [[ -n $found ]]; then
  echo "This can use the network:"
  echo "$found"
  exit 1
fi
echo "Nothing in the build can use the network ($(wc -l <<<"$tree") libraries checked)."
