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
    for line in ("print(1.25)", "print(to_float64(42))"):
        src.write_text(f"fn main\n    {line}\n", encoding="utf-8")
        status, out, err = observe(compiler, "emit", "c", src)
        if status != 2 or out or b"C preview" not in err:
            raise ValueError((line, status, out, err))
    src.write_text("test math\n    assert(6 * 7 == 42)\n", encoding="utf-8")
    subprocess.run([compiler, "test", src, "--backend", "c"], check=True)
    subprocess.run([compiler, "build", root / "examples/scalars.nrn", "--backend", "c",
                    "--opt", "size", "-o", work / ("sized" + suffix)], check=True)
    if observe(work / ("sized" + suffix)) != (0, b"33\ntrue\n", b""):
        raise ValueError("size-optimized build changed behavior")
