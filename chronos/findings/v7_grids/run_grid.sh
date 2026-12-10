#!/bin/bash
# Executes the pre-registered grid in findings/v7_grids/RUNLIST.tsv, 8-way parallel.
cd "$(dirname "$0")/../.." || exit 1
N=0
while IFS=$'\t' read -r name seed ticks; do
  [ -z "$name" ] && continue
  [ -f "findings/v7_grids/runs/${name}.csv" ] && continue
  ./target/release/chronos --seed "$seed" --ticks "$ticks" --every 500 \
    --rules "findings/v7_grids/configs/${name}.toml" \
    --csv "findings/v7_grids/runs/${name}.csv" > "findings/v7_grids/runs/${name}.log" 2>&1 &
  N=$((N+1))
  if [ $((N % 8)) -eq 0 ]; then wait; fi
done < findings/v7_grids/RUNLIST.tsv
wait
echo "=== GRID COMPLETE: $N runs ==="
