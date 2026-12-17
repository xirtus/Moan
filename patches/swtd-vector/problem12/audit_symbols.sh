set -e
for target in build/CMakeFiles/Problem12Shot.dir build/CMakeFiles/Problem12.dir; do
    for src in ui/Look ui/Render PluginEditor; do
        nm -u "$target/src/$src.cpp.o" > "$target/src/$src.symbols"
        if grep -E 'BitmapData|ImageCache|ImageFileFormat|(_png|_jpg|_jpeg)\b' "$target/src/$src.symbols"; then
            echo "FAIL $target $src"
            exit 1
        fi
        echo "PASS $target $src"
    done
done
