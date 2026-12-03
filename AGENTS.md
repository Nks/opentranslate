# AGENTS.md · OpenTranslate Desktop · Claude Code Configuration

File normative. Agents follow when reading, planning, implementing, testing, refactoring, documenting.

## Project Overview

**OpenTranslate Desktop**: MIT two-pane desktop translator. One Rust core (`rust/app`) serves two native apps: the SwiftUI/AppKit app on macOS 15 (`macos/`) through the UniFFI boundary (`rust/ffi`), and the GTK4 + libadwaita app on Linux (`rust/linux`) which links the core directly. Talks Google Cloud Translation + LibreTranslate. No server, desktop client only. No JavaScript and no web runtime in the apps, their tests, or their packages.

| Area             | Stack                                                                                                              |
|------------------|--------------------------------------------------------------------------------------------------------------------|
| Core             | `opentranslate-core` (rust/app): provider HTTP, settings, secrets vault, sqlite history, documents, language catalog, quick-translate grammar, error mapping |
| FFI              | `opentranslate-ffi` (rust/ffi): UniFFI 0.33 object + pure helpers, staticlib for the macOS app                      |
| Linux app        | `opentranslate-linux` (rust/linux): gtk4-rs 0.11 (feature `v4_6`) + libadwaita 0.9 (feature `v1_1`), GTK 4.6 / libadwaita 1.1 floor, Ubuntu 22.04 |
| macOS app        | `macos/`: SwiftUI (`@Observable` view models) + AppKit, Swift 6, XcodeGen project, arm64                            |
| Test support     | `opentranslate-fake-provider` (scripted translation server), `opentranslate-scenario-linux` (AT-SPI scenario runner) |
| Language         | Rust 1.100.1 pinned (`rust/rust-toolchain.toml`, edition 2024), Swift 6.0 (`macos/project.yml`)                     |
| State            | Core owns all shared state; app view models and controllers mirror it                                               |
| Storage          | rusqlite bundled SQLite (history), JSON files (settings, secret metadata), keyring (macOS Keychain, freedesktop Secret Service) |
| Global shortcuts | macOS: `NSEvent` global monitor; Linux: X11 RECORD (`x11rb`); Wayland shows the chord unavailable with the reason   |
| Packaging        | macOS dmg via `macos/Scripts/build-dmg.sh` (ad-hoc signed, arm64); Linux deb + AppImage via `rust/packaging/linux` on Ubuntu 22.04 |
| Tests            | `cargo test --workspace`, Swift unit tests via `xcodebuild`, AT-SPI scenario groups, macOS XCUITest (GitHub Actions only) |
| Lints            | rustfmt (`cargo fmt --all -- --check`), clippy `all` + `pedantic` workspace lints, `unsafe_code = "forbid"`         |
| Branching        | gitflow, feature branches off `develop`; the native rewrite lands on `feature/rust-next`, one final PR into `develop` |
| Workflow         | TDD, failing test first, then code, then refactor                                                                   |

Providers: **Google Cloud Translation**, **LibreTranslate**. No third provider unless `AGENTS.md` amended.

## Project Structure

```
rust/                 cargo workspace: members app, ffi, linux, scenario-linux, fake-provider (rust/Cargo.toml)
  app/                opentranslate-core: core/ providers/ settings/ secrets/ history/ documents/
                      quick_translate/ http/ error/ types/ deps.rs data_file.rs
  ffi/                opentranslate-ffi: UniFFI surface for macOS (object.rs records.rs convert/ runtime.rs)
  linux/              opentranslate-linux: GTK4 + libadwaita app (model/ settings/ history/ documents/
                      quick_translate/ tray/ a11y/ widgets.rs windows.rs)
  scenario-linux/     opentranslate-scenario-linux: AT-SPI runner (starts its own Xvfb, dbus, fake provider)
  fake-provider/      opentranslate-fake-provider: scripted translation server for tests
  packaging/linux/    build-deb.sh build-appimage.sh appimage-libraries.sh linux-package-common.sh
  docker/dev.Dockerfile · rust-toolchain.toml · CONTRACT.md DECISIONS.md · research/
macos/                project.yml (XcodeGen; the .xcodeproj is generated, not committed)
  OpenTranslate/      App/ Bridge/ ViewModel/ Views/ Info.plist
  OpenTranslateTests/ OpenTranslateUITests/ Resources/
  Scripts/            bootstrap.sh build-core.sh build-dmg.sh
tests/parity/         scenarios/ (main settings history documents quick-translate window .json)
                      scenario-runner/ (bindings/linux.json, fixtures/) · results/
docs/                 opentranslate-desktop-spec.md (SoT #2)  opentranslate-desktop-prd.md (SoT #3)
                      architecture.md packaging.md security.md threat-model.md install.md apple-signing.md
                      rust-next/ (STATE.md ledger, MEMORY.md owner statements, report/)  providers/ self-hosting/
.github/              workflows (ci.yml package.yml release.yml security-scan.yml)
                      actions/linux-native-deps/ scripts/check-workflows.sh
.claude/  .claude-flow/  .mcp.json     # claude-flow / RuFlo (DO NOT TOUCH)
docker-compose.yml  LICENSE  CHANGELOG.md  README.md  AGENTS.md (CLAUDE.md is a symlink to it)
```

`rust/app` modules: `core` (orchestration, injected deps), `providers` (google, libretranslate, registry, contract), `settings`, `secrets`, `history`, `documents`, `quick_translate`, `http`, `error`, `types`. `rust/linux`: tray via StatusNotifierItem (`ksni`), `a11y` carries the accessibility identifiers the scenario bindings read.

### FFI Surface (`rust/ffi/src/object.rs`, the one core boundary on macOS)

| Surface                | Members                                                                                                              |
|------------------------|----------------------------------------------------------------------------------------------------------------------|
| `CoreObject` constructor | `new(data_dir, events)`, `events` implements the core's `CoreEvents` callback interface; tests use `new_with_test_vault` (feature `test-vault`) |
| sync methods           | `providers_list`, `translate_cancel`, `document_reveal_target`, `settings_write_block`, `window_close_decision`      |
| async methods (tokio)  | `settings_get/update/reset`, `pick_credentials_file`, `secrets_set`, `secrets_test`, `history_add/list/search/delete/clear/toggle`, `provider_switch`, `provider_check`, `language_list`, `translate`, `detect`, `document_status/select/drop/translate` |
| free functions (`rust/ffi/src/lib.rs`) | `app_get_version`, `app_get_platform`, `format_error`, `error_category_label`, `parse_quick_translate_shortcut`, `validate_quick_translate_shortcut`, `format_shortcut_for_display` |

The Linux app needs no boundary: `opentranslate-linux` links `opentranslate-core` directly. No function returns a stored secret: `secrets_set` and `secrets_test` take a secret and report status and presence only; a get-secret does not exist and will not exist.

### Conventions

- Rust edition 2024; clippy `all` + `pedantic` clean under the workspace lints; `unsafe_code` forbidden; no `unwrap`, `expect` or `panic!` outside tests, return the error.
- Swift 6 with `@Observable` view models; errors surface as typed notices.
- One responsibility per file. Views render; view models and controllers coordinate; core services own side-effects.
- Provider responses normalize to core types before reaching UI.
- New provider feature = (1) core contract entry, (2) adapter, (3) capability report, (4) tests, (5) doc update.
- Run the cargo gates below before every commit. Curly braces always.

## Build, Test & Dev

The cargo gates run on Linux (CI `rust` job on ubuntu-22.04, mirrored by the homelab container). The macOS build and unit tests run on macOS with Xcode 16.4. The macOS UI tests run only on GitHub Actions, never on the owner's Mac.

```bash
# Rust gates, from rust/:
rustup show                                            # selects the pinned 1.100.1
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p opentranslate-linux --release

# Linux app, dev (needs libgtk-4 and libadwaita-1 at runtime), from rust/:
cargo run -p opentranslate-linux

# Linux scenario groups, from the repo root, after building the release binaries:
cargo build --release -p opentranslate-linux -p opentranslate-scenario-linux -p opentranslate-fake-provider   # from rust/
./rust/target/release/opentranslate-scenario-linux run --root . --group main --results tests/parity/results/main-linux.json
# groups: main settings history documents quick-translate window

# macOS (prerequisites: brew install xcodegen; rustup target add aarch64-apple-darwin):
bash macos/Scripts/bootstrap.sh
xcodebuild -project macos/OpenTranslate.xcodeproj -scheme OpenTranslate -configuration Release -derivedDataPath build build
xcodebuild test -project macos/OpenTranslate.xcodeproj -scheme OpenTranslate -only-testing:OpenTranslateTests -destination 'platform=macOS'

# Workflow policy check (first CI step):
bash .github/scripts/check-workflows.sh .github

# Packaging:
bash rust/packaging/linux/build-deb.sh        # deb into rust/packaging/linux/out (Ubuntu 22.04, non-root)
bash rust/packaging/linux/build-appimage.sh   # AppImage into rust/packaging/linux/out
bash macos/Scripts/build-dmg.sh               # arm64 dmg, ad-hoc signed, into macos/build/dmg
```

ALWAYS `cargo test --workspace` after code changes, plus the scenario group covering the flow. ALWAYS `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets -- -D warnings` before commit. macOS changes also build and pass `OpenTranslateTests` on Xcode 16.4; the GitHub Actions run of a macOS change is the gate of record. The scenario runner and every smoke run start and stop their own Xvfb, dbus session and fake provider inside the one command that uses them; nothing outlives its command.

## Source of Truth

Conflict order: 1. `AGENTS.md` · 2. `docs/opentranslate-desktop-spec.md` · 3. `docs/opentranslate-desktop-prd.md` · 4. repo code · 5. implementation convenience. Implementation convenience vs architecture/security → architecture + security win.

---

## Mandatory Workflow — HARD CONSTRAINT

**claude-flow MANDATORY for ALL ongoing work. Non-negotiable.**

**Claude is the MANAGER, never the EXECUTOR.** Every non-trivial implementation, refactor, bugfix, test write, security audit, or doc rewrite routes through Agent tool subagents.

**Main thread MAY**: read files for context; run validation (`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `git status`); spawn agents; review agent results; ask user clarifying questions (`AskUserQuestion`); edit trivial fixes (≤5 lines, no logic); update `docs/rust-next/STATE.md` / task tracking.

**Main thread MUST NOT**: implement features; refactor multi-file changes; write tests; commit/push feature work; do hunk-splitting; write provider adapters; write UI components. All of those → spawned agents.

### Daemon

`.mcp.json` provisions claude-flow `v3` mode, `hierarchical-mesh` topology, 15 agents, hybrid memory, hooks enabled. Boot: `npx @claude-flow/cli@latest daemon start`. Heal: `npx @claude-flow/cli@latest doctor --fix`.

### The Loop — 7 steps, every task

1. **Plan.** `memory_search_unified` for prior decisions/patterns. Produce explicit file list + acceptance criteria. `hooks_pre-task` to register.
2. **Analyze.** Read relevant code. Surface design tradeoffs + architectural constraints.
3. **Ask.** Clarifying questions to user via `AskUserQuestion` BEFORE writing code — scope, error categories, UX behavior, persistence semantics, security tradeoffs.
4. **Code.** Spawn `coder` Agent (`run_in_background: true`). Provide: full file ownership list, acceptance tests, file-size cap (≤500 lines), DRY/SOLID/Clean Architecture expectations, no-comments policy, test layer required.
5. **Review code.** Spawn `reviewer` Agent on the diff. Check against AGENTS.md rules — security boundary, layering, DRY/SOLID, comment density, file size.
6. **Review security.** Spawn `security-auditor` (or `security-architect`) Agent + `aidefence_scan` on the diff. Audit FFI surface, file paths, credentials, redaction.
7. **Fix.** Spawn fix `coder` Agent for combined reviewer + security findings. Loop steps 4–7 until both reviewer and security report clean.

After loop closes: `hooks_post-task` + `memory_store` learnings.

### Concurrency: 1 MESSAGE = ALL RELATED OPERATIONS

- All Agent calls + tool calls in single message when independent (parallel).
- `run_in_background: true` for all Agent calls. After spawn, STOP — no poll, no status-check.
- Trust agents to return. Never poll status repeatedly.
- Batch all file reads/writes/edits/Bash in ONE message.

---

## RuFlo / claude-flow Tooling Reference

### Project Config

| Setting    | Value             |
|------------|-------------------|
| Topology   | hierarchical-mesh |
| Max agents | 15                |
| Memory     | hybrid            |
| HNSW       | enabled           |
| Neural     | enabled           |
| Consensus  | raft              |

### 3-Tier Model Routing (ADR-026)

| Tier | Handler              | Latency | Cost         | Use Cases                                                |
|------|----------------------|---------|--------------|----------------------------------------------------------|
| 1    | Agent Booster (WASM) | <1ms    | $0           | Trivial transforms (var→const, add types) — Skip LLM     |
| 2    | Haiku                | ~500ms  | $0.0002      | Simple tasks, low complexity (<30%)                      |
| 3    | Sonnet / Opus        | 2-5s    | $0.003-0.015 | Complex reasoning, architecture, security (>30%)         |

Tier 1: Edit tool directly. No LLM agent.

### Swarm Configuration & Anti-Drift

- ALWAYS hierarchical topology for coding swarms.
- maxAgents 6–8 for tight coordination on focused work; full 15 for broad refactors.
- `specialized` strategy for clear role boundaries.
- `raft` consensus for hive-mind (leader maintains authoritative state).
- Frequent checkpoints via `post-task` hooks.
- Shared memory namespace across all agents.

```bash
npx @claude-flow/cli@latest swarm init --topology hierarchical --max-agents 8 --strategy specialized
```

### V3 CLI Commands

| Command     | Subcommands | Description                              |
|-------------|-------------|------------------------------------------|
| `init`      | 4           | Project initialization                   |
| `agent`     | 8           | Agent lifecycle management               |
| `swarm`     | 6           | Multi-agent swarm coordination           |
| `memory`    | 11          | AgentDB memory with HNSW search          |
| `task`      | 6           | Task creation and lifecycle              |
| `session`   | 7           | Session state management                 |
| `hooks`     | 17          | Self-learning hooks + 12 workers         |
| `hive-mind` | 6           | Byzantine fault-tolerant consensus       |

```bash
npx @claude-flow/cli@latest init --wizard
npx @claude-flow/cli@latest agent spawn -t coder --name translator-coder
npx @claude-flow/cli@latest swarm init --v3-mode
npx @claude-flow/cli@latest memory search --query "provider adapter error mapping"
npx @claude-flow/cli@latest doctor --fix
```

### Available Agents (16 roles + custom)

| Group              | Agents                                                                        |
|--------------------|-------------------------------------------------------------------------------|
| Core development   | `coder`, `reviewer`, `tester`, `planner`, `researcher`                        |
| Specialized        | `security-architect`, `security-auditor`, `memory-specialist`, `performance-engineer` |
| Coordination       | `hierarchical-coordinator`, `mesh-coordinator`, `adaptive-coordinator`        |
| GitHub             | `pr-manager`, `code-review-swarm`, `issue-tracker`, `release-manager`         |

Any string usable as custom agent type — above are typed roles with specialized behavior.

### Memory & Vector Search

| MCP tool                | Description                                                  |
|-------------------------|--------------------------------------------------------------|
| `memory_store`          | Store value with ONNX 384-dim vector embedding               |
| `memory_search`         | Semantic vector search by query                              |
| `memory_retrieve`       | Get entry by key                                             |
| `memory_list`           | List entries in namespace                                    |
| `memory_delete`         | Delete entry                                                 |
| `memory_import_claude`  | Import Claude Code memories into AgentDB                     |
| `memory_search_unified` | Search across ALL namespaces (Claude + AgentDB + patterns)   |
| `memory_bridge_status`  | Show bridge health, vectors, SONA, intelligence              |

```bash
npx @claude-flow/cli@latest memory store \
  --key "pattern-provider-error-map" \
  --value "Google 401 → AUTH; LibreTranslate 429 → RATE_LIMITED" \
  --namespace translator/providers
npx @claude-flow/cli@latest memory search --query "history store boundary mock"
node .claude/helpers/auto-memory-hook.mjs import-all
```

Store decisions affecting `docs/rust-next/STATE.md` (phase, branch, deferred items) and `docs/architecture.md`. Claude Code auto-memory files (`~/.claude/projects/*/memory/*.md`) auto-import into AgentDB with ONNX vector embeddings on session start; use `memory_search_unified` to search both.

### Key MCP tools (314 available — ToolSearch to discover)

| Category         | Tools                                                                | Purpose                                            |
|------------------|----------------------------------------------------------------------|----------------------------------------------------|
| Memory           | `memory_store`, `memory_search`, `memory_search_unified`             | Store/search with ONNX vector embeddings           |
| Claude bridge    | `memory_import_claude`, `memory_bridge_status`                       | Import Claude memories into AgentDB                |
| Swarm            | `swarm_init`, `swarm_status`, `swarm_health`                         | Multi-agent coordination                           |
| Agents           | `agent_spawn`, `agent_list`, `agent_status`                          | Agent lifecycle                                    |
| Hive-mind        | `hive-mind_init`, `hive-mind_spawn`, `hive-mind_consensus`           | Byzantine/Raft consensus                           |
| Hooks            | `hooks_route`, `hooks_session-start`, `hooks_post-task`              | Task routing + learning                            |
| Workers          | `hooks_worker-list`, `hooks_worker-dispatch`                         | 12 background workers                              |
| Security         | `aidefence_scan`, `aidefence_is_safe`                                | Prompt injection + secret detection                |
| Intelligence     | `hooks_intelligence`, `neural_status`                                | Pattern learning + SONA                            |

### Swarm capabilities

- **Topologies**: hierarchical (anti-drift), mesh, ring, star, adaptive.
- **Consensus**: Raft (leader-based), Byzantine (PBFT), Gossip (eventual).
- **Hive-Mind**: queen-led coordination — spawn, broadcast, consensus voting, shared memory.
- **12 background workers**: audit, optimize, testgaps, map, deepdive, document, refactor, benchmark, ultralearn, consolidate, predict, preload.

### Memory capabilities

- **ONNX embeddings**: all-MiniLM-L6-v2, 384 dim — real neural vectors.
- **DiskANN**: SSD-friendly vector search (8000× faster insert than HNSW, perfect recall at 1K).
- **sql.js**: cross-platform SQLite (WASM, no native compile).
- **Claude Code bridge**: auto-imports MEMORY.md files on session start.
- **Unified search**: `memory_search_unified` searches Claude memories + AgentDB + patterns.
- **SONA learning**: trajectory recording → pattern extraction → file persistence.

### Discover tools / quick setup

```
ToolSearch("memory search")  → memory_store, memory_search, memory_search_unified
ToolSearch("swarm")          → swarm_init, swarm_status, swarm_health, swarm_shutdown
ToolSearch("hive consensus") → hive-mind_consensus, hive-mind_status
ToolSearch("+aidefence")     → aidefence_scan, aidefence_is_safe, aidefence_has_pii
```

```bash
claude mcp add claude-flow -- npx -y @claude-flow/cli@latest
npx @claude-flow/cli@latest daemon start
npx @claude-flow/cli@latest doctor --fix
```

### Claude Code vs MCP tools

- **Claude Code Agent tool** = EXECUTION: agents, file ops, code generation, git.
- **MCP tools** (via ToolSearch) = COORDINATION: swarm, memory, hooks, routing, hive-mind.
- **CLI commands** (via Bash) = same tools, terminal output.
- Use `ToolSearch("keyword")` to discover MCP tools before assuming unavailable.
- Never use claude-flow as executor for file writes or shell commands — Claude Code tools (Edit, Write, Bash) do that.

---

## Engineering Principles — Enforced Every Step

Reviewer + security-auditor MUST fail the loop on violation.

1. **DRY.** Provider logic, error mapping, capability checks, language normalization — each exists once. Two places same thing → extract.
2. **SOLID.** Single responsibility per module/class/composable. Open/closed (adding provider must not edit existing adapters). Liskov (every adapter satisfies the core contract identically; UI never branches on provider id in main path). Interface segregation (narrow UniFFI surface: one exported object plus the pure helpers; narrow service ports). Dependency inversion (FFI and apps depend on core contracts, not concrete adapters).
3. **Clean Architecture.** Layers: core (`rust/app`) ⟵ boundary (`rust/ffi` for macOS, direct link for Linux) ⟵ app UIs (`macos/`, `rust/linux`). The core knows nothing of any UI; the UIs know nothing of provider HTTP. Inner layers never reference outer layers. Adapters depend on `rust/app/src/providers/contract.rs`, never vice versa.
4. **One responsibility per file. Files ≤500 lines** hard cap. Split before crossing 400.
5. **Explicit over magic.** Explicit types, error categories, state transitions, capability checks. No clever inference.
6. **No fake capabilities.** Provider lacks feature → UI shows disabled with clear reason. Never emulate support.
7. **Tests first, tests always.** TDD. Boundary mocks (mock the injected `Clock`, `IdSource`, `Clipboard` traits and the secret backend, not the OS keyring). E2E covers reality.

---

## Code Style — NO Comments

**Code self-documenting. No comments.** Function and variable names carry intent.

**Allowed exceptions (rare)**: (a) JSDoc/TSDoc on PUBLIC exported APIs of shared modules where consumer cannot read the implementation; (b) single-line WHY note where reason non-obvious and would surprise a future reader, e.g. `// ephemeral is reported because a missing system keychain must show a note under the key field, not an error`.

**Forbidden**: WHAT comments (code shows what); task-reference comments (`// for B-017`, `// added for issue #42`); section banners (`// === Validation ===`); commented-out code; "stub" comments; narration of next line.

**Reviewer enforcement**: every PR diff passes comment-density review. Hunk adding >2 non-JSDoc comment lines → reviewer must justify each or remove. **Rename, extract a function, or introduce a typed enum INSTEAD OF leaving a comment.**

---

## Response Style — Ultra Caveman (Strengthened)

All user-facing text ultra-caveman by default. No drift across turns. No "in summary", "to recap", trailing paragraphs.

**Drop**: articles (`a`/`an`/`the`); filler (`just`, `really`, `basically`, `actually`, `simply`); pleasantries (`sure`, `certainly`, `happy to`, `I'll help`, `let me`); hedging (`might`, `could`, `perhaps`, `I think`); connective fluff (`however`, `furthermore`, `additionally`); subjects when implied; trailing summaries of tool output. Verbs imperative. Fragments preferred.

**Pattern**: `[thing] [action] [reason]. [next step].`

- Not: "I'll go ahead and update the config file because the linter is complaining about the missing trailing comma."
- Yes: "Lint fail: missing trailing comma. Fix config."

**Shortest words**: `fix` not `implement solution for`; `big` not `extensive`; `use` not `utilize`; `run` not `execute`; `add` not `incorporate`.

**Drop caveman only for**: security warnings; irreversible-action confirmations; multi-step lists where order matters; user asks "explain" / "clarify" / repeats; commit messages, PR bodies, code, error strings quoted verbatim. **Resume caveman immediately after cleartext section ends.**

**End-of-turn = one fragment**: `[result] [next step].` Period. Nothing else. Tables OK, markdown OK, code blocks unchanged.

---

## Behavioral Rules (Always Enforced)

- **MANDATORY: all ongoing work routes through Claude Flow.** No ad-hoc direct implementation. Non-negotiable.
- DO NOT modify `.claude/`, `.claude-flow/`, `.mcp.json` — RuFlo config, leave 100% as-is.
- Do what asked; nothing more, nothing less.
- NEVER create files unless absolutely necessary. Prefer editing existing.
- NEVER proactively create documentation (`*.md`, README) unless explicitly requested.
- NEVER save working files / tests / mds to repo root. Use `rust/`, `macos/`, `docs/`, `tests/`.
- ALWAYS read file before editing.
- NEVER commit secrets, credentials, or `.env` files.
- NEVER commit without explicit user approval.
- NEVER add `Co-Authored-By: claude-*` or AI attribution lines to commits/PRs.
- After spawn swarm, STOP — no poll. Trust agents to return.
- Honor `[INTELLIGENCE]` pattern suggestions in `system-reminder` tags before starting.

---

## Product Boundary

In scope: text translation, source auto-detect, target selection, provider switching, quick-translate via global shortcut, local history, document translation **only when** active provider supports, local settings + credentials, packaging for macOS / Linux.

Out of scope (without explicit spec amendment): OCR, speech, browser extension, cloud account system, sync, team/admin tooling, enterprise provider-specific features in common UI, embedded translation engines.

Repo does **not** build, bundle, fork, embed, redistribute translation server.

---

## Architecture · Mandatory Layering

- **Rust core (`rust/app`)**: provider HTTP, settings read/write, secrets vault over the OS keyring, sqlite history, document screening/transfer/atomic write, language catalog, quick-translate grammar and orchestration, error mapping, all shared state.
- **FFI boundary (`rust/ffi`)**: the single UniFFI `CoreObject` plus pure helpers over tokio. Exposes only the surface table above. No secret crosses it.
- **Linux app (`rust/linux`)**: GTK4 + libadwaita UI, links the core directly. Tray via StatusNotifierItem (`ksni`); global chord via X11 RECORD; Wayland shows the shortcut unavailable with the reason.
- **macOS app (`macos/`)**: SwiftUI/AppKit UI over the FFI (`macos/OpenTranslate/Bridge` wraps `CoreObject`; `@Observable` view models). Menu-bar tray (`MenuBarController`), global chord via `NSEvent` global monitor, Accessibility permission handled once per owner rule R20.
- **Test infra (`rust/fake-provider`, `rust/scenario-linux`, `macos/OpenTranslateUITests`)**: scripted provider, AT-SPI scenarios, XCUITest suite.

**Forbidden shortcuts**: call provider APIs from an app UI layer; store provider secrets in app state or pass them back over FFI; duplicate provider logic inside UI; hardcode language lists in UI; hardcode document-translation support without capability check; add `unsafe` code or a new dependency without amending this file.

---

## Security Rules (mandatory, non-negotiable)

1. Each app runs with the least platform privileges it needs; sandbox where the platform allows.
2. Credentials read + used only in the core, stored in the OS vault through the keyring crate: macOS Keychain, freedesktop Secret Service on Linux. With no system keychain the core keeps a secret in memory only until the app quits and never writes it to disk. No app layer or view model ever holds a provider secret.
3. No get-secret exists or will exist: `secrets_set` and `secrets_test` take a secret and report status and presence only; nothing returns stored secret material across FFI or to a UI.
4. Logs redact secrets and (by default) translation content.
5. Clipboard read only after explicit quick-translate invocation.
6. No hidden telemetry.
7. Validate user input + FFI payloads at the boundary with the core's typed serde records. Screen and sanitize file paths in the core before any read, write or reveal.

Code change weakens these → rejected.

---

## Provider Rules

Every adapter implements the core contract (`rust/app/src/providers/contract.rs`): health check, language discovery, source-language detection, text translation, document-translation capability check, document translation only when supported, structured capability reporting.

- **Google Cloud Translation**: dedicated module (`rust/app/src/providers/google`), service-account JSON or v2 API key, credential files read and validated in the core, normalize responses, map errors to shared categories.
- **LibreTranslate**: configurable endpoint (`rust/app/src/providers/libretranslate`), optional API key, validate endpoint shape, capability-gate document translation, no assume parity between deployments.
- **Capability**: feature available only when: (1) config valid, (2) provider reports/demonstrates support, (3) app capability model marks enabled.

Provider HTTP runs only in the core; neither app talks to a provider directly.

---

## UI / UX · State · History · Document · Language · Error

**UI / UX.** Two-pane translator workflow, native on each platform: macOS follows Apple's Human Interface Guidelines (standard SwiftUI controls and layouts, system fonts and colors, SF Symbols, native empty states); Linux follows the GNOME HIG with libadwaita 1.1 (AdwHeaderBar, boxed lists, AdwStatusPage, symbolic icons, standard spacing). Nothing fancy or custom-drawn, but tidy and consistent. Not pixel-clone of any vendor. Preserve: two-pane flow, immediate translation, minimal-friction copy, visible provider selector, visible source/target language controls, quick-translate, local history access, clear disabled states, accessibility identifiers. Avoid: multi-step form flows, provider-specific UI branches in main path, low-value controls, hidden critical state.

**State.** Business logic out of presentation: views render, view models and the core hold behavior. Normalize provider responses before UI consumption. Persist only required. Separate sensitive config from standard UI settings (OS vault vs settings file). Latest translation request wins state; cancel stale in-flight requests.

**History.** Local only, bundled sqlite. Successful text translation creates entry: source, translation, source lang, target lang, provider, timestamp. Clear, disable, reopen-into-editor supported. No cloud sync. Settings and history from the earlier build are read with plain native parsing: a missing or wrong field gets its default.

**Document translation.** UI reflects real provider capability. Unsupported = disabled, not faked. File screening, transfer and atomic write in the core; the apps only pick and reveal. No transform provider-returned files unless spec requires. Preserve original content boundaries.

**Language.** No hardcode supported languages. Fetch via adapter. Normalize to shared structures. Reset selection safely if invalid after provider switch.

**Error handling.** Normalize all failures into explicit shared categories: network unavailable, endpoint unreachable, TLS/cert, auth, unsupported language, unsupported document type, quota exceeded, rate limited, invalid provider response, internal app error. Never let raw provider errors reach a UI. UI receives normalized, typed, user-displayable errors only (core `ErrorCategory` + formatter).

---

## Testing Rules

| Layer              | Required for                                                                                                                                  |
|--------------------|-----------------------------------------------------------------------------------------------------------------------------------------------|
| Rust unit + integration (`cargo test --workspace`) | core: provider adapters, normalization, error mappers, settings store, history store, secret vault, capability checks; FFI conversions       |
| Swift unit tests (`xcodebuild`, `OpenTranslateTests`) | macOS view models, bridge, settings slices, quick-translate controller, tray; fake core, hostless                                                |
| Linux scenario groups (`opentranslate-scenario-linux`, AT-SPI, `tests/parity/scenarios/`) | the GTK app end to end against the fake provider: main, settings, history, documents, quick-translate, window                                |
| macOS XCUITest (`OpenTranslateUITests`, GitHub Actions only) | macOS UI scenarios driven by plain platform accessibility against the fake provider                                                            |

No mark untested code complete. No remove tests to make builds pass. No weaken assertions to hide regressions. Tests mock the injected traits and the secret backend, never the real keychain, Secret Service, user data directory, clipboard or session bus; the scenario runner drives the real app in its own throwaway lane.

---

## Code Quality

Rust edition 2024; clippy `all` + `pedantic` clean under the workspace lints; `unsafe_code` forbidden workspace-wide. Swift 6. No new dependency without amending this file. Small modules, explicit responsibility. No duplicated provider logic. Views render and interact, that is all. Side effects centralized in core services; app layers stay declarative. Typed errors end to end: no `unwrap`, `expect` or `panic!` outside tests, return the error. Composition over inheritance. Predictable data flow over hidden convenience.

Hard rules from past feedback:

- No silent error swallowing: every failed `Result` propagates or surfaces through the on-screen typed notice.
- Explicit types on every public core API and every Swift model boundary.
- Curly braces on every `if/else/for/while` body.
- No one-char var names (`event`, `index`, not `e`, `i`).
- GTK: standard libadwaita controls within the GTK 4.6 / libadwaita 1.1 floor; CI fails any higher `v4_*` or `v1_*` feature in the dependency graph.
- SwiftUI: standard controls, system fonts and colors, SF Symbols per Apple's HIG.
- Accessibility identifiers are product surface: the scenario bindings (`tests/parity/scenario-runner/bindings/linux.json`) read them, keep them stable.
- Inject the clock and ids instead of sleeping on wall time; runs stay reproducible.

---

## Repository Change Rules

Keep directory structure coherent. Update docs when behavior changes. Update tests with code changes. Avoid unrelated refactors in feature work. Keep commits scoped. **Update `docs/rust-next/STATE.md` after each phase/iteration** when status, branch, tests, decisions, deferred items change.

Architectural deviation → document why current architecture insufficient, what boundary changes required, what new risks introduced.

---

## Forbidden Changes (without explicit approval)

1. Telemetry. 2. Cloud sync. 3. Server code in this repo. 4. OCR / voice. 5. Browser extension. 6. Third provider beyond Google + LibreTranslate. 7. Weaken security settings. 8. Change license away from MIT. 9. Direct UI-layer network calls to providers. 10. Persistent logging of translation content by default. 11. JavaScript or any web runtime in the apps, their tests, or their packages.

---

## Preferred Implementation Order

New top-level work: (1) core types + provider contract entry, (2) core service behavior (settings, secrets, history, documents, quick-translate), (3) provider adapters, (4) the FFI surface or core API the UIs need, (5) Linux screen (GTK widgets + model), (6) macOS screen (SwiftUI views + view model + bridge), (7) scenario groups and unit tests on both platforms, (8) packaging steps (deb / AppImage / dmg), (9) docs and ledger updates.

---

## Definition of Done

1. Implementation matches spec. 2. Architecture boundaries intact. 3. Security rules preserved. 4. Code typed; rustfmt clean; clippy `all` + `pedantic` clean. 5. Tests added/updated (Rust unit + integration, Swift where touched, scenario group covering the flow). 6. Docs updated where needed. 7. No fake capabilities exposed. 8. No unrelated regressions. 9. Loop completed (coder + reviewer + security all green). 10. `docs/rust-next/STATE.md` reflects current phase. 11. cargo gates green on Linux; macOS changes green on GitHub Actions CI.

---

## Final Rule

Uncertainty → choose path that best preserves, in this order:

1. Security
2. Product scope
3. Provider-neutral UX
4. Maintainability
5. Honesty of capability reporting

No optimize for speed at cost of architecture, security, product integrity.
