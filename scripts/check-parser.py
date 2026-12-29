"""Check the Niron expression parser against compiled Niron and fixed syntax trees."""
import operator
from pathlib import Path
import random
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
compiler = Path(sys.argv[1]).resolve(strict=True)
ops = {"+": operator.add, "-": operator.sub, "*": operator.mul,
       "<": operator.lt, ">": operator.gt, "<=": operator.le, ">=": operator.ge,
       "==": operator.eq, "!=": operator.ne}


def calculate(nodes):
    stack = []
    for token, count in nodes:
        if count == 0:
            stack.append(int(token))
        elif count == 1 and token == "-":
            stack.append(-stack.pop())
        elif count == 2:
            right = stack.pop()
            stack.append(ops[token](stack.pop(), right))
        else:
            raise ValueError(nodes)
    if len(stack) != 1:
        raise ValueError(nodes)
    return str(stack[0]).lower()


with tempfile.TemporaryDirectory() as work:
    app = Path(work) / ("parser.exe" if sys.platform == "win32" else "parser")
    subprocess.run([compiler, "build", root / "examples/parser.nrn", "-o", app], check=True)

    def parse(source):
        output = subprocess.check_output([app, source], timeout=10).decode().splitlines()
        assert len(output) % 2 == 0, (source, output)
        return list(zip(output[::2], map(int, output[1::2])))

    fixed = {
        "api.sum(a.b, now())": [("api", 0), ("sum", 0), (".", 2), ("a", 0),
                                ("b", 0), (".", 2), ("now", 0), ("(", 1), ("(", 3)],
        'show("мир", 2.5)': [("show", 0), ('"мир"', 0), ("2.5", 0), ("(", 3)],
        "8 / 2 % 3": [("8", 0), ("2", 0), ("/", 2), ("3", 0), ("%", 2)],
        "20 + 11 * 2": [("20", 0), ("11", 0), ("2", 0), ("*", 2), ("+", 2)],
    }
    for source, expected in fixed.items():
        actual = parse(source)
        assert actual == expected, (source, actual)
    for source, offset in [("", 0), ("2 +", 3), ("(1", 2), ("a.", 2), ("2 3", 2),
                           ("f(1,)", 4), ("f(,2)", 2), ('"猫" + )', 8), ("!3", 0),
                           ("1 + * 2", 4), ("(" * 65 + "1" + ")" * 65, 64)]:
        actual = parse(source)
        assert actual == [("error", offset)], (source, actual)
    rng = random.Random(310)
    cases = ["20 + 11 * 2", "8 - 3 - 1", "-(5 + 2) * 3", "2 * -3 < 1 == 4 >= 4"]
    for _ in range(64):
        expr = str(rng.randrange(10))
        for _ in range(5):
            if rng.randrange(4) == 0:
                expr = f"({expr})"
            expr += " " + rng.choice("+-*") + " " + str(rng.randrange(10))
        cases.append(expr)
    program = Path(work) / "reference.nrn"
    program.write_text("fn main\n" + "".join(f"    print({e})\n" for e in cases), encoding="utf-8")
    reference = subprocess.check_output([compiler, "run", program], timeout=90).decode().splitlines()
    for expr, expected in zip(cases, reference, strict=True):
        result = calculate(parse(expr))
        assert result == expected, (expr, result, expected)
    print(f"Expression parser matched {len(cases)} compiled expressions, 4 trees and 11 errors")
