#!/bin/sh
# quality of all given repositories at once: run.sh <folder of repositories> <names...>
R=$1; shift; cd "$(dirname "$0")" && cargo build --release 2>&1 | grep -E "^(warning|error)|-->" && exit 1
for r in "$@"; do timeout 60 target/release/bench quality "$R/$r" > "$R/../q-$r.txt" 2>&1 & done; wait
for r in "$@"; do echo "$r:"; sed -n 2,5p "$R/../q-$r.txt"; done
