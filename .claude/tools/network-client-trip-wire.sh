#!/usr/bin/env bash
# Cargo.lock records package names even for renamed, target-specific and
# workspace-inherited dependencies. Check direct edges only. Clients in
# tools (e.g. the crawler) are outside the browser transport.
# This list covers known package names only. It is not exhaustive.
set -euo pipefail
cd "$(dirname "$0")/../.."
check_clients() {
    awk '
        /^\[\[package\]\]/ { owner = ""; deps = 0 }
        /^name = "(elidex-net|elidex-navigation|elidex-shell)"/ {
            owner = $3
            if (!(owner in seen)) { seen[owner] = 1; count++ }
        }
        /^dependencies = \[/ { deps = 1 }
        /^\]/ { deps = 0 }
        owner && deps {
            split($0, parts, /"/)
            split(parts[2], fields, / /)
            name = fields[1]
            if (name ~ /^(socket2|reqwest|ureq|isahc|surf|attohttpc|minreq|curl|curl-sys|awc|hyper-tls|hyper-rustls|hreq|ehttp|http-client|rquest|wreq)$/ ||
                (owner != "\"elidex-net\"" && name ~ /^(hyper|hyper-util|tokio-tungstenite|tungstenite)$/)) {
                print owner " uses " name " outside the shared HTTP transport" > "/dev/stderr"
                failed = 1
            }
        }
        END {
            if (count != 3) {
                print "Expected all three browser network and shell packages" > "/dev/stderr"
                exit 2
            }
            if (failed) exit 1
        }
    ' "$@"
}
check_clients Cargo.lock
# Exercise the same parser on a version-qualified edge in an existing package.
status=0
awk '/^name = "elidex-shell"$/ { shell = 1 }
    { print }
    shell && /^dependencies = \[/ { print " \"reqwest 0.13.0\","; shell = 0 }' Cargo.lock |
    check_clients 2>/dev/null || status=$?
if [ "$status" -ne 1 ]; then
    echo "network client check expected a rejected direct dependency, got $status" >&2
    exit 1
fi
