Tools for the Airwindows port (dev only, not built into the crate).

regen.sh        Regenerate src/algos/*.rs and src/registry.rs from a Surge XT checkout:
                dumps clang's typed JSON AST per algorithm and runs transpile.py + gen_registry.py.
transpile.py    clang-AST -> Rust translator (keeps every C++ conversion explicit).
overrides.py    Hand translations of the 5 display methods that use std::string / a lambda.
gen_registry.py Registry (ids, display order, groups, names) from AirWinBaseClass_pluginRegistry.cpp.
gen_meta.py     src/meta.rs (static parameter metadata) from the harness' meta.txt.
ref/            C++ reference harness (build.sh builds Surge's libs/airwindows with
                -ffp-contract=off -fwrapv, zero-filled operator new, one fork per run) whose
                output tests/cpp_compare.rs compares against:
                  sh ref/build.sh && ./harness <outdir>
                  AW_REF_DIR=<outdir> cargo test -p symp-riptide-airwindows --release --test cpp_compare
