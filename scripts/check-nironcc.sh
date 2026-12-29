#!/bin/sh
# Linux x86-64. Set NIRON_CC, NIRON and NIRON_NICE to absolute paths or use PATH.
set -eu
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cd "$d"
niron=${NIRON:-niron}

# NironCC emits an ELF object. Exercise its loops, branches and integer ABI.
"${NIRON_CC:-nironcc}" -c >rank.o <<'C'
int sample_rank(int index) {
    int rank = index;
    while (rank >= 21) {
        rank = rank - 21;
    }
    return rank;
}
C
# Niron Int uses a wider ABI than NironCC int.
"${CC:-cc}" -std=c11 -O2 -x c -c -o bridge.o - <<'C'
#include <stdint.h>
extern int sample_rank(int);
int64_t nice_rank(int64_t index) {
    if (index < 0 || index >= 21846) return -1;
    return sample_rank((int)index);
}
C

# Cover every byte/rank combination and cross the first NiCE frame boundary.
cat >records.nrn <<'NRN'
extern fn nice_rank(index Int) returns Int

fn main
    var pairs = buffer()
    for i from 0 to 21846
        let rank = nice_rank(i)
        if rank != i % 21
            print("unexpected rank")
            return
        push(pairs, i % 256)
        push(pairs, rank)
    print(file_write("pairs.bin", pairs))
NRN
"$niron" run records.nrn --library bridge.o --library rank.o >status
grep -qx ok status
test "$(wc -c <pairs.bin)" -eq 43692
"$niron" nice pack <pairs.bin >pairs.nice
"$niron" nice verify <pairs.nice
"$niron" nice unpack <pairs.nice >restored.bin
cmp pairs.bin restored.bin
echo 'NironCC, Niron Lang and NiCE passed 21846 records'
