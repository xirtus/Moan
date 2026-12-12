#!/bin/bash
# Compare the Rust port against Dexed's C++ core for every factory voice.
B=$1; R=$2; C=$3; fail=0; total=0; silent=0
for f in $B/*.syx; do for v in $(seq 0 31); do for e in 0 1 2; do
  set -- 36 127 0  60 100 64  84 40 127  96 70 0
  for k in 1 2 3 4; do
    case $k in 1) n=36; vel=127; w=0;; 2) n=60; vel=100; w=64;; 3) n=84; vel=40; w=127;; 4) n=103; vel=70; w=0;; esac
    total=$((total+1))
    if ! cmp -s <($R $f $v $e $n $vel 300 220 $w) <($C $f $v $e $n $vel 300 220 $w); then fail=$((fail+1)); echo "DIFF $(basename $f) v$v e$e n$n"; fi
  done
done; done; done
echo "total=$total fail=$fail"
