# Niron Lang development roadmap

[Русский](roadmap.ru.md) · [Core plan](language-core-plan.en.md) · [Design criteria](design-growth.en.md) · [Application milestones](../README.md#roadmap)

Niron Lang is a general-purpose native language. Keep ordinary programs readable, resource ownership predictable and diagnostic ranges useful both in editors and in machine-readable reports. The goal is to rebuild the compiler from Niron source offline and still make external libraries easy to use. Runtime independence, portable installation, self-hosting and an independent bootstrap each have a separate test.

## Starting point

The current compiler uses Rust, typed HIR, Cranelift, a C runtime and platform linking tools. The portable Windows x64 package already supports compiling ordinary programs without installing the source toolchain. A clean Windows installation remains a separate acceptance test.

In 0.2.5 the [lexer experiment](../examples/lexer.nrn) reads a file supplied on the command line. It is an initial exercise for the language. The production compiler still uses [the Rust lexer](../src/syntax/lexer.rs). Before replacing any part, compare token kinds, source ranges and diagnostics on valid and malformed files, including Unicode, indentation, comments, escapes and CRLF.

The [latest published release](https://github.com/luwn-dev/Niron-Lang/releases/latest) is 0.2.4. The [0.2.6 checkpoint](releases/0.2.6.md#english) added collection slices and initial C output. [Checkpoint 0.3.0](releases/0.3.0.md) combines work from several milestones. The 0.2.5–0.2.9 entries below track work without requiring separate releases.

In main, C11 generation covers text, collections, structs, enums, match and file handles. Cranelift and the C emitter consume the same typed HIR. The C-only profile has three direct Rust dependencies, serde, serde_json and tempfile. CI checks the dependency tree, compares emitted C across profiles and compares tokens from the Niron scanner with the reference lexer. Both profiles still use Rust to build the compiler. Full NironCC compatibility remains open.

## Milestones

Future numbers indicate sequencing. A release can combine features. Track unfinished work until its tests pass, even if a later milestone ships first.

| Target | Work and evidence |
|---|---|
| 0.2.5–0.2.6 | Byte access, UTF-8 operations and slices, arguments, lexer prototype, collection slices and concrete error types work. Arrays and wider checks for empty input, bounds, invalid UTF-8 and nested cleanup remain open. |
| 0.2.7 | The [integer map and byte arena](../std/README.md) and built-in Option and Result with copyable payloads are in 0.3.0. Generic collections and user-defined type parameters remain planned. Test inference, specialization size, aliasing and allocation failure. |
| 0.2.8–0.2.9 | C output works with a host compiler. Lower HIR to shared operations as needed. Test a documented C subset with NironCC and reject unsupported operations explicitly. |
| 0.3.0 | Call-scoped views and borrows, [nested results](../examples/results.nrn), [streaming files](../examples/stream.nrn), scalar C ABI imports and exports. Verify failed opens, access modes, owner moves, cleanup and backend compatibility. |
| [0.3.1, main](releases/0.3.1.md) | Niron expression parser and restricted C generator tested with Puppy and NironCC, Pair and Array2, C import headers. Next steps include blocks and declarations, symbol tables, type checking and variable-length generic collections. |
| 0.3.x | Expand integer widths and resource lifetime rules, add interfaces and iteration. Test FFI boundaries, callbacks, imports and exports. Port the lexer, parser, symbol tables and type checks incrementally. |
| 0.4.x | First compiler subset that rebuilds itself via C. Pilot manifests and generated C, Zig and Rust bindings. Continue the interop studies for Python, Java, C++, C#, JavaScript and other [planned targets](../README.md#architecture-audit-and-development-plan). |
| 0.5.x | Broaden self-hosting and the standard library. Test Go, Python and Java adapters, JSON, SQLite and networking. Record five seconds of audio, display the level and save WAV with real and simulated devices. Test a bot command and schedule with a replaceable clock. |
| 0.6.x | Compare two source revisions with fixed files, time, external calls and observations. Distinguish changed tests from changed behavior. Evaluate a native x86-64 backend against the same corpus. |
| 0.7.x | LSP, editor support and linting through the shared frontend. Prototype an in-house linker with relocation and malformed-object tests, starting on Linux x86-64. Retain Windows x64 application checks. |
| 0.8.x | Reproducible package resolution, offline builds and vendoring. Evaluate ARM64 and RISC-V. Report cross-build, emulated and native results separately. |
| 0.9.x–1.0 | Debugger, profiler, measured optimization, stable ABI and documented compatibility. Publish a tested SDK, specification and standard library with migration and regression tests. |

Async follows working resource cleanup and the bot example. Define task scope, cancellation and scheduling before committing to syntax. Keep full and short spellings equivalent, preserve formatting by default and measure the cost of new abstractions.

## How to verify independence

1. Keep Rust and Cranelift as the initial baseline. Compare C and native output for checked arithmetic, evaluation order, diagnostics, cleanup, ABI and observable results. Record compile time, startup, run time, binary size and distribution size before switching defaults.
2. Build the Niron compiler sources with the baseline to obtain A. Use A to rebuild those sources into B, then use B to build C. Run conformance tests at each stage. Compare B and C byte for byte with fixed target, paths and inputs, investigating all differences. Record which subset each compiler accepts.
3. For an independent bootstrap, archive audited generated C, exact source revisions, runtime, build instructions and licenses. Rebuild offline from a declared seed with the Niron toolchain. List any remaining host tools. Self-hosting through an external C compiler alone still requires that compiler.
4. Keep language releases tied to bilingual notes, the website, Windows and Linux CI, package checks and a verified Pages deployment.

## Contracts with other projects

| Project | Scope in Niron Lang |
|---|---|
| [Genesis](https://github.com/luwn-dev/Niron-Genesis) and [Puppy](https://github.com/luwn-dev/Niron-Puppy/blob/main/docs/ROADMAP_TO_GCC.md) | Preserve pinned assembler sources, provenance and seed contracts. Puppy retains its independent path to GCC. Keep early stages bounded and free of compiler dependencies introduced by Lang. |
| [NironCC](https://github.com/luwn-dev/Niron-CC) | The [interop test](../scripts/check-nironcc.sh) uses a generated ELF object and a host C adapter. Check 64-bit arithmetic, constants, byte access, calls, global data, structures and recursion before expanding the C subset. Test Windows and floating-point ABI separately. |
| [Bootstrap](https://github.com/luwn-dev/Niron-Bootstrap/blob/main/docs/PLAN.ru.md) and [Spark](https://github.com/luwn-dev/Niron-Spark) | Follow the offline build plan and keep working reference paths. Spark is a possible future starting environment. No step depends on it today. |
| [NiCE](https://github.com/luwn-dev/Niron-NiCE/blob/main/docs/ROADMAP.md) | Optional codec for structured records. Keep Genesis A0/A2 compatibility. Measure token and IR corpora including metadata, memory, slowdown and expansion before adopting cache compression. |
| [SDO](https://github.com/luwn-dev/Niron-SDO/blob/main/ARCHITECTURE.md) | Separate language for bounded workloads. Preserve proven budgets, linear resources, domain-specific indices, causal ordering, proof erasure and its independent native pipeline. A future adapter must validate boundary data. Only explicitly verified properties carry over. Lang permits dynamic allocation. |
| [Pounce](https://github.com/luwn-dev/Niron-Pounce/blob/main/docs/ROADMAP.md) | Optional GitHub MCP transport for development. Keep it outside compiler and package resolution. |

## Library integration

A proposed `niron add` should record the source and compatible target in `niron.toml`, pin inputs in `niron.lock` and support offline reuse. Check provenance and integrity, disclose build scripts and require explicit permission before executing third-party setup. Start with scalar C signatures, then specify buffers, lifetimes, callbacks, errors and exception containment. Accept generated bindings for supported types, reviewed adapters for complex libraries and actionable errors elsewhere. Keep foreign compilers and managed runtimes optional for projects that do not use them.
