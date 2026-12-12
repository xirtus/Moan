#!/bin/sh
S=${SURGE:-$HOME/Projects/_refs/surge}/libs/airwindows
mkdir -p obj
FL="-std=c++17 -O2 -ffp-contract=off -fwrapv -w -DAudioEffectX=AirWinBaseClass -DVstPlugCategory=long -DSURGE_INCLUDE_AIRWINDOWS=1 -I$S/include -I$S/src"
for f in $S/src/*.cpp; do clang++ $FL -c $f -o obj/$(basename $f .cpp).o & done; wait
clang++ $FL harness.cpp obj/*.o -o harness
