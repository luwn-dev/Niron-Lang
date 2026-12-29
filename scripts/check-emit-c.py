"""Compile the same input via Cranelift and C, then compare observations."""
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
compiler = Path(sys.argv[1]).resolve(strict=True)
windows = sys.platform == "win32"
cc = ["zig", "cc", "-target", "x86_64-windows-gnu"] if windows else ["cc"]
libs = ["-lshell32"] if windows else []
suffix = ".exe" if windows else ""


def observe(command, *args):
    result = subprocess.run([command, *args], capture_output=True, timeout=30)
    return result.returncode, result.stdout, result.stderr


def compare(work, source, expected, *args):
    native = work / ("native" + suffix)
    app = work / ("emitted" + suffix)
    unit = work / "program.c"
    subprocess.run([compiler, "build", source, "-o", native], check=True)
    data = subprocess.check_output([compiler, "emit", "c", source])
    if data != subprocess.check_output([compiler, "emit", "c", source]):
        raise ValueError("non-deterministic C output")
    unit.write_bytes(data)
    baseline = observe(native, *args)
    if baseline[:2] != expected:
        raise ValueError((source, expected, baseline))
    with_backend = observe(compiler, "run", source, "--backend", "c", "--args", *args)
    if with_backend != baseline:
        raise ValueError((source, baseline, with_backend))
    for level in ("-O0", "-O2"):
        subprocess.run([*cc, "-std=c11", level, unit, root / "runtime/console.c",
                        "-o", app, *libs], check=True)
        actual = observe(app, *args)
        if actual != baseline:
            raise ValueError((source, level, baseline, actual))


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    compare(work, root / "examples/scalars.nrn", (0, b"33\ntrue\n"))
    src = work / "scalar.nrn"
    src.write_text("""fn observe(x Int) returns Int
    print(x)
    return x

fn add(x Int, y Int) returns Int
    return x + y

fn main
    print(add(observe(3), observe(2)))
    var end = 5
    for i from 0 to end
        end = 1
        if i == 1
            continue
        if i == 3
            break
        print(i)
    while end < 3
        end = end + 1
    if end == 3
        print(-7 % 4)
    else
        print(0)
    print(argc())
""", encoding="utf-8")
    compare(work, src, (0, b"3\n2\n5\n0\n2\n-3\n2\n"), "one", "two")
    for line in ("print(9223372036854775807 + 1)", "print(1 / 0)", "assert(false)"):
        src.write_text(f"fn main\n    {line}\n", encoding="utf-8")
        compare(work, src, (1, b""))
    compare(work, root / "examples/ownership.nrn", (0, b"42\n21\n42\n"))
    compare(work, root / "examples/loops.nrn", (0, b"8\n4\n"))
    compare(work, root / "examples/borrow.nrn", (0, b"42\n"))
    src.write_text(r'''fn greeting(name Text) returns Text
    return "Hi " + name

fn main
    var items = int_list()
    push(items, 42)
    var copy = list_slice(items, 0, 1)
    list_set(items, 0, 0)
    print(pop(copy))
    var bytes = utf8_encode(greeting("🌿"))
    var part = buffer_slice(bytes, 3, 7)
    print(utf8_decode(part))
    print(text_slice("Я\0BC", 2, 5))
    print("first" + "!" != "second")
''', encoding="utf-8")
    compare(work, src, (0, "42\n🌿\n\0BC\ntrue\n".encode()))
    compare(work, root / "examples/results.nrn", (0, b"invalid index\nmissing\n2\n"))
    compare(work, root / "examples/records.nrn", (0, b"40\n44\n2.5\ntrue\n"))
    compare(work, root / "examples/field-borrows.nrn", (0, b"11\n22\n33\n2\n"))
    module = root / "examples/interop/export.nrn"
    for mode, name in (("header", "api.h"), ("imports", "imports.h"), ("library", "api.c")):
        data = subprocess.check_output([compiler, "emit", mode, module])
        (work / name).write_bytes(data)
    host = work / "host.c"
    host.write_text('''#include "api.h"
#include "imports.h"
int64_t from_host(int64_t x) { return x + 1; }
int main(void) {
    return niron_api_scale(20, 2.0) != 42.0 || niron_api_add(20, 22) != 42;
}
''', encoding="utf-8")
    probe = work / ("probe" + suffix)
    subprocess.run([*cc, "-std=c11", "-DNIRON_LIBRARY", "-O2", host, work / "api.c",
                    root / "runtime/console.c", "-o", probe, *libs], check=True)
    subprocess.run([probe], check=True)
    # A C implementation with a mismatched return type must fail before linking.
    host.write_text('#include "imports.h"\ndouble from_host(int64_t x) { return x; }\n',
                    encoding="utf-8")
    mismatch = subprocess.run([*cc, "-std=c11", "-c", host, "-o", work / "bad.o"],
                              capture_output=True)
    if mismatch.returncode == 0 or b"from_host" not in mismatch.stderr:
        raise ValueError(("foreign signature mismatch not diagnosed", mismatch))
    src.write_text("extern fn zeta(x Float64, y Int) returns Float64\nextern fn alpha\n",
                   encoding="utf-8")
    imports = subprocess.check_output([compiler, "emit", "imports", src])
    if imports.index(b"void alpha(void);") >= imports.index(b"double zeta(double, int64_t);"):
        raise ValueError("unsorted imports")
    src.write_text("extern fn alpha\nextern fn zeta(x Float64, y Int) returns Float64\n",
                   encoding="utf-8")
    if imports != subprocess.check_output([compiler, "emit", "imports", src]):
        raise ValueError("imports depend on declaration order")
    for reserved in ("int64_t", "switch", "class", "user__id", "_reserved"):
        src.write_text(f"extern fn alpha\nextern fn {reserved}\n", encoding="utf-8")
        status, out, err = observe(compiler, "emit", "imports", src)
        if status != 2 or out or b"cannot declare" not in err:
            raise ValueError((reserved, status, out, err))
    for ty in ("Text", "Buffer", "Bool"):
        src.write_text(f"pub fn bad(x {ty})\n    return\n", encoding="utf-8")
        for mode in ("library", "header"):
            status, out, err = observe(compiler, "emit", mode, src)
            if status != 2 or out or b"cannot export" not in err:
                raise ValueError((ty, mode, status, out, err))
    src.write_text("test math\n    assert(6 * 7 == 42)\n", encoding="utf-8")
    subprocess.run([compiler, "test", src, "--backend", "c"], check=True)
    subprocess.run([compiler, "build", root / "examples/scalars.nrn", "--backend", "c",
                    "--opt", "size", "-o", work / ("sized" + suffix)], check=True)
    if observe(work / ("sized" + suffix)) != (0, b"33\ntrue\n", b""):
        raise ValueError("size-optimized build changed behavior")
