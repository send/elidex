#!/usr/bin/env bash
# Cargo.lock records package names even for renamed, target-specific and
# workspace-inherited dependencies. Check direct edges only. Clients in
# tools (e.g. the crawler) are outside the browser transport.
set -euo pipefail
cd "$(dirname "$0")/../.."
check_clients() {
    awk '
        /^\[\[package\]\]/ { owner = ""; deps = 0 }
        /^name = "(elidex-net|elidex-navigation|elidex-shell)"/ {
            owner = $3
            seen[owner] = 1
        }
        /^dependencies = \[/ { deps = 1 }
        /^\]/ { deps = 0 }
        owner && deps {
            split($0, parts, /"/)
            split(parts[2], fields, / /)
            name = fields[1]
            if (name ~ /^(reqwest|ureq|isahc|surf|attohttpc|minreq|curl|curl-sys|awc|hyper-tls|hyper-rustls|hreq|ehttp|http-client|rquest|wreq)$/ ||
                (owner != "\"elidex-net\"" && name ~ /^(hyper|hyper-util|tokio-tungstenite|tungstenite)$/)) {
                print owner " uses " name " outside the shared HTTP transport" > "/dev/stderr"
                failed = 1
            }
        }
        END {
            if (length(seen) != 3) {
                print "Expected all three browser network and shell packages" > "/dev/stderr"
                exit 2
            }
            if (failed) exit 1
        }
    ' "$@"
}
check_clients Cargo.lock
# Exercise the same parser on a version-qualified edge in an existing package.
if sed '/^name = "elidex-shell"$/,/^\]$/s/^dependencies = \[$/dependencies = [\n "reqwest 0.13.0",/' Cargo.lock | check_clients 2>/dev/null; then
    echo "network client check missed its positive control" >&2
    exit 1
fi
