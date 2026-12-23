# Architecture: Tools (crawler, WPT, feature profiles, benchmarks)

## elidex-crawler

- **SSRF protection**: `validate_url()` checks scheme, private IPs (IPv4/IPv6), reserved hostnames. Custom reqwest redirect policy validates each hop.
- **robots.txt**: RFC 9309 subset. `Allow`/`Disallow` with longest-match-wins. `best_agent_match()` shared by `is_allowed`/`crawl_delay`. `Crawl-delay` validated (`is_finite() && >= 0.0`). Body fetch has 5s timeout + 512KB limit.
- **Concurrency**: Global semaphore + per-host semaphore (2 concurrent). Semaphore acquire uses `let...else` for graceful error handling. Host map evicts stale entries at 10,000 threshold via `Arc::strong_count`.
- **Content-Type**: MIME type extracted before `;` for exact match (`text/html`, `application/xhtml+xml`, `text/xml`).
- **Shared utilities**: `analyzer/util.rs` provides `strip_comments()` (CSS/JS) and `extract_tag_blocks()` (style/script), both `pub(crate)`. `MAX_EXTRACT_ITERATIONS` in `analyzer/mod.rs`.
- **Type alias**: `FeatureCount = HashMap<String, usize>` in `analyzer/mod.rs`, used across all feature structs.
- **Report aggregation**: `FeatureAggregator` pattern + `FEATURE_CSV_HEADER` constant deduplicates feature counting/CSV logic.
- **Error chain**: Retry errors use `format!("{e:#}")` to preserve full anyhow error chain.
- **`to_ascii_lowercase()` safety**: Verified — only modifies ASCII bytes, preserving byte positions. Safe to cross-index with original HTML.

## elidex-wpt

- **WPT-style test harness**: JSON-based test case format for CSS conformance testing.
- **WptTestCase**: name, html, css, expected (selector → property → value string).
- **run_test_case()**: parse_html → parse_stylesheet → resolve_styles → find element by selector → compare computed values.
- **run_test_suite()**: batch runner returning `Vec<WptTestResult>`.
- **Built-in suites**: `suites::cascade::cascade_suite()` — 10 cascade/specificity/inheritance test cases.
- **Dependencies**: elidex-html-parser, elidex-css, elidex-ecs, elidex-style, elidex-plugin, serde, serde_json.

## elidex-feature-profiles

- **What it checks**: every workspace member builds clean in each feature configuration it ships in. A row is (member × feature profile); each row runs `cargo clippy -p <member> <flags> -- -D warnings` and `cargo doc -p <member> --no-deps --document-private-items <flags>` with `RUSTDOCFLAGS=-D warnings` (lib + bin targets, so no dev-only feature is on). Design: `docs/plans/2026-11-per-profile-build-matrix-umbrella.md` (U0) and `docs/plans/2026-12-per-profile-build-matrix-pr-m1.md`.
- **Declarations**: `[package.metadata.elidex.feature-profiles]` in a member's `Cargo.toml`, the only place rows are named. `profiles.<name>.features = [...]` declares a profile (row flags `--no-default-features --features <list>`); `test-only = [...]` names features enabled only from `[dev-dependencies]`. Any other key (here, or directly under `[package.metadata.elidex]`), a profile named `default` or `doc`, or a name that is not a feature of the member is red. Every member has the implicit `default` row.
- **Doc rows**: one per member, rustdoc only, with every member feature some row enables for it plus its `test-only` features — so code gated on a test-only feature, or on a feature only another member's row turns on, is documented too.
- **Reader** (`src/reader.rs`): `cargo tree --locked -p <member> <flags> -e normal,build --prefix none --format '{p}|{f}|'` per row on the host platform, parsed into package (name, version, source) → enabled features. Fail-closed: a cargo failure, a line outside the grammar, no output, or the row's member missing is red. Rows of one member whose whole resolves are equal run once; the other is reported `shared-with` it.
- **Entry point**: `cargo run --locked -p elidex-feature-profiles`, no argument (no subset or report-only mode). Called by the `feature-profiles` job of `.github/workflows/ci.yml` (three OS, the gate) and by `mise run check-profiles` (host OS only, by hand; not part of `mise run ci`).
- **Dependencies**: serde_json.

## Exit gates (`gates/`)

- **Files**: `gates/table.toml` (each `[[job]]` is a job that ends with the comparison; each `[[row]]`, the tests a declared property requires), `gates/known-failures.toml`, `gates/declarations.toml`. Format and form rules: the docstring of `scripts/gate_files.py`.
- **Change check** (`scripts/gate_changes.py`, run by the `tools` job): a change that weakens the files is red unless it declares that.
- **Result comparison** (`scripts/gate_results.py`, the last step of each leg of `check`): a test the table requires that did not run or did not pass cleanly in nextest's JUnit report turns the job red. The workflow shape that keeps it running is pinned by `scripts/test_python_suites_gates.py`. `mise run ci` does not run the comparison.
- **Plan**: `docs/plans/2026-12-gc1-gate-table-and-known-failures.md`.

## Benchmarks (criterion)

- **elidex-css** (`benches/css_parse.rs`): `css_parse_10/100/1000_rules`.
- **elidex-style** (`benches/style_resolve.rs`): `resolve_100/1000_flat`, `resolve_deep_100`.
- **elidex-layout** (`benches/layout_bench.rs`): `block_100`, `flex_20`.
- **Run**: `mise run bench` or `cargo bench -p <crate>`.
