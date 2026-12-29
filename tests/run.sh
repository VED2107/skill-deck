#!/usr/bin/env bash
# Start a separate test copy with its own data folder, drive it, stop it.   run.sh [--quick] step...
cd "$(dirname "$0")/.."; export SKILL_DECK_DATA="${SKILL_DECK_DATA:-$(cygpath -m "$TEMP")/skill-deck-test}" SKILL_DECK_INSTANCE=test$RANDOM; mkdir -p "$SKILL_DECK_DATA"
a=(); [ "$1" = --quick ] && { a=(--resident --session none); shift; }
[ -f "$SKILL_DECK_DATA/config.json" ] || echo '{"hotkey":"Ctrl+Alt+Shift+F11"}' > "$SKILL_DECK_DATA/config.json"
"${EXE:-target/debug/skill-deck.exe}" "${a[@]}" 2> run.err & j=$!; p=; for i in $(seq 40); do p=$(ps -p $j | awk '/skill-deck/{print $4}'); [ -n "$p" ] && break; sleep 0.1; done; [ -n "$p" ] || { echo 'NO PROCESS'; exit 1; }
for i in $(seq 20); do powershell -NoProfile -ExecutionPolicy Bypass -File tests/window.ps1 $p size > /dev/null && break; sleep 0.3; done
powershell -NoProfile -ExecutionPolicy Bypass -File tests/window.ps1 $p wait:${SETTLE:-2500} "$@"; taskkill //PID $p //F > /dev/null 2>&1; head -c 600 run.err; rm -f run.err
