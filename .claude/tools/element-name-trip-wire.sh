#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/../.."
exec python3 -B .claude/tools/element_name_readers.py
