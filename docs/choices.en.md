# Enums and match in Niron 0.2.4

[Русский](choices.ru.md) · [Runnable example](../examples/choices.nrn)

Run `niron r examples/choices.nrn`. The output is `invalid index` and then `2`. The missing reading skips one iteration.

```text
enum Reply
    Found(Text)
    Missing

fn describe(reply Reply) returns Text
    match reply
        Found(message)
            return message
        Missing
            return "no reply"
```

Construct a value with `Reply.Found("hello")` or `Reply.Missing`. Each variant carries zero or one value. Group multiple values in a struct. A `pub enum` exports its constructors, e.g. `api.Reply.Found("hello")`. Imported types retain their module identity.

A match statement evaluates its input once. List every variant exactly once in any order. An arm takes an immutable local binding when the variant carries a value. The binding ends with the arm. There is no fallthrough. Only arms that reach the next statement affect which owners can still be used. Returning from every arm satisfies the function return check. E122 covers invalid variants, missing or duplicate arms and direct payload access. FileStatus accepts the same syntax with ok, not_found, permission_denied, invalid_path and io_error.

Payloads can be scalars, FileStatus, Text, or copyable structs and enums. The compiler rejects recursive inline types and direct or nested unique owners such as Buffer, IntList and FileHandle. Move-aware patterns and match expressions remain future work.

Built-in `Option(T)` and `Result(T, E)` follow the same rules. Use `Option(Int).None` for a missing value and `Option(Int).Some(42)` for a present value. Match `Result(Int, Text)` using `Ok(value)` and `Err(message)`. See [nested example](../examples/results.nrn).

The ABI inventory marks these internal layouts with `is_enum: true` in records. The eight-byte tag at offset zero uses declaration order starting at zero. Each variant has a separate slot described by fields. Unit variants have size zero. Inactive slots are zeroed, and retaining or releasing an inactive Text handle does nothing. This representation trades space for straightforward cleanup and is private to the compiler. Passing aggregates to C remains unsupported.

## Everyday commands and spellings

Run `niron help aliases` to see the list. The short CLI commands c, b, r, t and fmt accept the same flags as check, build, run, test and format.

- `push(items, value)` and `pop(items)` select the Buffer or IntList operation by type, including nested fields. User declarations take precedence. Explicit buffer_push, buffer_pop, list_push and list_pop always remain available.
- `bark value` exits the current function like `return value`. Bare `bark` exits a void function. Use `return (expression)` for a parenthesized expression. Both `bark(x)` and `bark (x)` call a user function. Use break to exit a loop.
- The formatter preserves spelling by default. Full style expands a return written with bark. Short style keeps existing return statements as written. Neither style rewrites push/pop, which require symbol and type resolution.

## Scope of the language

Niron Lang targets general applications with Cranelift, dynamic allocation and growable collections. The separate [Niron-SDO](https://github.com/luwn-dev/Niron-SDO) project inspired the spelling bark. A future optional analysis could check allocation budgets for selected functions. No such mode is implemented. An allocation inside a loop, an unknown external call or recursion would need an explicit bound before any guarantee could be made.

## NiCE

Available since 0.2.5. A final `_` arm handles all remaining variants without binding their values. It must cover at least one variant. An existing variant literally named `_` keeps its ordinary meaning.

The [sensor example](../examples/nice.nrn) writes 1,024 byte pairs. The first byte is a reading and the second is a sensor ID (0–20). The optional [Niron-NiCE](https://github.com/luwn-dev/Niron-NiCE) codec packs these records using Genesis A0/A2 frames. Install `niron-nice` on PATH or set `NIRON_NICE` to its executable path. Use a scratch directory and a binary-safe shell (cmd.exe on Windows). The commands overwrite the named outputs.

```sh
niron run /path/to/examples/nice.nrn
niron nice pack < samples.bin > samples.nice
niron nice verify < samples.nice
niron nice unpack < samples.nice > restored.bin
```

Check each exit code before using the output. A failed operation may leave partial data. NiCE expects structured records, not arbitrary files.

On Linux x86-64, run `sh scripts/check-nironcc.sh` with `NIRON`, `NIRON_CC` and `NIRON_NICE` set to absolute executable paths. [NironCC](https://github.com/luwn-dev/Niron-CC) generates a rank function in an ELF object. A small host C adapter widens its result for Niron. The Niron program checks every rank and writes 21,846 records, crossing the first NiCE frame boundary. The script compares the unpacked bytes with the original.

## Token records

Use `niron tokens examples/lexer.nrn` to inspect the production lexer without parsing, resolving imports or running the program. JSON schema 1 reports a kind and a half-open byte range for each token, measured from the beginning of the original UTF-8 file. A BOM counts toward offsets. A lexical error reports diagnostics on stderr and produces no token stream.

For a binary stream use a binary-safe shell and check the status of each command before continuing.

```sh
niron tokens examples/lexer.nrn --nice-records > lexer.pairs
niron nice pack < lexer.pairs > lexer.nice
niron nice verify < lexer.nice
niron nice unpack < lexer.nice > restored.pairs
```

Each pair stores one original byte followed by a rank. Rank 0 preserves trivia, including the BOM, whitespace and comments. The first byte of a word, integer, float, text, operator, assignment or punctuation has rank 1 through 7 respectively. Rank 8 continues the preceding token. The pairs carry no schema identifier. Record the schema version separately. Extracting the first byte of each pair restores the original file exactly.

The codec compresses the annotated stream. The archive can be larger than the unannotated source. The compiler does not require the codec to read a source file.
