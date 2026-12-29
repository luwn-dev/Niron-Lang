"""Run the native Niron sample and cross-check both directions with upstream NiCE."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
niron, codec = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
env = dict(os.environ, NIRON_NICE=str(codec))


def stream(command, data, status=0):
    result = subprocess.run(command, input=data, capture_output=True, env=env)
    if result.returncode != status:
        raise RuntimeError((command, result.returncode, result.stderr))
    return result.stdout


with tempfile.TemporaryDirectory() as work:
    subprocess.run([niron, "run", root / "examples/nice.nrn"], cwd=work, check=True)
    records = (Path(work) / "samples.bin").read_bytes()
    expected = bytes(b for i in range(1024) for b in (i % 256, 20 if i % 64 == 0 else 0))
    if records != expected:
        raise ValueError("unexpected Niron sensor records")

for raw in (records, b"", records * 22):
    packed = stream([niron, "nice", "pack"], raw)
    if packed != stream([codec, "pack"], raw):
        raise ValueError("pack output differs from NiCE")
    if stream([niron, "nice", "verify"], packed):
        raise ValueError("verify must leave stdout empty")
    if stream([niron, "nice", "unpack"], packed) != raw:
        raise ValueError("round trip failed")
    stream([niron, "nice", "verify"], packed[:-1], 2)

stream([niron, "nice", "pack"], bytes([0, 21]), 2)
damaged = bytearray(packed)
damaged[10] ^= 1  # First frame CRC.
stream([niron, "nice", "verify"], damaged, 2)

# Measure token records separately from source size. Tags add information.
totals = [0, 0, 0]
for path in sorted((root / "examples").rglob("*")):
    if path.suffix not in (".nrn", ".niron"):
        continue
    source = path.read_bytes()
    tagged = stream([niron, "tokens", path, "--nice-records"], b"")
    packed = stream([niron, "nice", "pack"], tagged)
    restored = stream([niron, "nice", "unpack"], packed)
    if restored != tagged or restored[::2] != source:
        raise ValueError(f"source archive mismatch for {path}")
    totals = [total + len(data) for total, data in zip(totals, (source, tagged, packed))]
print("Token corpus bytes: source=%d tagged=%d NiCE=%d" % tuple(totals))
