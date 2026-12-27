# Systems & Blood Language Feasibility Report — APIResilience-X

**Agent:** AGENT B — SYSTEMS & BLOOD ENGINEER  
**Workspace:** `/home/tejas/APIResilience-X`  
**Date:** 2026-12-26  
**Verdict:** **NO-GO** on Blood for APIResilience-X core; **GO** on **Rust (`rustc 1.100.1` / `cargo 1.100.1`)** fallback architecture.

---

## 1. Executive Summary

- **[VERIFIED FACT]** There are two distinct programming language projects named "Blood" on GitHub:
  1. **`anomalyco/blood`** (`blood-lang.org`, MIT, 13,311 stars, `v0.0.23` released `2026-12-25`, active `dev` branch pushed `2026-12-26`) — the primary systems language with typed effects (`needs`/`fails`/`provide`), compile-time ownership checking without lifetimes, native/WASM targets, and a batteries-included monorepo (`std/`, `pkg/`).
  2. **`jkindrix/blood`** (Apache-2.0, 158 stars, pushed `2026-12-12`, 0 releases) — an experimental research compiler for algebraic effects with resumable continuations and Vale-style generational memory safety.
- **[TESTED RESULT]** Neither `blood` nor `bloodc` is installed on this Linux `x86_64` machine (`Ubuntu 24.04.5 LTS`, `glibc 2.39`), and Blood's required native linker (`Clang 16+`) and WASM linker (`wasm-ld`) are also absent (`NOT FOUND`).
- **[BLOCKER]** `anomalyco/blood` is explicitly **early pre-alpha** with **unaudited cryptography and TLS** (*"Do not use them in production"* per `pkg/http/README.md` and `.github/SECURITY.md`), **known ownership-checker soundness gaps**, and **no backward compatibility before 1.0**.
- **[RECOMMENDATION]** **NO-GO** for Blood as the core systems language of APIResilience-X. Adopt **Rust (`rustc 1.100.1`, `cargo 1.100.1`)**, which is already installed and verified alongside `gcc 13.3.0`, `sqlite3 3.45.1`, and `bubblewrap 0.9.0` (`bwrap`).

---

## 2. Local Environment & Toolchain Verification

All checks were executed directly on the host machine without installing any packages.

| Component | Check Command | Result / Version | Label |
| :--- | :--- | :--- | :--- |
| OS & Kernel | `uname -a` / `/etc/os-release` | Ubuntu 24.04.5 LTS (`x86_64`, Linux `7.0.0-44-generic`) | `TESTED RESULT` |
| CPU | `/proc/cpuinfo` | 12th Gen Intel Core i7-12650H (exceeds Haswell floor) | `TESTED RESULT` |
| `glibc` | `ldd --version` | GNU libc `2.39` (exceeds Blood's `2.27+` floor) | `TESTED RESULT` |
| Blood compiler | `command -v blood bloodc` | `NOT FOUND` | `TESTED RESULT` |
| Clang / LLVM | `command -v clang llvm-config llc` | `NOT FOUND` (Blood requires `Clang 16+` on Linux) | `TESTED RESULT` |
| `wasm-ld` | `command -v wasm-ld` | `NOT FOUND` (required for Blood `wasm32` links) | `TESTED RESULT` |
| Rust / Cargo | `rustc --version` / `cargo --version` | `rustc 1.100.1` (`2026-11-25`), `cargo 1.100.1` (`2026-11-05`) | `TESTED RESULT` |
| GCC | `gcc --version` | `gcc 13.3.0` (`Ubuntu 13.3.0-6ubuntu2~24.04.2`) | `TESTED RESULT` |
| SQLite CLI | `sqlite3 --version` | `3.45.1` (`64-bit`) | `TESTED RESULT` |
| Python / Node | `python3 --version` / `node --version` | `Python 3.12.3`, `Node v18.19.1`, `npm 9.2.0` | `TESTED RESULT` |
| Go | `command -v go` | `NOT FOUND` | `TESTED RESULT` |
| Sandbox runtimes | `command -v bwrap docker wasmtime wasmer` | `bubblewrap 0.9.0`, `Docker 29.1.3`; `wasmtime`/`wasmer` `NOT FOUND` | `TESTED RESULT` |

---

## 3. Blood Language Evaluation (`anomalyco/blood` & `jkindrix/blood`)

### 3.1 Repository Disambiguation & Maturity
- **[VERIFIED FACT]** `anomalyco/blood` is MIT-licensed, has 13,311 stars, publishes prebuilt tarballs (`v0.0.23` on `2026-12-25` for `linux-x86_64`, `linux-arm64`, `macos-arm64`, `windows-x86_64`), and is actively developed (`dev` branch pushed `2026-12-26`). However, its `README.md` states: *"We're not taking outside pull requests."*
- **[VERIFIED FACT]** `jkindrix/blood` (158 stars, Apache-2.0) has **zero** GitHub releases and is a self-hosting academic/research compiler; it lacks the HTTP/SQL/JSON stdlib ecosystem required by APIResilience-X and is unsuitable for production systems engineering.
- **[BLOCKER]** `anomalyco/blood` warns prominently in `README.md` and `.github/SECURITY.md`: *"Blood is early pre-alpha and will change a lot, with no backward compatibility before 1.0. The ownership checker has known gaps... still accepts some unsafe programs."*

### 3.2 Compiler Availability & Native Compilation on Linux
- **[VERIFIED FACT]** `anomalyco/blood` supports `linux-x64` (`x86_64-unknown-linux-gnu`) and `linux-arm64` (`aarch64-unknown-linux-gnu`) as CI-tested release targets (`docs/targets.md`), emitting `exe`, `cdylib`, `staticlib`, `dylib`, and `ir`.
- **[VERIFIED FACT]** On Linux `x86_64`, Blood requires `glibc 2.27+`, an Intel Haswell / AMD Zen CPU or newer, and **`Clang 16+`** for native linking (`README.md`).
- **[BLOCKER]** Neither `blood` nor `clang` is installed on the target development machine. Building Blood programs natively here would require installing both the Blood toolchain and `clang` (>= 16).

### 3.3 Core APIResilience-X Capability Assessment (in `anomalyco/blood`)

1. **HTTP Client, Mock/Proxy Server & TLS:**
   - **[VERIFIED FACT]** `pkg/http` implements HTTP/1.1 and HTTP/2 clients/servers, HPACK, routing (`@derive(http.Api)`), `ClientTimeout` (`connect_ms`, `headers_ms`, `idle_ms`, `total_ms`), `RedirectConfig`, `RetryConfig`, and `http.Client.Stub` for socketless testing (`pkg/http/README.md`).
   - **[BLOCKER]** `pkg/http/README.md` and `.github/SECURITY.md` explicitly state: *"The Blood TLS and cryptography used by `pkg/http` are early pre-alpha and unaudited. Do not use them in production. Their APIs will change."* `.github/SECURITY.md` recommends terminating TLS externally via Caddy, nginx, HAProxy, or Cloudflare—which does **not** solve outbound HTTPS probing/proxying to arbitrary external APIs where APIResilience-X acts as the TLS client.

2. **JSON Parsing, Schema Inference, Structural Diffing & Serialization:**
   - **[VERIFIED FACT]** `std/json` provides `@derive(std.Json)`, `std.json.Value` (DOM), `Cursor`, `Writer`, `std.FieldPatch`, and `std.JsonSchema` (`std/json/schema.blood`, emitting a Draft 2020-12 JSON Schema subset for statically derived types).
   - **[ASSUMPTION]** While `std/json` covers parsing and serialization well, runtime schema *inference* from arbitrary untyped JSON responses and structural JSON diffing would still require custom application-level implementation over `std.json.Value`.

3. **File I/O:**
   - **[VERIFIED FACT]** `std.sys.Fs` and `std.fs_ops` provide native file I/O with compile-time effect replacement (`provide { std.sys.MemFs }`) for deterministic testing (`README.md`).

4. **Concurrency:**
   - **[VERIFIED FACT]** `std.tasks` provides structured concurrency (`scope`, `scope(max_concurrency = N)`, `fork`, `all`, `race`, `race_ok`, `with_timeout`, `CancelToken`), OS-thread `PoolTasks`, `par_map`, `Channel`, `Mutex`, and `Atomic` (`docs/guide/concurrency.md`). On `wasm32`, `Tasks.width() == 1` (single-threaded cooperative execution).

5. **Embedded Database Support:**
   - **[VERIFIED FACT]** `pkg/bsqlite` is a pure-Blood SQLite 3 implementation (`0 unsafe`, WAL/DELETE journals, B-trees, FTS5) alongside `pkg/sql` (`pkg/bsqlite/README.md`).
   - **[VERIFIED FACT]** `bsqlite` has notable operational caveats: a `262,144`-frame WAL limit before `Error.ResourceLimit`, a stopped clock (`2026-12-15 16:00:00 UTC`) unless explicitly updated via `set_clock_wall_ns`, and a custom `bsqlite_*` C ABI (requiring `compat/` for `libsqlite3` parity).

6. **Sandboxed / Safe Adapter Execution:**
   - **[VERIFIED FACT]** `package.blood` `caps` (`[.Fs, .Net, ...]`) are **compile-time** dependency capability checks on Blood source packages, **not** a runtime sandbox for untrusted user adapters (`.github/SECURITY.md`: *"caps doesn't limit services that a caller passes in. `allow_ffi: true`... is not a sandbox."*).
   - **[VERIFIED FACT]** Blood compiles *to* `wasm32-unknown-unknown` and `wasm32-wasip1` (`docs/targets.md`), but its ecosystem does not ship a mature, audited in-process WebAssembly runtime/host for executing untrusted adapter modules.

### 3.4 Tooling & Ecosystem Limitations
- **[VERIFIED FACT]** **No central package registry:** `blood pkg` resolves only monorepo packages (`.Blood`) or direct Git URLs/tags/SHAs (`docs/guide/packages.md`).
- **[VERIFIED FACT]** **Incomplete LSP:** `blood lsp` supports diagnostics, hover, go-to-definition, symbols, and folding, but **lacks completion, rename, and find references** (`editors/README.md`).
- **[VERIFIED FACT]** **Limited debugger inspection:** LLDB debugging (`--dev --symbols`) cannot display `str`, tuples, enums (`Option`, `Result`), `std.Box`, or `Vec`/`Map` elements (`<not available>` or internal length fields only) (`editors/textmate/README.md`).
- **[VERIFIED FACT]** **FFI risk:** Linking C libraries requires `ffi` / `allow_ffi`, which bypasses capability isolation and runs with full process privileges (`.github/SECURITY.md`).

---

## 4. GO / NO-GO Verdict on Blood

| Criterion | Status | Rationale |
| :--- | :--- | :--- |
| Compiler & Linker Availability | **FAIL** | `blood` and `clang 16+` are not installed locally (`TESTED RESULT`). |
| Production TLS & Crypto | **FAIL (`BLOCKER`)** | Explicitly unaudited pre-alpha; unsafe for outbound HTTPS probing (`VERIFIED FACT`). |
| Language & ABI Stability | **FAIL (`BLOCKER`)** | Pre-alpha (`v0.0.23`), breaking changes expected, known ownership-checker soundness gaps (`VERIFIED FACT`). |
| Tooling (LSP, Debugger, Registry) | **FAIL** | No LSP completion/rename/refs, incomplete LLDB variable views, no package registry (`VERIFIED FACT`). |
| Core Stdlib Design (Effects, JSON, Tasks) | **PASS (Promising)** | Clean `provide` effect mocking, `std.tasks`, `std.json`, `bsqlite` (`VERIFIED FACT`). |

**Final Verdict:** **NO-GO** for Blood in APIResilience-X. Blood's typed-effect testing model is compelling, but its unaudited TLS, pre-alpha ownership checker gaps, missing local toolchain, and immature LSP/debugger/registry create unacceptable delivery and security risks for a network-facing API resilience tool.

---

## 5. Recommended Fallback Architecture (Verified Local Stack)

### 5.1 Core Language Selection: **Rust (`rustc 1.100.1` / `cargo 1.100.1`)**
- **[TESTED RESULT]** `rustc 1.100.1`, `cargo 1.100.1`, `gcc 13.3.0`, `sqlite3 3.45.1`, and `bubblewrap 0.9.0` are already installed and operational on this machine — **zero system package installations required**.
- **[RECOMMENDATION]** Build the APIResilience-X core engine as a native Rust workspace (`x86_64-unknown-linux-gnu`), with optional `python3 3.12.3` or `node v18.19.1` reserved strictly for auxiliary scripts/UI if needed.

### 5.2 Concrete Component Mapping

| APIResilience-X Requirement | Recommended Rust / Local Stack | Rationale & Notes | Label |
| :--- | :--- | :--- | :--- |
| **Native Linux Compilation** | `rustc 1.100.1` + `cargo 1.100.1` + `gcc 13.3.0` | Verified present; produces single static/native ELF binaries. | `TESTED RESULT` |
| **HTTP Client & Mock/Proxy Server** | `reqwest` + `hyper` / `axum` + `rustls` | Production-audited TLS 1.2/1.3 (`rustls` avoids OpenSSL C deps), per-phase timeouts, connection pooling, headers, status codes, streaming. | `RECOMMENDATION` |
| **JSON Parsing, Schema Inference & Diff** | `serde` + `serde_json` + `jsonschema` + custom structural diff over `serde_json::Value` | Industry-standard zero-copy/typed parsing plus dynamic `Value` AST for schema inference and structural drift detection. | `RECOMMENDATION` |
| **File I/O** | `std::fs` / `tokio::fs` | Reliable spec loading, atomic snapshot writes, and structured JSONL audit logs. | `RECOMMENDATION` |
| **Concurrency & Resilience** | `tokio` + `tokio::time::timeout` + `tokio::sync::Semaphore` | Bounded async probe execution, deterministic cancellation, exponential backoff with jitter. | `RECOMMENDATION` |
| **Embedded Database** | `rusqlite` (with `bundled` or system `sqlite3 3.45.1`) | Battle-tested ACID storage for endpoint fingerprints, schema snapshots, and audit logs. | `RECOMMENDATION` |
| **Sandboxed Adapter Execution** | **Primary:** `wasmtime` (Cargo crate, in-process WASI)<br>**Secondary:** `bwrap` (`bubblewrap 0.9.0`, verified installed) or deterministic transform DSL (e.g., `jmespath` / `cel-interpreter`) | `wasmtime` compiles via `cargo` without OS packages and enforces strict memory/CPU/capability limits; `bwrap` provides OS-level namespace isolation if subprocess adapters are needed. | `RECOMMENDATION` |
| **Tooling & Testing** | `cargo test`, `clippy`, `rustfmt`, `rust-analyzer` | Full LSP (completion, rename, references), mature LLDB/GDB support, and `crates.io` ecosystem. | `RECOMMENDATION` |

### 5.3 Implementation Guardrails
- **[RECOMMENDATION]** Avoid C-FFI-heavy TLS bindings (use `rustls` instead of `openssl-sys`) so builds remain self-contained with only `rustc`, `cargo`, and `gcc`.
- **[RECOMMENDATION]** Model external I/O (HTTP transport, clock, storage) behind lean Rust traits so unit/integration tests can inject deterministic mocks (achieving the same testability benefit as Blood's `provide` layers without Blood's pre-alpha risks).
