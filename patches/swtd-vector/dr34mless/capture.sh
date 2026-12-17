set -e
export HOME="$(mktemp -d)"
export CFFIXED_USER_HOME="$HOME"
mkdir -p "$HOME/Documents" "$HOME/Library"
for view in panel studio; do
for layer in 0 1 2; do
    suffix="-$view-$layer"
    if [ "$view-$layer" = panel-0 ]; then suffix=""; fi
    DD_LAYOUT=1 "$1" "$2$suffix.png" 1 1 "$view" "$layer" > "$2$suffix.log"
    sed '$d' "$2$suffix.log" > "$2$suffix.tsv"
    cmp "original$suffix.tsv" "$2$suffix.tsv"
done
done
