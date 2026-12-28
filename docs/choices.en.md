# Enums and match in the development compiler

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

Payloads can be scalars, FileStatus, Text, or copyable structs and enums. The compiler rejects recursive inline types and direct or nested unique owners such as Buffer and IntList. Move-aware patterns, generic Result and Option, catch-all arms and match expressions remain future work.

The ABI inventory marks these internal layouts with `is_enum: true` in records. The eight-byte tag at offset zero uses declaration order starting at zero. Each variant has a separate slot described by fields. Unit variants have size zero. Inactive slots are zeroed, and retaining or releasing an inactive Text handle does nothing. This representation trades space for straightforward cleanup and is private to the compiler. Passing aggregates to C remains unsupported.

## Everyday commands and spellings

Run `niron help aliases` to see the list. The short CLI commands c, b, r, t and fmt accept the same flags as check, build, run, test and format.

- `push(items, value)` and `pop(items)` select the Buffer or IntList operation by type, including nested fields. User declarations take precedence. Explicit buffer_push, buffer_pop, list_push and list_pop always remain available.
- `bark value` exits the current function like `return value`. Bare `bark` exits a void function. Use `return (expression)` for a parenthesized expression. Both `bark(x)` and `bark (x)` call a user function. Use break to exit a loop.
- The formatter preserves spelling by default. Full style expands a return written with bark. Short style keeps existing return statements as written. Neither style rewrites push/pop, which require symbol and type resolution.

## Scope of the language

Niron Lang targets general applications with Cranelift, dynamic allocation and growable collections. The separate [Niron-SDO](https://github.com/luwn-dev/Niron-SDO) project inspired the spelling bark. A future optional analysis could check allocation budgets for selected functions. No such mode is implemented. An allocation inside a loop, an unknown external call or recursion would need an explicit bound before any guarantee could be made.
