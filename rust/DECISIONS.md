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
Status: superseded (2026-12-03) by the native proof set: `cargo test --workspace`, the AT-SPI scenario groups (`rust/scenario-linux` over `tests/parity/scenarios` against `rust/fake-provider`) and the macOS XCUITest lane (`.github/workflows/ci.yml`). The Electron unit gating and the contract replay below could not outlive the old stack; the scenario layer survives in that runner form. Historical text kept for the record.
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
Status: updated 2026-12-03 (the Node oracle and parity replays it placed are gone with the old stack; the macOS UI test move is owner-stated in AGENTS.md "Build, Test & Dev")
Decision: the cargo gates (fmt, clippy `all` + `pedantic`, `cargo test --workspace`, the release build, the GTK/libadwaita floor checks) run on Linux: GitHub Actions `ubuntu-22.04`, mirrored on the homelab container with the pinned toolchain. The AT-SPI scenario groups run in CI (the quick-translate and window groups skip there: every scenario in them is env-dependent). The macOS app build and the hostless `OpenTranslateTests` run with the pinned Xcode, locally on the owner's Mac and in CI on `macos-15`; the macOS UI tests (XCUITest) run only on GitHub Actions, never on the owner's Mac. The GitHub Actions run of a macOS change is the gate of record.

## ADR-008: Flow
Status: accepted (2026-11-30, S5, S7)
Decision: no tickets, no issues, no per-task PRs. Each task: Qwen writes, Codex reviews, gates green, the coordinator commits to `feature/rust-next` and pushes. One final PR into develop after the full parity run and the owner's approval.

## ADR-009: Repository layout
Status: superseded (2026-12-03) by the built workspace in `rust/Cargo.toml`: members `app` (the core), `ffi` (UniFFI surface for macOS), `linux` (GTK4 app), `scenario-linux` (AT-SPI runner), `fake-provider` (scripted provider server); plus `macos/` for the Swift app and `tests/parity/` for the scenario JSON, the runner's bindings and fixtures. There is no `rust/harness`, no `rust/<unit>-rs` crates and no Node oracle. Historical text kept for the record.
Decision: `rust/` is a cargo workspace. `rust/app`: the core library crate (`opentranslate_core`), also rust-anything's front door. `rust/ffi`: UniFFI bindings. `rust/harness`: the parity binary. `rust/linux`: the GTK4 app. `macos/`: the Swift app. `tests/parity/`: the Node oracle, fake providers and the scenario list. rust-anything unit crates sit in `rust/<unit>-rs` until the lift folds them into `rust/app`.

## ADR-010: Security boundary carried over
Status: accepted (2026-11-30, AGENTS.md "Security Rules")
Decision: the core never hands a secret to a UI (no get-secret in the FFI, as there is no `secrets:get` channel); UIs never call providers; logs redact secrets and translation content by default; the clipboard is read only after an explicit quick-translate; every value crossing the FFI is validated in the core; file paths are screened in the core; no telemetry.

## ADR-011: Parity harness design
Status: superseded (2026-12-03) by `rust/scenario-linux` (the AT-SPI scenario runner, which drives the real apps in a throwaway lane with its own Xvfb/dbus/fake provider) and by the unit and integration tests under `cargo test --workspace`; the esbuild oracle bundle and the JSON-lines protocol it designed went with the old stack. The deterministic-run principle (injected clock and ids, no wall-clock waits) carries over. Historical text kept for the record.
Context: ADR-003 needs one protocol both implementations speak, a fake provider both call, and deterministic runs. rust-anything's `--effects http` cannot see the provider traffic: the Node client builds its own undici Agent and ignores proxy variables (research/parity-harness.md, section d).
Decision:
- The oracle (`tests/parity/oracle/`) bundles the Electron main-process handler graph with esbuild, with `electron` stubbed, and speaks JSON lines on stdin/stdout. `rust-anything app record` records it as a CLI (one stdin transcript per case, trycmd files in `rust/app-cases/`); `app replay --build <rust/harness binary>` replays the Rust side.
- One loopback fake provider (`tests/parity/fake-provider/`), scripted per case, serves Google v2, the Google token endpoint and LibreTranslate.
- Provider base URLs and the Google token URL: the oracle swaps them inside the harness only (no shipped TypeScript change); the Rust core takes them as constructor dependencies that default to the production constants and cannot be set from settings or the environment.
- Normalization: temp paths with `--normalize name=regex`; the `app:get-version` value; clock and ids pinned by control lines.
- Error text: app-authored message text is compared exactly; text appended from an underlying library or OS error (for example `provider-http.ts:131`) is compared by category only.
- Multipart bodies are compared structurally (fields and file bytes).
- Layer 3: `tests/parity/scenarios/<screen>.json`, each a list of scenarios in neutral verbs that name elements by role and visible name; app-authored visible strings are identical across the three apps, so no per-app selector tables (an override table only where a platform forces a different name); OS-provided dialogs are out; scenarios that need OS permissions are tagged `env-dependent`.
- Google service-account mode stays in scope through the fake token endpoint.

## ADR-012: Shipped behavior is the contract
Status: superseded by ADR-016 (2026-11-30, owner S19)
Context: the inventories found shipped behavior that differs from the spec. ADR-003 proves "behaves the same" against the shipped app; rust-anything ports bugs as they are and fixes them only after the gate passes.
Decision: the port reproduces what ships, including:
- Data directory `opentranslate-desktop` (package.json `name`): `~/Library/Application Support/opentranslate-desktop` on macOS, the folder the owner's installed app uses (checked 2026-11-30); `~/.config/opentranslate-desktop` on Linux.
- `translation:cancel` discards the result; the provider request still completes.
- The `tls_error` category exists but is never emitted.
- The UI writes history (`history:add`) after a successful translation; `translation:translate` writes none.
- A missing target language falls back to `en` (`app/composables/useTranslation.ts:52`).
- Quick-translate brings the main window forward with the clipboard text, unless the owner decides otherwise (Q12).
JavaScript object-prototype lookups (a key such as `toString` or `__proto__` resolving to an inherited member of a plain object; for example a shortcut modifier `"__proto__"` formats as `[object Object]` in JavaScript and as an empty segment in Rust) are not reproduced: no real input reaches them, since the values come from validated settings or the UI (CONTRACT.md open point 2; shortcuts review 2026-11-30).
Consequences: each spec-versus-shipped gap is listed under "After cutover" in MAP.md, to fix one change at a time once parity holds.

## ADR-013: Fake provider wiring for the contract replay
Status: superseded (2026-12-03) by the Rust crate `rust/fake-provider` (`opentranslate-fake-provider`): the same scripted Google v2, Google token and LibreTranslate server on loopback, now started and stopped inside the single scenario-runner command that uses it; the TypeScript `server.ts` and the oracle/harness wiring it served are gone. One-fake-provider and script-per-lane carry over. Historical text kept for the record.
Context: CONTRACT.md section 9 has an `endpoint_override` line with fixed ports and says each harness emits `http` lines, but not who records the provider requests. Two recorders (one in Node, one in Rust) would each normalize requests their own way.
Decision:
- One fake provider, `tests/parity/fake-provider/server.ts`: strict TypeScript that Node 24 runs directly (type stripping, erasable syntax only), no build step, grown from `tests/support/libre-emulator.ts`. It serves the LibreTranslate paths, the Google v2 paths and the Google token path, on 127.0.0.1 with port 0, and prints `{"port":N}` as its first stdout line. Routes use the scenario `fake_provider` shape (`match`, `status`, `headers`, `body`, plus optional `delay_ms`, `gzip`, `raw`). Control paths: `POST /__routes` replaces the script, `GET /__log?since=N` returns the ordered request log, each entry already normalized (method, path, query, the request headers that matter, form or JSON body, a structural multipart summary, whether auth was sent).
- Each harness (the Node oracle and `rust/harness`) handles a request line `{"t":"fake","routes":[...]}`: it starts the fake as a child process the first time, posts the routes, and points every provider endpoint at it. After each `call` it pulls the new log entries and writes them as `http` lines before that call's terminal line. Cases use `fake`; `endpoint_override` stays for hand-written tests.
Consequences: request normalization lives in one place; the Rust harness needs `node` at test time, which the dev image has.
Harness rules (from the fake provider final review, 2026-11-30): spawn the fake with piped stdin held open for the run (it exits when stdin ends) and piped stdout (its `{"port":N}` line must not reach the transcript); pull `__log` with the settle wait so a request still in flight lands under the call that caused it; pin the clock before any Google service-account call, since the JWT assertion carries `iat`/`exp`; a route answers at most `times` requests when set, so retries and token refreshes are scriptable.

Amended 2026-12-01 (harness details, no change of decision): the `fake` line may carry `jwt_public_key`; requests carry `x-parity-call` and `x-parity-host`, which the fake records as `call` and `host` and leaves out of the logged headers; `POST /token` entries log `sig_ok`; unattributed entries fail the drain. rust/CONTRACT.md section 9 is the authoritative wording.

## ADR-014: Shape of the rust-anything unit crates
Status: superseded (2026-12-03) by the shipped workspace: the `rust/<unit>-rs` scaffolding crates are deleted, `rust/Cargo.toml` carries exactly the five shipped members, and every crate builds under the workspace lints. Historical text kept for the record.
Context: the first unit crate (`rust/errors-rs`) joined the cargo workspace. Its generated manifest enables serde_json features (`preserve_order`, `float_roundtrip`, `unbounded_depth`) that cargo then unifies into every workspace build, so the core would behave differently under `cargo test --workspace` than when built alone; it does not inherit the workspace lints (its generated bindings use `unsafe`); and ESLint lints its generated JavaScript (`pnpm lint` fails with 438 errors).
Decision: unit crates `rust/<unit>-rs` stay outside the cargo workspace (`exclude` in `rust/Cargo.toml`, each with its own lockfile) and are built, diffed and gated only by rust-anything; the workspace gates cover `rust/app`, `rust/harness`, `rust/ffi` and `rust/linux`. ESLint ignores `rust/**`. Each `port.rs` meets the core's lints when the lift folds it into `rust/app`.
Consequences: no feature or lint leakage between scaffolding and the shipped crates; the lift is where port code meets pedantic clippy.

## ADR-015: Fold unit ports into the core by hand
Status: superseded (2026-12-03): the folding finished. The core reads as its modules (`rust/app/src`: core, providers, settings, secrets, history, documents, quick_translate, http, error, types) with its tests in the same crate; there is no `ported/` layer and no per-unit `cases.jsonl` left. Historical text kept for the record.
Context: rust-anything's `app front-door`, `app wire` and `app lift` want their own `rust/app` crate (package named after package.json, Node shadows, kill switches) and refuse or overwrite our hand-built core (research/unit-wiring.md sections 1-5).
Decision: no tool command runs against `rust/app`. Each gated unit is folded by hand: its `port.rs` (and shared helpers such as `utf16.rs` once) moves to `rust/app/src/ported/<unit>.rs` under the core's lints; its `cases.jsonl` is copied to `rust/app/tests/cases/<unit>.jsonl` and replayed by a Rust test; the core maps the ports' `Result<_, String>` to `CoreError` at its edge. The unit crate stays gated and outside the workspace until the core's replay test covers its cases, and is deleted at cutover.
Consequences: a port exists twice between its review and its fold; each `port.rs` is frozen after its final review and folded once.

## ADR-016: Fix bugs found during the port
Status: accepted (2026-11-30, owner S19: "Fix bugs if any found. Even if the new app differ from the old one that's fine - you know what we are building.")
Context: ADR-012 ported shipped behavior bugs included. The owner wants the bugs fixed instead.
Decision: behavior that is clearly unintended (it contradicts the spec or PRD, loses or corrupts data, mislabels an error, ignores a setting, or leaves a control that does nothing) is fixed in the Rust core and the native apps, not reproduced. Every such fix is a recorded known difference in the parity proof: a `known-diffs` entry (unit layer) or a marked expected-difference case (contract and scenario layers) naming the bug and the fix, so the proof still shows everything else behaves the same. JavaScript quirks the native UIs cannot reach (prototype-chain lookups, untyped payloads) need not be reproduced where reproducing them costs code; where the code already reproduces them, it stays. Lone-surrogate text becomes U+FFFD (owner S18). The spec overlay still comes after cutover (owner S13).
Consequences: the list "After cutover" in MAP.md becomes the bug list to fix during the port, item by item, each with its recorded difference; the quick-translate overlay stays after cutover.
