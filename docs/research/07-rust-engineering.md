# Rust engineering practice: workspace, tooling, testing, UI

Research date: 2026-12-25. Scope: native Windows, Linux, macOS and Android clients plus a relay server. No browser. Development on Windows.

**How to read this.** `[F]` = read in the linked source, or in the crates.io API on the research date. `[M]` = measured on a Windows 11 development machine (16 threads, Rust 1.93.1, one run each, throwaway projects). `[I]` = inference or engineering judgement. `[S]` = seen only in a search result, page not opened. Confidence is High, Medium or Low.

## Key findings

1. **Build the protocol sans-IO.** Time, randomness, network and storage become inputs. It is the design that makes TDD, model tests, fuzzing and lossy-link simulation cheap, and it matters most here because LoRa, Tor and a mixnet differ mainly in delay, loss and size. Precedents: quinn-proto, str0m, Matrix's crypto crate. Confidence: High.
2. **One gate, one command.** Put the check list in `cargo xtask`; lefthook and CI both call it. matrix-rust-sdk does this today. Keep xtask's dependencies small: a clap-based xtask took 23 s to build clean, an xflags-based one 3 s `[M]`. Confidence: High.
3. **Cargo now has a native dependency cooldown (1.100+)**. In August 2026 attackers published malicious versions of `arrayref`, `internment` and `append-only-vec`, live for 86 to 107 minutes. A 7-day cooldown would have hidden them from new resolutions. Turn it on from the first commit. Confidence: High.
4. **Path trimming for reproducible builds became stable in Rust 1.101.0** (2026-12-24, one day before this research). Useful, but too new to rely on without testing. Confidence: High on the fact.
5. **Most of the stack runs on Windows; four parts do not.** Kani, AFL, Shadow and (in practice) Tor test networks need Linux or WSL2. Miri works best on Windows when it targets Linux. Confidence: High, except chutney (Medium).
6. **No Rust UI toolkit is strong on everything.** Slint's Android text input improved a lot in 2026, but its Android backend has no screen-reader integration that I could find in the source. Tauri gets text input and accessibility from the system webview, at the price of a browser engine in the attack surface. The proven messenger pattern is a shared Rust core with native Android UI (Element X, Signal). Confidence: Medium.
7. **Gitleaks is feature-complete**; its author has moved to Betterleaks. Confidence: High.
8. **Keep agent instruction files short and enforce rules with tools.** The best study found no significant gain in task success and about 20% more cost. Repository overviews did not help; specific instructions were followed. Confidence: Medium, because studies disagree on cost.

---

## 1. Baseline: Rust version, edition, resolver, lints

**Takeaway.** Edition 2024, resolver 3, a pinned toolchain of at least 1.100, and lints declared once for the workspace.

| Item | State on 2026-12-25 | Source |
|---|---|---|
| Stable Rust | 1.101.0, released 2026-12-24 `[F]` | [release notes](https://doc.rust-lang.org/stable/releases.html) |
| Resolver | `"3"` is the edition 2024 default; prefers versions compatible with your Rust version `[F]` | [Cargo resolver](https://doc.rust-lang.org/cargo/reference/resolver.html) |
| Workspace lints | `[workspace.lints]`, inherited with `lints.workspace = true` `[F]` | [Cargo workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html) |
| Dependency cooldown | `registry.global-min-publish-age`, respected from 1.100; `resolver.incompatible-publish-age` defaults to `deny` `[F]` | [Cargo config](https://doc.rust-lang.org/cargo/reference/config.html) |
| Path sanitising | `profile.*.trim-paths`, stable in 1.101; `"object"` covers compiled artefacts `[F]` | [Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html) |

- Set the minimum Rust version realistically. Current `cargo-deny` needs 1.95, `matrix-sdk` and `vodozemac` 1.96, Tauri and Slint 1.95 `[F]` ([crates.io](https://crates.io/crates/cargo-deny)). A low MSRV is not achievable, and an application does not need one. `[I]`
- The development machine has Rust 1.93.1, which ignores the cooldown setting. Pin the version in `rust-toolchain.toml`. `[M]`
- `unsafe_code = "forbid"` cannot be relaxed inside a crate. Crates that need `unsafe` (FFI, key memory) should declare their own lint table instead of inheriting. `[I]`, High

Suggested lints for protocol and crypto crates `[I]`:

- Deny `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `arithmetic_side_effects`, `dbg_macro`, `todo`. A parser that panics on hostile input is a remote denial of service.
- Use Clippy's [`disallowed-methods`](https://doc.rust-lang.org/clippy/lint_configuration.html) to ban `Instant::now`, `SystemTime::now` and direct system randomness in sans-IO crates. This turns the architecture rule into a build failure.
- libsignal warns on `cast_possible_truncation` across its workspace `[F]` ([Cargo.toml](https://raw.githubusercontent.com/signalapp/libsignal/main/Cargo.toml)). Worth copying.

---

## 2. `cargo xtask`

**Takeaway.** Use a single `xtask` binary for everything except `cargo build` and `cargo test` themselves. Share it between hooks and CI. Avoid heavy dependencies.

- The pattern is a cargo alias, `xtask = "run --package xtask --"`. It needs nothing but `cargo` and `rustc` and avoids shell differences, which matters on Windows. It is a convention, not an official Cargo feature, and cannot intercept `cargo build` `[F]` ([cargo-xtask](https://github.com/matklad/cargo-xtask)).
- **rust-analyzer** uses it for install, fuzz tests, release, dist, metrics, codegen and `tidy` `[F]` ([flags.rs](https://github.com/rust-lang/rust-analyzer/blob/master/xtask/src/flags.rs)). `tidy` holds custom repository checks, including licences and Cargo.toml rules `[F]` ([tidy.rs](https://github.com/rust-lang/rust-analyzer/blob/master/xtask/src/tidy.rs)). It uses `xflags` and `xshell`, and its manifest says "Avoid adding more dependencies to this crate" `[F]` ([Cargo.toml](https://github.com/rust-lang/rust-analyzer/blob/master/xtask/Cargo.toml)).
- **matrix-rust-sdk** puts the CI gate in xtask: style, typos, clippy, docs, feature sets, crypto tests, bindings, coverage `[F]` ([ci.rs](https://github.com/matrix-org/matrix-rust-sdk/blob/main/xtask/src/ci.rs)). CI builds the binary once, caches it and calls it from later jobs `[F]` ([ci.yml](https://github.com/matrix-org/matrix-rust-sdk/blob/main/.github/workflows/ci.yml)). This is the closest model for this project.
- **Cargo itself** uses several `xtask-*` packages `[F]` ([config.toml](https://github.com/rust-lang/cargo/blob/master/.cargo/config.toml)).

Compile cost on Windows `[M]`:

| xtask dependencies | Clean build | No-op run | After editing one file |
|---|---|---|---|
| None | 2.1 s | 0.26 s | 0.9 s |
| anyhow, xshell, xflags | 3.3 s | 0.66 s | 0.9 s |
| anyhow, xshell, clap derive, serde, toml | 23.5 s | 0.62 s | 1.7 s |

These are single runs and may include antivirus scanning, so trust the order of magnitude only. The no-op cost of about 0.6 s is low enough for hooks.

Rules for this repository `[I]`:

- Subcommands: `gate <hook|pr|nightly|release>`, `fmt`, `lint`, `test`, `deps`, `layers`, `fuzz`, `mutants`, `sim`, `e2e <desktop|android|tor|lora>`, `vectors`, `codegen --check`, `sbom`, `dist`, `verify-release`, `doctor` (checks tools and versions), `setup`.
- `gate` tiers are data in one Rust table. Hooks and CI name a tier, never a list of commands.
- On Windows a running `xtask.exe` cannot be overwritten. If an xtask command triggers a rebuild of xtask itself, linking can fail. Give the alias its own `--target-dir`; the alias in recommendation A runs correctly on Windows `[M]`. Medium confidence that the clash occurs in practice.
- Release signing keys never pass through xtask on a developer machine.
- `xshell`'s last stable release and activity are older (a 0.3 pre-release in December 2024) `[F]` ([crates.io](https://crates.io/crates/xshell)). It works and rust-analyzer uses it; `duct` 1.1.2 (September 2026) is the more recently released alternative.

---

## 3. Workspace layout and dependency direction

**Takeaway.** Enforce direction with two tools: `cargo-deny` wrappers for sensitive crates, and a small xtask check over `cargo metadata` for layers.

- **cargo-deny** `bans.deny` with `wrappers` allows only named crates to depend directly on a given crate `[F]` ([docs](https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html)). I confirmed it also works for workspace members: with `wrappers = ["m-app"]` on `m-net`, a second crate depending on `m-net` failed the check on Windows (cargo-deny 0.19.0) `[M]`.
- Use it so that only transport crates may depend on `tokio` networking, and only the crypto crate may depend on primitive crates. `[I]`
- **cargo-modules** 0.28 prints module dependency graphs and finds orphaned files `[F]` ([repo](https://github.com/regexident/cargo-modules)). It is a review aid within one crate, not a layer gate.
- **cargo-pup** (Datadog) writes architecture rules as tests, but needs one specific nightly compiler `[F]` ([repo](https://github.com/datadog/cargo-pup)). Skip for now. `[I]`
- **Custom check** `[I]`: each crate declares `[package.metadata.layer]`; `cargo xtask layers` reads `cargo metadata` and rejects upward edges and undeclared crates. Around a hundred lines, no new tools, works on Windows.
- rust-analyzer documents explicit "Architecture Invariant" statements per crate, often phrased as what a crate does *not* know about `[F]` ([architecture.md](https://github.com/rust-lang/rust-analyzer/blob/master/docs/book/src/contributing/architecture.md)). Copy this style, and back each invariant with a check where possible.

---

## 4. What TDD looks like for protocols

**Takeaway.** Write the state machine as a pure function of inputs. Tests feed events and a fake clock, then assert on outputs. Start each feature with a failing scenario test.

**Precedents**

- str0m turns "both network input/output as well as time passing into external input" and has no threads or async tasks inside `[F]` ([str0m](https://github.com/algesten/str0m)).
- Firezone describes the same design: pure state machines where every time-dependent function takes an `Instant` `[F]` ([Firezone](https://www.firezone.dev/blog/sans-io)).
- `matrix-sdk-crypto` is a sans-IO state machine with a storage trait and in-memory store, and `matrix-sdk-base` is also sans-IO `[F]` ([ARCHITECTURE.md](https://github.com/matrix-org/matrix-rust-sdk/blob/main/ARCHITECTURE.md)).
- quinn-proto's tests drive a simulated client and server pair step by step with injected time `[F]` ([util.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/tests/util.rs)).

**Shape of the core** `[I]`

```rust
fn handle(&mut self, now: Time, input: Input, rng: &mut impl CryptoRng) -> Result<(), Error>;
fn poll_output(&mut self) -> Option<Output>;   // send bytes, persist, notify UI
fn next_timeout(&self) -> Option<Time>;
```

Persistence must be an output too. A ratchet key must be stored before the message that depends on it is sent, and tests should crash between those two steps.

**The TDD loop** `[I]`

1. Write the rule in one sentence and place it in a scenario test ("a duplicate after reconnect is shown once").
2. Watch it fail, then implement the transition.
3. Add or extend the property: generated event sequences must never break the invariant.
4. Every bug found by a fuzzer or simulator becomes a named regression test with its seed or bytes.
5. Mutation testing checks that the tests would notice a change.

**Model-based tests.** `proptest-state-machine` generates sequences of transitions, compares the system with a simple reference model, shrinks failures and stores the seed `[F]` ([proptest book](https://proptest-rs.github.io/proptest/proptest/state-machine.html)). Good models for this project: set of delivered messages per member, group membership and epoch, outbox with acknowledgements, plugin permission grants.

**Properties worth writing first** `[I]`

- Decode(encode(x)) = x, and every decoder rejects or accepts arbitrary bytes without panic or unbounded allocation.
- Members converge to the same state under any reordering, duplication or delay within the supported window.
- No plaintext or key material in logs, errors or `Debug` output.
- A removed member cannot decrypt later epochs.
- A plugin without a permission cannot observe the related data.
- Every frame respects the transport's size limit, which is small on LoRa.

---

## 5. Testing tools

Versions and dates come from the crates.io API on 2026-12-25 `[F]`.

| Tool | Version, date | Windows | Use here | Tier |
|---|---|---|---|---|
| [cargo-nextest](https://nexte.st/docs/installation/pre-built-binaries/) | 0.9.154, 2026-12-14 | Yes, signed binaries | Default test runner | Hook, PR |
| [proptest](https://crates.io/crates/proptest) | 1.12.0, 2026-10-10 | Yes `[I]` | Properties, state machines | PR; more cases nightly |
| [insta](https://crates.io/crates/insta) | 1.49.0, 2026-10-03 | Yes `[I]` | Wire dumps, error text, CLI output. Not for crypto correctness | PR |
| [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz/setup.html) | 0.13.2, 2026-06-09 | Yes on x86-64 with MSVC AddressSanitizer; nightly | All decoders, handshake, plugin messages | Short on PR; long nightly |
| [afl.rs](https://rust-fuzz.github.io/book/afl/setup.html) | 0.19.2, 2026-12-05 | **Not listed** (x86-64 Linux, macOS) | Optional second engine | Skip |
| [bolero](https://github.com/camshaft/bolero) | 0.13.7, 2026-10-03 | Not documented | One harness for property and fuzz tests | Alternative |
| [cargo-mutants](https://mutants.rs/pr-diff.html) | 27.1.0, 2026-06-02 | Expected; not tested | Test quality on core crates | PR on diff; weekly full |
| [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) | 0.9.4, 2026-12-06 | Yes with MSVC x64; ARM64 MSVC known broken | Find untested code | PR report |
| [Miri](https://github.com/rust-lang/miri) | nightly component | Works, weaker; use `--target x86_64-unknown-linux-gnu` | Undefined behaviour in `unsafe` | Nightly |
| [loom](https://github.com/tokio-rs/loom) | 0.7.3, 2026-11-08 | Yes `[I]` | Small lock-free or lock-order code | Nightly |
| [shuttle](https://github.com/awslabs/shuttle) | 0.9.12, 2026-12-11 | Yes `[I]` | Larger concurrent code, random schedules | Nightly |
| [turmoil](https://github.com/tokio-rs/turmoil) | 0.7.2, 2026-04-24 | **Yes** `[M]` | Tokio network simulation | PR |
| [madsim](https://github.com/madsim-rs/madsim) | 0.2.34, 2025-10-11 | Not verified | Whole-runtime simulation | Skip |
| [Kani](https://model-checking.github.io/kani/install-guide.html) | 0.69.0, 2026-12-22 | **No**: Linux x64 and macOS | Bounded proofs for parsers, counters | Nightly |
| [hax](https://github.com/pereq-dev/hax) | 0.5.1, 2026-12-16 | Use Linux | Proofs and ProVerif extraction | Later |
| [dudect-bencher](https://github.com/rozbb/dudect-bencher) | 0.7.0, 2026-03-23 | Yes `[I]`; run on a quiet Linux host | Find timing leaks | Weekly |
| [wycheproof](https://github.com/randombit/wycheproof-rs) | 0.7.0, 2026-09-10 | Yes `[I]` | Known-answer and attack vectors | PR |

### Notes that affect decisions

- **Loom versus shuttle.** Loom explores interleavings exhaustively under the C11 memory model `[F]` ([loom](https://github.com/tokio-rs/loom)). Shuttle samples schedules, scales further, and is not exhaustive `[F]` ([shuttle](https://github.com/awslabs/shuttle)). A sans-IO core needs little of either. `[I]`
- **Mutation testing.** `--in-diff` tests only changed code. The authors warn it is no substitute for a full run, and that a diff touching only tests produces no mutants `[F]` ([docs](https://mutants.rs/in-diff.html)). It is a useful counter to agent-written tests that assert nothing. `[I]`
- **Coverage.** Do not gate on a global percentage; agents and people both game it. Show uncovered changed lines in the PR and use mutation results as the quality signal. `[I]`
- **Constant time.** dudect's README says it cannot prove constant time, only find violations, and needs careful input design `[F]` ([README](https://github.com/rozbb/dudect-bencher)). The better control is not writing primitives at all. `[I]`
- **Vectors.** Wycheproof covers X25519, Ed25519, ChaCha20-Poly1305, HKDF, HPKE, ML-KEM and ML-DSA, among others `[F]` ([C2SP](https://github.com/C2SP/wycheproof)). Add the official vectors of the chosen group protocol, and publish our own wire vectors so other clients can interoperate.

### Network simulation

- turmoil runs several hosts in one thread and injects latency, drops, partitions and crashes from a seeded generator `[F]` ([README](https://github.com/tokio-rs/turmoil)). It offers `partition`, `repair`, `hold` and `release` `[F]` ([docs.rs](https://docs.rs/turmoil/latest/turmoil/)).
- I ran a partition-and-repair test on Windows. Two runs with the same seed gave identical simulated timings; a different seed differed `[M]`.
- turmoil replaces `tokio::net`. It will not simulate Arti's internals, serial LoRa radios or OS sockets used by other libraries. `[I]`
- madsim requires replacing tokio and patching crates such as `getrandom` `[F]` ([README](https://github.com/madsim-rs/madsim)), and has had no crates.io release since October 2025. The patched `getrandom` is a poor fit for a security product. `[I]`

**Recommended split** `[I]`: a small in-house discrete-event simulator drives the sans-IO core over *link models* (Internet, Tor-like, mixnet-like, LoRa-like). turmoil then tests the real tokio relay and transport code. The link model needs latency distribution, loss, duplication, reordering, partition schedule, frame size, half-duplex and airtime budget. Print the seed on failure; run a fixed seed set on PRs and random seeds nightly.

### Formal methods

- Signal's SPQR repository uses hax and F* to prove the crate is free of panics and its field arithmetic correct, as part of CI, and keeps ProVerif models `[F]` ([SPQR README](https://github.com/signalapp/SparsePostQuantumRatchet)). Signal says modelling was part of the design process rather than a final step `[F]` ([Signal blog](https://signal.org/blog/spqr/)).
- hax supports F* as stable and Lean as active; its ProVerif backend is experimental `[F]` ([hax](https://github.com/pereq-dev/hax)). The repository has moved to `pereq-dev`, so check for stale links.
- **Judgement** `[I]`: use an existing, analysed protocol and do not try to prove it again. If the project adds its own handshake or composes protocols (bridges, plugin re-encryption, multi-device), model that part in ProVerif or Tamarin *before* implementing. Kani suits small bounded claims such as "the length parser never overflows".

---

## 6. Security and supply chain

**Takeaway.** Cooldown plus lockfile plus `cargo-deny` is the core. `cargo-vet` adds human accountability. Signed provenance and reproducible builds make releases checkable.

### Recent incidents

- **August 2026, arrayref.** A maintainer's machine or credentials were likely compromised. Three popular crates were republished to pull `proc-macro1`, whose build script downloaded a payload. Exposure was 86 to 107 minutes `[F]` ([Rust blog](https://blog.rust-lang.org/2026/08/20/supply-chain-attack-on-arrayref/)).
- **Routine typosquats.** Since February 2026 the Rust team no longer blogs about every malicious crate, but always publishes a RustSec advisory `[F]` ([Rust blog](https://blog.rust-lang.org/2026/02/13/crates.io-malicious-crate-update/)). Follow the RustSec feed, not the blog.
- **Lessons** `[I]`: build scripts run on developer and CI machines, so CI jobs that build must hold no secrets; reputation of a crate is no defence; time is.

### Tools

| Tool | Role | Verdict |
|---|---|---|
| Cargo cooldown | Hide versions younger than N days unless already locked. An urgent fix can be taken with `allow` plus `cargo update --precise` `[F]` ([resolver](https://doc.rust-lang.org/cargo/reference/resolver.html)) | **Use, 7 days** |
| [cargo-deny](https://embarkstudios.github.io/cargo-deny/) 0.22.3 | Advisories, licences, bans, sources. Can allow-list crates with build scripts and detect bundled executables `[F]` | **Use, blocking** |
| [cargo-vet](https://mozilla.github.io/cargo-vet/how-it-works.html) 0.10.5 | Records audits in-tree; imports audits from named organisations, not transitively `[F]` | **Use from the first release**; start with exemptions |
| [cargo-audit](https://crates.io/crates/cargo-audit) 0.23.0 | Overlaps with deny on advisories; can also scan released binaries | Use `cargo audit bin` on releases |
| [cargo-auditable](https://github.com/rust-secure-code/cargo-auditable) 0.7.8 | Embeds the dependency list in binaries; Linux, Windows and macOS supported `[F]` | **Use for releases** |
| [cargo-geiger](https://github.com/rust-secure-code/cargo-geiger) 0.14.0 | Counts `unsafe`; its README warns that reports need careful handling `[F]` | Report only |
| [Betterleaks](https://github.com/betterleaks/betterleaks) 2.0.3 | Secret scan. Windows builds exist `[F]` ([release](https://github.com/betterleaks/betterleaks/releases)) | **Use** in hook and CI |
| [Gitleaks](https://github.com/gitleaks/gitleaks) | "Feature complete"; security patches only `[F]` | Acceptable fallback |
| [CodeQL](https://codeql.github.com/docs/codeql-overview/supported-languages-and-frameworks/) | Supports Rust editions 2021 and 2024 `[F]` | Use in CI |
| [Semgrep](https://semgrep.dev/docs/supported-languages) | Rust generally available, 40+ Pro rules `[F]`; native Windows is beta `[F]` ([quickstart](https://semgrep.dev/docs/getting-started/quickstart)) | Custom rules, Linux CI only |
| [zizmor](https://crates.io/crates/zizmor) 1.33.1 | Lints GitHub Actions workflows | **Use** if on GitHub |

Betterleaks can validate a found secret against its provider with `-a`. Do not enable that in hooks, because it sends the secret over the network. `[I]`

matrix-rust-sdk's deny file is a practical template: unknown registries and git sources are denied, with a short reasoned allow-list. It also shows `chrono` flagged as unmaintained (RUSTSEC-2026-0543) `[F]` ([.deny.toml](https://github.com/matrix-org/matrix-rust-sdk/blob/main/.deny.toml)). Prefer another time library. `[I]`

### Unsafe code and secrets

- `forbid(unsafe_code)` everywhere except named crates: FFI, protected memory, platform glue. Each `unsafe` block needs a `SAFETY` comment (Clippy `undocumented_unsafe_blocks`), a Miri test where possible, and a second human reviewer. `[I]`
- `zeroize` guarantees the write is not optimised away, but its documentation does **not** guarantee that no copy leaked: moves and stack spills can leave copies `[F]` ([docs](https://docs.rs/zeroize/latest/zeroize/)). Keep secrets boxed and pass references. Do not claim memory-forensics resistance.
- `secrecy` (0.10.3, October 2024) hides values from `Debug` and makes access explicit `[F]` ([docs](https://docs.rs/secrecy/latest/secrecy/)). Or write an equivalent newtype in the crypto crate; it is small. `[I]`
- Test redaction: run scenarios with canary secrets and fail if they appear in logs, errors, crash files or FFI strings. `[I]`

### Releases

- **Provenance.** GitHub artifact attestations alone give SLSA Build Level 2; adding an isolated reusable workflow can reach Level 3 `[F]` ([GitHub docs](https://docs.github.com/en/actions/concepts/security/artifact-attestations)). Immutable releases prevent later replacement of assets and tags `[F]` ([GitHub docs](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases)).
- **Independence.** Attestation that depends on one hosting company fits poorly with an "ungovernable" goal. Sign with project-held offline keys as well, ideally two-of-three maintainers, and publish hashes in more than one place. `[I]`
- **Reproducibility.** Signal has offered reproducible Android builds since 2016 using a Docker image and an APK comparison script `[F]` ([guide](https://github.com/signalapp/Signal-Android/blob/main/reproducible-builds/README.md)). F-Droid documents the same goal and common causes of drift such as build paths and timestamps `[S]` ([F-Droid](https://f-droid.org/en/docs/Reproducible_Builds/)). Tauri warns that Rust reproducibility has had regressions and that web bundlers are often non-deterministic `[F]` ([Tauri](https://v2.tauri.app/security/lifecycle/)). Slint made generated code deterministic in 1.18 `[F]` ([changelog](https://github.com/slint-ui/slint/blob/master/CHANGELOG.md)).
- **Order of work** `[I]`: relay on Linux first, then the Android APK, then desktop Linux. Treat Windows and macOS as "unsigned payload reproducible".
- **Windows signing.** Microsoft's Artifact Signing accepts organisations in the EU and several other regions, but individual developers only in the USA and Canada `[F]` ([Microsoft](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)). SignPath Foundation provides free signing that nextest uses `[F]` ([nextest](https://nexte.st/docs/installation/pre-built-binaries/)). Decide early, because this needs a legal identity.
- **SBOM.** `cargo-cyclonedx` 0.5.10 (November 2026) is more recently maintained than `cargo-sbom` (June 2025) `[F]` ([crates.io](https://crates.io/crates/cargo-cyclonedx)).
- **Publishing.** If crates are published, use crates.io Trusted Publishing, which replaces stored tokens with short-lived ones `[F]` ([Rust blog](https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07/)).

---

## 7. Client UI options

**Takeaway.** Decide the core API now and the UI after a short spike. The main trade is attack surface and purity (Slint, Compose) against effort and inherited accessibility (Tauri).

### Who ships messengers with what

| Product | Core | UI |
|---|---|---|
| Element X Android | matrix-rust-sdk through FFI | Jetpack Compose, a total rewrite `[F]` ([README](https://github.com/element-hq/element-x-android)) |
| Signal | libsignal in Rust, exposed as Java, Swift and TypeScript libraries `[F]` ([README](https://github.com/signalapp/libsignal)) | Native mobile; desktop depends on Electron `[F]` ([package.json](https://github.com/signalapp/Signal-Desktop/blob/main/package.json)) |
| Delta Chat desktop | Rust chatmail core | Electron is the default; the Tauri edition is still marked work in progress `[F]` ([README](https://github.com/deltachat/deltachat-desktop)) |
| Robrix | matrix-rust-sdk | Makepad; ships desktop and mobile, no web engine `[F]` ([README](https://github.com/project-robius/robrix)) |
| FluffyChat | Dart, with vodozemac (Rust) for crypto `[F]` ([pubspec](https://github.com/krille-chan/fluffychat/blob/main/pubspec.yaml)) | Flutter |
| Element web and desktop | Moving towards the Rust SDK; prototype stage `[S]` ([talk](https://cfp.2026.matrix.org/matrix-conference-2026/)) | Web |

I found no large messenger shipping a stable product on Tauri or Slint. Not finding one is not proof that none exists.

### Comparison

| | Android | Accessibility | Text input (IME) | Attack surface | Licence | Automated UI tests |
|---|---|---|---|---|---|---|
| **Tauri 2** (2.13.1; 3.0 alpha) | Supported, system WebView `[F]` | Inherited from webview `[I]` | Inherited from webview `[I]` | Full browser engine | MIT/Apache-2.0 | Good on desktop; Android not covered by official guidance |
| **Slint** (1.19.1) | Supported, Android 8+ `[F]` | Desktop via OS APIs; **no Android bridge found** | Much improved in 2026 `[F]` | Small, no JavaScript | GPLv3, royalty-free or paid `[F]` | Testing crate; system-test add-on tied to licence |
| **Compose + UniFFI** | Best | Best | Best | No webview needed | Apache-2.0; UniFFI MPL-2.0 | Maestro, Espresso |
| **Compose desktop** | n/a | macOS full; Windows through Java Access Bridge, off by default; **Linux none** `[F]` | Not checked | JVM | Apache-2.0 | JUnit UI tests |
| **Flutter + FRB** (3.50; FRB 2.13.0) | Mature | TalkBack, NVDA, VoiceOver, Orca documented `[F]` | Mature `[I]` | No web engine; large C++ engine | BSD; FRB MIT | `integration_test`, Patrol |
| **Dioxus** (0.7.10; 0.8 alpha) | WebView; native renderer experimental `[F]` | As webview | As webview | As Tauri | MIT/Apache-2.0 | WebdriverIO service exists |
| **egui** (0.38.1) | Through eframe `[F]` | AccessKit; README names Windows and macOS `[F]` | Not verified on Android | Small | MIT/Apache-2.0 | `egui_kittest`, good |
| **Iced** (0.14.0, December 2025) | Not listed `[F]` | Long-open request `[F]` | Desktop | Small | MIT | `iced_test` |
| **Makepad** (1.0.0 on crates.io, May 2025) | Yes | Not verified | Not verified | Small | MIT/Apache-2.0 | Not verified |

Sources: [Tauri webviews](https://v2.tauri.app/reference/webview-versions/), [Tauri tests](https://v2.tauri.app/develop/tests/), [Slint Android](https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/android/), [Slint pricing](https://slint.dev/pricing), [Compose desktop accessibility](https://kotlinlang.org/docs/multiplatform/compose-desktop-accessibility.html) (page dated December 2024), [Flutter assistive technologies](https://docs.flutter.dev/ui/accessibility/assistive-technologies), [Dioxus mobile](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile/), [egui](https://github.com/emilk/egui), [Iced](https://github.com/iced-rs/iced), [Iced accessibility issue](https://github.com/iced-rs/iced/issues/552), [Makepad](https://github.com/makepad/makepad), [flutter_rust_bridge](https://github.com/fzyzcjy/flutter_rust_bridge).

### Details behind the table

- **Slint on Android.** Version 1.19 (November 2026) made input methods treat Slint fields "like native ones", with native-style selection. 1.17 (June 2026) fixed the keyboard not appearing on some devices `[F]` ([changelog](https://github.com/slint-ui/slint/blob/master/CHANGELOG.md)). The pace is good, and it shows how recent basic support is.
- **Slint and TalkBack.** The Android backend has no AccessKit dependency, and its window adapter and Java helper contain no accessibility bridge `[F]` ([Cargo.toml](https://github.com/slint-ui/slint/blob/master/internal/backends/android-activity/Cargo.toml), [adapter](https://github.com/slint-ui/slint/blob/master/internal/backends/android-activity/androidwindowadapter.rs)). I conclude blind Android users could not use the app today. Medium-high confidence: read from source, not tested on a device. AccessKit does have an Android adapter `[F]` ([AccessKit](https://github.com/AccessKit/accesskit)), so the gap can be closed.
- **Slint licence.** GPLv3 is free for open-source apps on all platforms `[F]` ([pricing](https://slint.dev/pricing)). This suits a GPL-family client. It would constrain a permissive one.
- **Tauri attack surface.** Tauri relies on the operating system webview because vendors patch faster than apps that bundle one `[F]` ([Tauri security](https://v2.tauri.app/security/)). The engine is still a large target: a 2026 Android WebView use-after-free (CVE-2026-9888) could allow sandbox escape from a compromised renderer `[S]` ([Rapid7](https://www.rapid7.com/db/vulnerabilities/google-chrome-cve-2026-9888/)). It also differs per system: Chromium on Windows and Android, WebKit on macOS and Linux `[F]`.
- **If Tauri is chosen** `[I]`: strict content security policy, no remote content, no HTML from messages, media decoded in a sandboxed Rust process, minimal capabilities, keys never enter JavaScript. The JavaScript dependency tree becomes a second supply chain.
- **Compose cost.** Two UI codebases and a Gradle dependency tree. libsignal builds with `--dependency-verification strict` `[F]` ([workflow](https://github.com/signalapp/libsignal/blob/main/.github/workflows/build_and_test.yml)); do the same.
- **UniFFI** is used in Firefox and by Element X's bindings. It calls itself ready for production but far from 1.0, and advanced uses may break on upgrade `[F]` ([UniFFI](https://github.com/mozilla/uniffi-rs)). Keep the FFI surface small and coarse.

---

## 8. End-to-end testing

**Takeaway.** Most multi-client tests should drive the client core or a CLI client against a real relay process. Keep GUI tests few.

| Level | What runs | Where |
|---|---|---|
| 1. Simulation | N cores, relay logic, link models, one thread | Everywhere, PR |
| 2. Process | Real relay binary, N headless clients on localhost, temporary databases | Windows, Linux, macOS, PR |
| 3. Desktop GUI | Installed app plus one headless peer | PR smoke, nightly full |
| 4. Android GUI | Emulator plus relay on host | PR smoke, nightly full |
| 5. Tor | Private Tor network, onion service, client | Linux nightly |
| 6. Radio | Simulated radios nightly; real boards on a lab machine | Nightly and before release |

- **Real servers.** matrix-rust-sdk runs integration tests against a Synapse instance in Docker and warns that they are more timing-sensitive `[F]` ([README](https://github.com/matrix-org/matrix-rust-sdk/tree/main/testing/matrix-sdk-integration-testing)). Our relay is Rust, so start it in-process or as a child process and avoid Docker for level 2. `[I]`
- **Android.** Element X Android uses Maestro on an API 33 emulator in PRs, with a 90-minute limit. The job needs secrets, so it cannot run for forks `[F]` ([workflow](https://github.com/element-hq/element-x-android/blob/develop/.github/workflows/maestro-local.yml)), and its instructions rely on existing matrix.org accounts `[F]` ([README](https://github.com/element-hq/element-x-android/tree/develop/.maestro)). Use a throwaway local relay instead, so outside contributors get the same checks. `[I]`
- Maestro installs natively on Windows `[F]` ([docs](https://docs.maestro.dev/maestro-cli/how-to-install-maestro-cli)). GitHub's standard Linux runners support hardware-accelerated Android emulators `[F]` ([changelog](https://github.blog/changelog/2024-04-02-github-actions-hardware-accelerated-android-virtualization-now-available/)).
- **Desktop with Tauri.** WebdriverIO's Tauri service works on Windows, Linux and macOS using an embedded driver `[F]` ([Tauri WebDriver](https://v2.tauri.app/develop/tests/webdriver/)). The embedded driver must be compiled out of release builds. `[I]`
- **Desktop with Slint.** Its testing backend suits component tests. The system-level product drives real apps from Python and is a licence add-on `[F]` ([UI testing](https://docs.slint.dev/latest/docs/slint/guide/development/ui-testing/)). Whether GPL users pay is not clear to me.
- **Avoid WinAppDriver.** Appium says Microsoft has not maintained it for years and has deprecated its own driver built on it `[F]` ([Appium](https://github.com/appium/appium-windows-driver)).
- **Tor.** Chutney configures, launches and tests a private Tor network using Python 3 and `tor` binaries `[F]` ([old GitHub mirror](https://github.com/torproject/chutney)). Shadow runs real programs in a simulated network but supports only Linux x86-64 `[F]` ([Shadow](https://shadow.github.io/docs/guide/supported_platforms.html)). Arti runs its chutney test natively and under Shadow in CI, and has an open report of flakiness `[S]` ([merge request](https://gitlab.torproject.org/tpo/core/arti/-/merge_requests/2427), [flaky job](https://gitlab.torproject.org/tpo/core/arti/-/work_items/2209)). Tor's GitLab refused my requests, so check current status by hand. Start with chutney; add Shadow only if determinism is needed. `[I]`
- **LoRa.** Meshtasticator's interactive simulator runs the real Linux-native Meshtastic firmware while emulating the radio chip, and works on Windows through Docker `[F]` ([docs](https://meshtastic.org/docs/software/meshtasticator/)). Reticulum's PipeInterface connects any program through stdin and stdout, which makes a virtual radio easy `[F]` ([manual](https://reticulum.network/manual/interfaces.html)).
- **Hardware in the loop** `[I]`: two or three boards on one self-hosted machine, low power into attenuators or dummy loads, legal duty cycle enforced in code. Never run fork code on it. Gate releases on it, not PRs.

---

## 9. Lefthook and time budgets

**Takeaway.** Hooks give fast feedback and can be skipped; CI is the authority. Budgets below are my targets, not published standards.

- lefthook 2.3.3 was released on 2026-12-14; it is a single binary, installable through winget, npm, pip or Go `[F]` ([changelog](https://github.com/evilmartians/lefthook/blob/master/CHANGELOG.md), [README](https://github.com/evilmartians/lefthook)). The development machine has 1.13.6, an older major version. `[M]`

| Stage | Target | Limit | Checks |
|---|---|---|---|
| **pre-commit** | 3 s | 10 s | `rustfmt` on staged files, typos, secret scan of staged diff, file size, forbidden paths, lockfile consistency, TOML and workflow syntax |
| **commit-msg** | under 1 s | 2 s | Commit format, sign-off or ADR reference if adopted |
| **pre-push** | 45 s warm | 120 s | Clippy and nextest for changed crates and dependants, `layers`, offline `cargo deny check bans licenses sources` |
| **PR** | 15 min wall clock | 25 min | See recommendation |
| **Nightly** | 2 h | 4 h | Fuzzing, Miri, loom, Kani, random simulation seeds, Tor, GUI suites |
| **Weekly** | n/a | 8 h | Full mutation run, constant-time tests, rebuild comparison |

- Never compile the workspace in pre-commit. Slow hooks teach people, and agents, to use `--no-verify`. `[I]`, High
- Hooks do not need the network. Advisory checks belong in CI, or an outage blocks a push. `[I]`
- CI must rerun every hook check. `[I]`
- For comparison, libsignal's main CI jobs use 45-minute timeouts and only *build* fuzz targets on PRs `[F]` ([workflow](https://github.com/signalapp/libsignal/blob/main/.github/workflows/build_and_test.yml)).

---

## 10. AGENTS.md and CLAUDE.md

**Takeaway.** Write a short file with commands, prohibitions and non-obvious decisions. Leave out repository tours. Turn every firm rule into a check.

**Evidence**

- *Evaluating AGENTS.md* (arXiv 2602.11988, version 3): context files gave no significant improvement in success and raised cost by over 20% on average. Developer-written files gained 2.4% (p = 0.21); generated files lost 0.5% and 2% on the two benchmarks, not significant. Instructions were followed, but repository overviews did not help agents reach the right files sooner `[F]` ([paper](https://arxiv.org/html/2602.11988v3)).
- A smaller study (10 repositories, 124 pull requests) found the opposite on cost: 28.6% lower median runtime and 16.6% fewer output tokens with AGENTS.md, and comparable completion `[F]` ([arXiv 2601.20404](https://arxiv.org/abs/2601.20404)).
- **Reading both** `[I]`: the effect depends on content. Neither study measured security defects or rule compliance in a Rust codebase, which is the reason to have the file here.

**Tool behaviour**

- Claude Code 2.1.277 and later reads `AGENTS.md` when no `CLAUDE.md` exists; if both exist it reads only `CLAUDE.md` unless that imports the other. It advises under 200 lines `[F]` ([docs](https://code.claude.com/docs/en/memory)).
- Its guidance is to write only what the agent cannot learn from the code, and to use a hook when a rule must always hold `[F]` ([best practices](https://code.claude.com/docs/en/best-practices)).
- Codex stops adding instruction files at 32 KiB combined by default `[F]` ([docs](https://developers.openai.com/codex/guides/agents-md)).
- **So** `[I]`: one `AGENTS.md` as the source, and a `CLAUDE.md` containing only `@AGENTS.md`. Nested `AGENTS.md` files in `crypto/`, `protocol/`, plugin and Android directories.

Element X Android has a good example: strict rules on logging, translations, previews and PR size, including "never log secrets" `[F]` ([AGENTS.md](https://github.com/element-hq/element-x-android/blob/develop/AGENTS.md)).

**Suggested root content, about 80 to 120 lines** `[I]`

1. Commands: `cargo xtask gate hook`, one test, one simulation seed.
2. Test first: a behaviour change needs a test that failed before it. Paste evidence in the PR.
3. Hard limits: no new dependency, `unsafe`, cryptographic primitive, wire change or permission without an ADR or human approval.
4. Sans-IO rule and the layer table link.
5. Never log identifiers, plaintext or keys. (Stricter than Element, because metadata is sensitive here.)
6. Never weaken a test, snapshot, ignore list or lint to get green.
7. Links to `docs/adr`, `docs/guardrails` and the threat model.

Give each guardrail document an *Enforced by* line naming the check. "Review only" is allowed but must be visible. `[I]`

---

# RECOMMENDATION

## A. Tool per layer

| Layer | Blocking | Reporting only |
|---|---|---|
| **Hook** | rustfmt, typos, Betterleaks (staged, no validation), commit format; pre-push: Clippy, nextest on affected crates, layers, offline cargo-deny | |
| **PR** | Everything above on the full workspace; tests on Windows, Linux, macOS; Android build; cargo-deny with advisories; docs; proptest; fixed simulation seeds; turmoil tests; Wycheproof and wire vectors; fuzz targets build and replay the corpus; process-level E2E; zizmor; one desktop and one Android smoke test | Coverage of changed lines; `cargo mutants --in-diff` on core crates; CodeQL; unsafe count |
| **Nightly** | Long fuzzing, Miri, loom or shuttle, Kani, random simulation seeds, chutney, simulated LoRa, full GUI suites. Failures open an issue and block the next release | Full mutation and dudect weekly |
| **Release** | cargo-vet, all nightly checks green, `cargo auditable`, CycloneDX SBOM, two independent builds compared, attestation plus offline signatures, `cargo audit bin`, LoRa hardware run, upgrade and rollback test | |

After about two months, make diff mutation testing blocking for `crypto`, `wire` and `protocol` if noise is low.

Day-one settings:

```toml
# .cargo/config.toml
[alias]
xtask = "run --quiet --package xtask --target-dir target/xtask --"
[registry]
global-min-publish-age = "7 days"

# Cargo.toml
[workspace]
resolver = "3"
[workspace.lints.rust]
unsafe_code = "forbid"
[profile.release]
trim-paths = "object"
```

The xtask alias with its separate target directory was tested on Windows `[M]`. The cooldown and `trim-paths` settings were not; they need Rust 1.100 and 1.101.

## B. Proposed crate layout

```text
crates/
  types/            ids, time, errors                      no IO, no_std if practical
  wire/             encoding and size limits               no IO, fuzzed
  crypto/           facade over audited libraries, secret types
  protocol/         sans-IO state machine: sessions, groups, outbox
  storage/          traits + encrypted SQLite implementation
  transport-api/    link traits and capabilities (frame size, latency, anonymity)
  transport-net/    QUIC or TLS
  transport-tor/
  transport-mixnet/
  transport-lora/
  plugin-api/       manifest, permissions, messages
  plugin-host/      sandbox runtime
  bridge-sdk/       out-of-process bridges
  client-core/      runtime around protocol + storage + transports
  client-ffi/       UniFFI surface only
  relay-core/       sans-IO relay logic
apps/
  relay/  cli/  desktop/  android/
testing/
  sim/  vectors/  e2e/
fuzz/               separate workspace, nightly
formal/             ProVerif or Tamarin models, when needed
xtask/
```

Allowed direction: `types` ← `wire` ← `crypto` ← `protocol` ← `client-core` ← `client-ffi` and `apps`. Transports depend on `transport-api` and `types`, never on `protocol` or `crypto`: they carry opaque bytes. Relay crates must not depend on `client-core` or on group decryption. That makes "the relay cannot read messages" partly checkable from the dependency graph.

Start with about eight crates (`types`, `wire`, `crypto`, `protocol`, `storage`, `transport-api`, `transport-net`, `relay-core`) plus apps, and add others when first needed.

## C. UI ranking

| Rank | Option | Choose it when | Main cost |
|---|---|---|---|
| **1** | **Compose on Android (UniFFI) + Slint on desktop** | Security, accessibility and platform fit matter most. No web engine anywhere | Two UIs; Kotlin; GPL-compatible licence |
| **2** | **Tauri 2 everywhere** | One or two UI developers, or speed matters most | Webview attack surface, JavaScript supply chain, Android tests are do-it-yourself |
| **3** | **Slint everywhere** | Android accessibility lands, or the first Android release is explicitly experimental | No TalkBack today |
| **4** | **Flutter + flutter_rust_bridge** | Team knows Dart; most even coverage across four platforms | Dart; large engine; less Rust |
| 5 | Dioxus | Rust instead of JavaScript is worth pre-1.0 risk | Tauri's webview trade-offs, less maturity |
| 6 | Makepad, egui, Iced | Internal tools (egui is excellent for a debug client) | Gaps in accessibility, mobile or stability |

Confidence: **Medium**. Rank 1 rests on the threat model and on precedent. With only one developer, rank 2 becomes rank 1. All options share `client-core`, so the decision is reversible until serious UI work starts.

**Next step:** build a CLI client first. Then spend about one week each on Slint and Tauri with the same screen: a 10,000-message list, Slovak, Arabic and Japanese input, emoji, an image, and TalkBack, NVDA and Orca. Decide in an ADR.

## D. Alternatives considered

- **just, make or cargo-make instead of xtask**: quicker to write, but needs another tool and shell differences return on Windows.
- **bolero instead of proptest plus cargo-fuzz**: one harness for both, used by Delta Chat's core `[F]` ([README](https://github.com/chatmail/core)). Reasonable; Windows support is undocumented.
- **cargo-crev instead of cargo-vet**: 589 recent downloads against 218,000 on crates.io `[F]`. Choose vet.
- **Vendoring all dependencies**: strong against registry takedown, which fits this project's goals, but noisy in review. Mirror source archives with each release instead. `[I]`

## E. Open questions

1. Client licence: GPL or AGPL, or permissive? This decides whether Slint is free of friction.
2. How many UI developers, and is Kotlin acceptable?
3. Is iOS ruled out permanently? It strengthens rank 1 and Tauri and changes signing.
4. Which CI host? GitHub gives attestation and emulators; a self-hosted forge fits the project's values. Who owns the self-hosted machine for LoRa?
5. Who holds release keys, and under what legal identity is Windows and macOS signing done?
6. Which group encryption protocol and which audited library? This fixes the vectors and formal models needed.
7. Is accessibility a release requirement for version 1? I recommend yes for Android and Windows.
8. Is WSL2 acceptable as a documented requirement for running nightly checks locally?

## F. What I could not verify

- Current state of Tor's chutney and Arti Shadow tests: Tor's GitLab returned 403. The chutney description comes from an outdated GitHub mirror.
- Slint without TalkBack: concluded from source code, not from a device test or a maintainer statement.
- Tauri on Android: text input and accessibility quality are inferred from its use of the system WebView.
- Makepad accessibility, and egui text input on Android.
- Compose desktop accessibility comes from a page last updated in December 2024.
- Windows behaviour of bolero, madsim, loom, shuttle, cargo-mutants and dudect was not run. turmoil and cargo-deny were.
- No published data on ideal hook durations was found or used; the budgets are judgement.
- WebView exploitation against messengers in 2026: not found.
- cargo-vet's real workload for a dependency tree of this size.

---

## Sources

**Rust and Cargo:** [Release notes](https://doc.rust-lang.org/stable/releases.html) · [Resolver](https://doc.rust-lang.org/cargo/reference/resolver.html) · [Configuration](https://doc.rust-lang.org/cargo/reference/config.html) · [Profiles](https://doc.rust-lang.org/cargo/reference/profiles.html) · [Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html) · [Clippy configuration](https://doc.rust-lang.org/clippy/lint_configuration.html) · [crates.io](https://crates.io/)

**xtask and structure:** [cargo-xtask](https://github.com/matklad/cargo-xtask) · [rust-analyzer](https://github.com/rust-lang/rust-analyzer) · [matrix-rust-sdk](https://github.com/matrix-org/matrix-rust-sdk) · [cargo-modules](https://github.com/regexident/cargo-modules) · [cargo-pup](https://github.com/datadog/cargo-pup)

**Testing:** [nextest](https://nexte.st/) · [proptest state machines](https://proptest-rs.github.io/proptest/proptest/state-machine.html) · [Rust Fuzz Book](https://rust-fuzz.github.io/book/) · [cargo-mutants](https://mutants.rs/) · [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) · [Miri](https://github.com/rust-lang/miri) · [loom](https://github.com/tokio-rs/loom) · [shuttle](https://github.com/awslabs/shuttle) · [turmoil](https://github.com/tokio-rs/turmoil) · [madsim](https://github.com/madsim-rs/madsim) · [Kani](https://model-checking.github.io/kani/) · [hax](https://github.com/pereq-dev/hax) · [dudect-bencher](https://github.com/rozbb/dudect-bencher) · [Wycheproof](https://github.com/C2SP/wycheproof) · [bolero](https://github.com/camshaft/bolero)

**Sans-IO and verification:** [str0m](https://github.com/algesten/str0m) · [quinn](https://github.com/quinn-rs/quinn) · [Firezone on sans-IO](https://www.firezone.dev/blog/sans-io) · [Signal SPQR](https://github.com/signalapp/SparsePostQuantumRatchet) · [Signal blog](https://signal.org/blog/spqr/)

**Supply chain:** [arrayref incident](https://blog.rust-lang.org/2026/08/20/supply-chain-attack-on-arrayref/) · [Malicious crate policy](https://blog.rust-lang.org/2026/02/13/crates.io-malicious-crate-update/) · [cargo-deny](https://embarkstudios.github.io/cargo-deny/) · [cargo-vet](https://mozilla.github.io/cargo-vet/) · [cargo-auditable](https://github.com/rust-secure-code/cargo-auditable) · [cargo-geiger](https://github.com/rust-secure-code/cargo-geiger) · [Betterleaks](https://github.com/betterleaks/betterleaks) · [Gitleaks](https://github.com/gitleaks/gitleaks) · [CodeQL languages](https://codeql.github.com/docs/codeql-overview/supported-languages-and-frameworks/) · [Semgrep languages](https://semgrep.dev/docs/supported-languages) · [SLSA 1.2](https://slsa.dev/spec/v1.2/build-track-basics) · [Artifact attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations) · [Signal reproducible builds](https://github.com/signalapp/Signal-Android/blob/main/reproducible-builds/README.md) · [Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)

**UI:** [Tauri](https://v2.tauri.app/) · [Slint](https://docs.slint.dev/latest/docs/slint/) · [Slint changelog](https://github.com/slint-ui/slint/blob/master/CHANGELOG.md) · [Dioxus](https://github.com/DioxusLabs/dioxus) · [egui](https://github.com/emilk/egui) · [Iced](https://github.com/iced-rs/iced) · [Makepad](https://github.com/makepad/makepad) · [AccessKit](https://github.com/AccessKit/accesskit) · [UniFFI](https://github.com/mozilla/uniffi-rs) · [flutter_rust_bridge](https://github.com/fzyzcjy/flutter_rust_bridge) · [Compose desktop accessibility](https://kotlinlang.org/docs/multiplatform/compose-desktop-accessibility.html)

**Messengers:** [libsignal](https://github.com/signalapp/libsignal) · [Element X Android](https://github.com/element-hq/element-x-android) · [Delta Chat desktop](https://github.com/deltachat/deltachat-desktop) · [chatmail core](https://github.com/chatmail/core) · [Robrix](https://github.com/project-robius/robrix) · [FluffyChat](https://github.com/krille-chan/fluffychat)

**End-to-end:** [Maestro](https://docs.maestro.dev/) · [Tauri WebDriver](https://v2.tauri.app/develop/tests/webdriver/) · [Appium Windows driver](https://github.com/appium/appium-windows-driver) · [Shadow](https://shadow.github.io/docs/guide/supported_platforms.html) · [Chutney mirror](https://github.com/torproject/chutney) · [Meshtasticator](https://meshtastic.org/docs/software/meshtasticator/) · [Reticulum interfaces](https://reticulum.network/manual/interfaces.html)

**Hooks and agents:** [lefthook](https://github.com/evilmartians/lefthook) · [Evaluating AGENTS.md](https://arxiv.org/abs/2602.11988) · [Impact of AGENTS.md on efficiency](https://arxiv.org/abs/2601.20404) · [Claude Code memory](https://code.claude.com/docs/en/memory) · [Claude Code best practices](https://code.claude.com/docs/en/best-practices) · [Codex AGENTS.md](https://developers.openai.com/codex/guides/agents-md)
