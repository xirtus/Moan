set -e
export HOME="$(mktemp -d)"
export CFFIXED_USER_HOME="$HOME"
mkdir -p "$HOME/Documents" "$HOME/Library"
for mode in panel faders zoom matrix; do
    suffix="-$mode"
    view=panel
    extra=""
    if [ "$mode" = zoom ]; then
        pref="$HOME/Library/Application Support/swtdr34mz"
        mkdir -p "$pref"
        echo '<PROPERTIES><VALUE name="sectionzoom" val="1"/></PROPERTIES>' > "$pref/help.settings"
    fi
    case "$mode" in
        panel) suffix="" ;;
        faders) view=faders ;;
        zoom) extra="FILTERS" ;;
        matrix) extra="MOD MATRIX" ;;
    esac
    KR_LAYOUT=1 SWTD_NO_FIT=1 "$1" "$2$suffix.png" 1 1 "$view" "$extra" > "$2$suffix.log"
    sed '$d' "$2$suffix.log" > "$2$suffix.tsv"
    cmp "original$suffix.tsv" "$2$suffix.tsv"
done
