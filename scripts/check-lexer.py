"""Cross-check a Niron-written scanner against independent byte patterns."""
from pathlib import Path
import json
import re
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
source = root / "examples/lexer.nrn"
compiler = Path(sys.argv[1]).resolve(strict=True)
token = re.compile(
    rb'(?P<trivia>[ \r\n]+|#[^\n]*)'
    rb'|(?P<word>[a-zA-Z_][a-zA-Z_0-9]*)'
    rb'|(?P<float>[0-9]+\.[0-9]+)|(?P<integer>[0-9]+)'
    rb'|(?P<text>"(?:[^"\\\r\n]|\\[nrt0"\\])*")'
    rb'|(?P<punctuation>[(),.])'
    rb'|(?P<operator>[=!<>]=|[+*/%<>-])|(?P<assign>=)'
)


def expected(data):
    i = 3 if data.startswith(b"\xef\xbb\xbf") else 0
    while i < len(data):
        match = token.match(data, i)
        if match is None:
            yield "invalid_text" if data[i] == 34 else "unexpected_byte"
            yield str(i)
            yield str(i + 1)
            return
        if match.lastgroup != "trivia":
            yield match.lastgroup
            yield str(i)
            yield str(match.end())
        i = match.end()


def check(command, path):
    result = subprocess.run([*command, path], capture_output=True, check=True, timeout=60)
    actual = result.stdout.decode("utf-8").splitlines()
    reference = list(expected(path.read_bytes()))
    if actual != reference:
        i = next(
            (i for i, (a, b) in enumerate(zip(actual, reference)) if a != b),
            min(len(actual), len(reference)),
        )
        raise ValueError(f"{path} output line {i + 1}: {actual[i:i+3]} vs {reference[i:i+3]}")

    rust = subprocess.run([compiler, "tokens", path], capture_output=True, timeout=30)
    binary = subprocess.run([compiler, "tokens", path, "--nice-records"],
                            capture_output=True, timeout=30)
    if any(t in ("unexpected_byte", "invalid_text") for t in reference):
        for result in (rust, binary):
            if result.returncode != 1 or result.stdout or not result.stderr:
                raise ValueError(f"{path}: expected a lexical error, got {result}")
        return
    rust.check_returncode()
    binary.check_returncode()
    report = json.loads(rust.stdout)
    flat = []
    data = path.read_bytes()
    ranks = bytearray(len(data))
    kinds = ["word", "integer", "float", "text", "operator", "assign", "punctuation"]
    for token_range in report["tokens"]:
        kind, start, end = (token_range[k] for k in ("kind", "start", "end"))
        flat.extend([kind, str(start), str(end)])
        ranks[start] = kinds.index(kind) + 1
        ranks[start + 1:end] = bytes([8]) * (end - start - 1)
    if report["schema_version"] != 1 or flat != actual:
        raise ValueError(f"Rust/Niron token mismatch for {path}")
    if binary.stdout[::2] != data or binary.stdout[1::2] != ranks:
        raise ValueError(f"NiCE records changed token ranges or source bytes for {path}")


with tempfile.TemporaryDirectory() as work:
    app = Path(work) / ("lexer.exe" if sys.platform == "win32" else "lexer")
    subprocess.run([compiler, "build", source, "-o", app], check=True)
    check([compiler, "run", source, "--args"], source)
    for example in sorted((root / "examples").rglob("*")):
        if example.suffix in (".nrn", ".niron"):
            check([app], example)
    fixture = Path(work) / "scanner input.nrn"
    for data in (
        b"", b"# comment", b"\xef\xbb\xbf# header\r\nfn main\r\n    print(42)",
        'print("🌿中文") # test'.encode(), b"Ab_z9 12.3 7. 1.2.3 == != <= >= - + * / %\r\n",
        '"🌿 # знак" # мир'.encode(), rb'"\n\r\t\0\"\\"', b"!",
        b'"unfinished', b'"line\nbreak"', b'"bad\\q"', b'"trailing\\', b"12\t3",
    ):
        fixture.write_bytes(data)
        check([app], fixture)

    if "--scanner-only" in sys.argv:
        print("Scanner matched the Rust and Python token streams")
        sys.exit(0)

    # Validate raw inputs before tokenization and distinguish encoding from file errors.
    reader = Path(work) / ("read-text.exe" if sys.platform == "win32" else "read-text")
    subprocess.run([compiler, "build", root / "examples/read-text.nrn", "-o", reader], check=True)

    def lines(program, path):
        return subprocess.check_output([program, path], timeout=30)

    fixture.unlink()
    if lines(reader, fixture) != b"not_found\n":
        raise ValueError("unexpected status for missing file")
    for data in (b"", b"A\0B", b"a" * 255 + "🌿кошка".encode()):
        fixture.write_bytes(data)
        if lines(reader, fixture) != data + b"\n":
            raise ValueError("UTF-8 text changed")
    for damaged in (b"\x80", b"\xed\xa0\x80", b"\xc0\x80", b"\xf4\x90\x80\x80", b"\xf0\x90"):
        fixture.write_bytes(b"a" * 255 + damaged)
        if lines(reader, fixture) != b"invalid UTF-8 at byte\n255\n":
            raise ValueError("incorrect invalid UTF-8 offset")
        if lines(app, fixture) != b"invalid_utf8\n255\n":
            raise ValueError("invalid input reached the scanner")
