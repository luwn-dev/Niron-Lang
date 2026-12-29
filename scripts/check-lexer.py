"""Cross-check a Niron-written scanner against independent byte patterns."""
from pathlib import Path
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
    i = 0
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


with tempfile.TemporaryDirectory() as work:
    app = Path(work) / ("lexer.exe" if sys.platform == "win32" else "lexer")
    subprocess.run([compiler, "build", source, "-o", app], check=True)
    check([compiler, "run", source, "--args"], source)
    for example in sorted((root / "examples").rglob("*")):
        if example.suffix in (".nrn", ".niron"):
            check([app], example)
    fixture = Path(work) / "scanner input.nrn"
    for data in (
        b"", b"# comment", b"Ab_z9 12.3 7. 1.2.3 == != <= >= - + * / %\r\n",
        '"🌿 # знак" # мир'.encode(), rb'"\n\r\t\0\"\\"', b"!",
        b'"unfinished', b'"line\nbreak"', b'"bad\\q"', b'"trailing\\', b"12\t3",
    ):
        fixture.write_bytes(data)
        check([app], fixture)
