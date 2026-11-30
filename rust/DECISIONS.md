# Decisions (ADRs)

Owner statements behind each decision: `docs/rust-next/MEMORY.md` (S1-S9).

## ADR-001: Rust core, native UIs
Status: accepted (2026-11-30, S1, S2)
Context: the app is Electron main (Node services) + Nuxt renderer. The owner wants it rewritten in Rust with native macOS and Linux apps.
Decision: one Rust core library owns everything `electron/services`, `electron/providers` and `shared` do today: provider HTTP, settings, secrets, history, documents, language catalog, translation orchestration, error mapping, capability gate. macOS app: SwiftUI/AppKit, calling the core through UniFFI. Linux app: Rust, gtk4-rs + libadwaita.
Consequences: Vue/Nuxt/Pinia/VueUse have no Rust counterpart; the UIs are rewritten per platform against the core's API. The core's public API takes the place of the IPC channel registry.

## ADR-002: Targets
Status: accepted (2026-11-30, S3)
Context: v0.1.1 ships mac arm64, mac x64, win x64, linux x64.
Decision: rust-next targets macOS (arm64, x64) and Linux x64. Windows is dropped at cutover; the last Electron release stays the Windows build.
Consequences: Windows CI, packaging and code paths are removed at cutover (ADR-006).

## ADR-003: Equivalence bar - three-layer parity
Status: accepted (2026-11-30, S4); comparison details proposed by the coordinator
Context: the owner wants proof the rewrite behaves the same.
Decision:
1. Unit layer: rust-anything `bridge`/`record`/`diff`/`gate` per pure unit (shared/, normalization, error mapping, schemas, shortcut parsing).
2. Contract layer: a JSON-lines harness. The Node oracle drives the Electron main-process handlers channel by channel (electron module stubbed); `rust/harness` drives the Rust core with the same protocol. Both talk to the same fake Google and LibreTranslate servers. Cases live in `rust/app-cases/`; replay must be 100%.
3. Scenario layer: the spec's E2E scenarios as one list, run on Electron (Playwright), macOS (XCUITest), Linux (AT-SPI), against the same fake provider; results in one parity matrix.
Comparison (proposed): per call, the result JSON (object key order ignored, array order kept) and the error category and user-facing message text exactly; per provider request, method, path, query, body and presence of auth; the settings file as parsed JSON; history rows as rows. Clock and ids are injected in both implementations so runs are deterministic.
Consequences: the Electron code stays runnable until the full parity run is green.

## ADR-004: Baseline
Status: accepted (2026-11-30, S5)
Decision: the port baseline is `feature/rust-next` at a791236 = develop d5e3206 + PR #70 (LibreTranslate document translation) merged in.
Consequences: when #70 lands on develop, the final PR shows no extra diff for it.

## ADR-005: Data compatibility
Status: accepted (2026-11-30, S8)
Decision: the Rust app reads the existing settings JSON and history sqlite from the same paths with the same schema. API keys move to macOS Keychain / Secret Service (libsecret); the user re-enters a key once. Electron safeStorage blobs are not decrypted.
Consequences: on-disk formats are part of the contract layer; a settings file carrying an old encrypted secret must load without error and report the key as missing.

## ADR-006: End state
Status: accepted (2026-11-30, S9)
Decision: Electron/Nuxt stays as the oracle until the full parity run is green; then the last commits delete it with its CI and packaging, and AGENTS.md and the spec are rewritten for the Rust/Swift/GTK stack.

## ADR-007: Where gates run
Status: accepted (2026-11-30, S6)
Decision: Swift builds and macOS UI tests run on the owner's Mac, including the cargo build of the core for Apple targets that the macOS app build needs. cargo test/clippy/fmt, the GTK app, the Node oracle and the parity replays run on the homelab. GitHub Actions macOS + Linux jobs are the gate of record before the final merge.

## ADR-008: Flow
Status: accepted (2026-11-30, S5, S7)
Decision: no tickets, no issues, no per-task PRs. Each task: Qwen writes, Codex reviews, gates green, the coordinator commits to `feature/rust-next` and pushes. One final PR into develop after the full parity run and the owner's approval.

## ADR-009: Repository layout
Status: proposed (2026-11-30, coordinator default)
Decision: `rust/` is a cargo workspace. `rust/app`: the core library crate (`opentranslate_core`), also rust-anything's front door. `rust/ffi`: UniFFI bindings. `rust/harness`: the parity binary. `rust/linux`: the GTK4 app. `macos/`: the Swift app. `tests/parity/`: the Node oracle, fake providers and the scenario list. rust-anything unit crates sit in `rust/<unit>-rs` until the lift folds them into `rust/app`.

## ADR-010: Security boundary carried over
Status: accepted (2026-11-30, AGENTS.md "Security Rules")
Decision: the core never hands a secret to a UI (no get-secret in the FFI, as there is no `secrets:get` channel); UIs never call providers; logs redact secrets and translation content by default; the clipboard is read only after an explicit quick-translate; every value crossing the FFI is validated in the core; file paths are screened in the core; no telemetry.
