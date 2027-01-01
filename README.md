# elidex

An experimental browser engine written in Rust.

> **Status: Phase 4 (Rendering Completeness, Web Platform API, JS Independence)**
> Phases 0–3.5 are complete. Phase 4 focuses on rendering completeness,
> plugin architecture, and CSS animations. Crate APIs are unstable and subject
> to breaking changes.

## Project Structure

```
crates/
  core/
    elidex-plugin/          Plugin traits, registry, CSS property handler system
    elidex-ecs/             ECS-based DOM storage
    elidex-stack/           Thread stack bounds and remaining-space checks
    elidex-render/          Rendering backend (Vello + wgpu)
    elidex-serialized-value/  Serialized record of a structured clone
  css/
    elidex-css/             CSS parser, value types, selector engine
    elidex-style/           Style resolution (cascade, inheritance)
    elidex-css-box/         Box model CSS property handler plugin
    elidex-css-text/        Text/font CSS property handler plugin
    elidex-css-flex/        Flexbox CSS property handler plugin
    elidex-css-grid/        Grid CSS property handler plugin
    elidex-css-table/       Table CSS property handler plugin
    elidex-css-float/       Float/clear/visibility property handler plugin
    elidex-css-anim/        CSS Animations & Transitions plugin
  dom/
    elidex-html-parser/     HTML/XML parser (html5ever, charset detection)
    elidex-dom-api/         DOM API handler implementations
    elidex-dom-compat/      Legacy/compat DOM layer
    elidex-a11y/            Accessibility tree builder (AccessKit)
  layout/
    elidex-layout/          Layout orchestrator (block, inline, dispatch)
    elidex-layout-block/    Block layout
    elidex-layout-flex/     Flexbox layout
    elidex-layout-grid/     Grid layout
    elidex-layout-table/    Table layout
  text/
    elidex-text/            Text facade (shaping + linebreak + bidi)
    elidex-shaping/         Text shaping (rustybuzz)
    elidex-linebreak/       Line breaking (UAX #14)
    elidex-bidi/            BiDi algorithm (UAX #9)
  script/
    elidex-script-session/  Script session (JS ↔ ECS DOM bridge)
    elidex-js/              JavaScript parser (ES2020+)
    elidex-js-boa/          Boa JS engine integration
    elidex-wasm-runtime/    WebAssembly runtime (wasmtime)
  net/
    elidex-net/             HTTP network stack (hyper, TLS, cookies)
  web/
    elidex-web-canvas/      Canvas 2D API (tiny-skia)
  shell/
    elidex-shell/           Window management, event loop, browser chrome
    elidex-navigation/      Navigation controller (history, load pipeline)
  tools/
    elidex-crawler/         Web compatibility survey tool
    elidex-wpt/             WPT-style CSS conformance test harness
    elidex-feature-profiles/ Per-feature-profile build rows (clippy + rustdoc)
docs/
  design/                   Design documents (en/ja)
```

## Development

### Prerequisites

- Rust via rustup, which uses the toolchain pinned in `rust-toolchain.toml` (moved up to each new stable rather than held at a minimum: no MSRV during development — [ADR #36](docs/design/en/28-adr.md))
- [mise](https://mise.jdx.dev/) (task runner)
- [cargo-nextest](https://nexte.st/) (`cargo install cargo-nextest --locked`) — used by `mise run test` / `test-all` / `ci`
- [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (license/vulnerability checks)
- Python at the version `.tool-versions` pins, installed by mise (`mise install` in the repository root; the first use auto-installs it) — used by `mise run tools-test` / `ci`, which refuse any other version (the CI `tools` job runs the same script on the pin); the pin moves only under the bump rule in `docs/plans/2026-10-python-pin-umbrella.md` §4.1

### Common Tasks

```sh
mise run check     # cargo check
mise run test      # cargo nextest (unit tests only — no doc-tests)
mise run test-doc  # cargo test --doc (doc-tests only)
mise run test-all  # nextest + doc-tests (full suite, run by `ci`)
mise run lint      # clippy + fmt check
mise run fmt       # format code
mise run deny      # license/vulnerability check
mise run tools-test # every tracked Python suite (test_*.py), offline (scripts/python-suites.sh)
mise run ci        # local CI, one run per machine at a time: trip-wires + tools-test always; the cargo tasks (check-default + lint + test-all + doc + fixture-boundary) when the change hits the path filter ci.yml uses (.github/ci-paths.yml), and deny only when it hits a path in that file's `config` list
mise run ci-full   # the same, running every task whatever changed
```

### Running the Crawler

```sh
# Crawl sites listed in CSV files
cargo run -p elidex-crawler -- crawl \
  --sites crates/tools/elidex-crawler/data/sites-en.csv \
  --sites crates/tools/elidex-crawler/data/sites-ja.csv \
  --output output/

# Analyze previous crawl results
cargo run -p elidex-crawler -- analyze --input output/results.json
```

## Roadmap

- **Phase 0** (complete): Project scaffolding, plugin traits, ECS DOM prototype, web compatibility survey
- **Phase 1** (complete): HTML parser, CSS engine, style resolution
- **Phase 2** (complete): Layout engine, rendering pipeline, JavaScript integration
- **Phase 3** (complete): Selectors, images, layout enhancement, integration
- **Phase 3.5** (complete): Grid, table, shadow DOM, WASM, multi-process, tabs
- **Phase 4** (current): Rendering completeness, plugin architecture, CSS animations

## Security

If you discover a security vulnerability, please report it privately via
GitHub's [security advisory feature](https://github.com/send-sh/elidex/security/advisories/new).
Do not open a public issue for security vulnerabilities.

## Contributing

Contributions are welcome! Please:

1. Fork the repository and create a feature branch.
2. Ensure `mise run ci` passes locally before opening a PR.
3. Keep commits focused and write clear commit messages.
4. Add tests for new functionality.

CI runs on every pull request (Ubuntu, macOS, Windows) and checks formatting,
clippy lints, tests, and license compliance.

## License

MIT
