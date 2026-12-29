#!/bin/sh
# Linux x86-64, host compiler plus NironCC built by Puppy.
set -eu
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
compiler=${NIRON:-niron}
"$compiler" build examples/emit-expression.nrn -o "$d/emit"
cd "$d"
cat >host.c <<'C'
extern int transform(int);
int main(void) {
    if (transform(-1) || transform(256)) return 1;
    for (int x = 0; x <= 255; ++x)
        if (transform(x) != (x + 2) * (x - 3) - (-4)) return 2;
    return 0;
}
C
./emit '(x + 2) * (x - 3) - (-4)' >transform.c
"${NIRON_CC:-nironcc}" -c <transform.c >transform.o
"${CC:-cc}" host.c transform.o -o test
./test
"${CC:-cc}" -std=c11 -Wall -Werror host.c transform.c -o host
./host
for expr in 'x*x*x*x' '256' '01' '1.0' 'x/2' 'x()' 'x.b' 'x;' 'x + ' '"text"' 'x+x+x+x+x+x+x+x+x+x+x+x+x'; do
    ./emit "$expr" >message
    grep -q "^#error " message
    if grep -Eq 'int transform|[;{}]' message; then exit 1; fi
done
echo 'Niron-generated C matched NironCC and the host compiler on 256 byte inputs'
