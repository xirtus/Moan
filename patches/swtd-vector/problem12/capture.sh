set -e
export HOME="$(mktemp -d)"
export CFFIXED_USER_HOME="$HOME"
mkdir -p "$HOME/Documents" "$HOME/Library"
profile="$HOME/Library/PROBLEM 12"
mkdir -p "$profile"
printf seen > "$profile/welcome.txt"
for mode in main layer-b osc filter matrix daylight evening stage night; do
    suffix="-$mode"
    layer=0; section=0; scene=0; hq=1
    case "$mode" in
        main) suffix="" ;;
        layer-b) layer=1 ;;
        osc) section=1 ;;
        filter) section=3 ;;
        matrix) section=10 ;;
        daylight) scene=1 ;;
        evening) scene=2 ;;
        stage) scene=3 ;;
        night) scene=4; hq=0 ;;
    esac
    printf 'lightScene=%s\nhq=%s\n' "$scene" "$hq" > "$profile/look.txt"
    P12_LAYOUT=1 SWTD_NO_FIT=1 "$1" "$2$suffix.png" 1 0 "$layer" "$section" 0 0 > "$2$suffix.log"
    sed '1d;$d' "$2$suffix.log" > "$2$suffix.tsv"
    cmp "original$suffix.tsv" "$2$suffix.tsv"
done
