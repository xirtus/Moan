set -e
export HOME="$(mktemp -d)"
export CFFIXED_USER_HOME="$HOME"
mkdir -p "$HOME/Documents" "$HOME/Library"
for mode in welcome full rack faders panel shift; do
    suffix="-$mode"
    if [ "$mode" = full ]; then
        suffix=""
        mkdir -p "$HOME/Library/SCHULTZ"
        printf seen > "$HOME/Library/SCHULTZ/welcome.txt"
    fi
    if [ "$mode" = welcome ]; then mode=full; fi
    SZ_LAYOUT=1 SWTD_NO_FIT=1 "$1" "$2$suffix.png" 0 1 "$mode" > "$2$suffix.log"
    sed '$d' "$2$suffix.log" > "$2$suffix.tsv"
    cmp "original$suffix.tsv" "$2$suffix.tsv"
done
