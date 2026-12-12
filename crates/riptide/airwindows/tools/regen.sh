#!/bin/sh
# Regenerate src/algos/*.rs and src/registry.rs from the Surge XT airwindows sources.
# usage: tools/regen.sh [surge_checkout] [ast_dir]
set -e
SURGE=${1:-$HOME/Projects/_refs/surge}
AST=${2:-/private/tmp/claude-501/riptide-ref/airwindows/ast}
HERE=$(cd "$(dirname "$0")/.." && pwd)
S=$SURGE/libs/airwindows
mkdir -p "$AST"
for p in $S/src/*Proc.cpp; do
  n=$(basename $p Proc.cpp)
  [ "$n" = DeEss ] && continue   # retired upstream (registered as NoOp)
  if [ ! -s "$AST/$n.json" ]; then
    printf '#include "%s.cpp"\n#include "%sProc.cpp"\n' $n $n > "$AST/tu_$n.cpp"
    clang++ -std=c++17 -fsyntax-only -w -DAudioEffectX=AirWinBaseClass -DVstPlugCategory=long \
      -DSURGE_INCLUDE_AIRWINDOWS=1 -I$S/include -I$S/src -Xclang -ast-dump=json \
      -Xclang -ast-dump-filter=$n "$AST/tu_$n.cpp" > "$AST/$n.json"
  fi
done
python3 "$HERE/tools/transpile.py" "$AST" "$S/src" "$HERE/src/algos"
python3 "$HERE/tools/gen_registry.py" "$S/src/AirWinBaseClass_pluginRegistry.cpp" "$HERE/src"
for f in "$HERE"/src/algos/*.rs; do rustfmt --edition 2021 "$f" || true; done
