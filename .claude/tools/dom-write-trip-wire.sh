#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/../.."
exec python3 -B scripts/dom_write_check.py
