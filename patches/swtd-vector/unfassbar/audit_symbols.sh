set -e
for target in build-render/CMakeFiles/um_render.dir build/CMakeFiles/UnfassbarM.dir; do
   objects="$(find "$target" -path '*/src/Art.cpp.o' | head -1)"
   dir="$(dirname "$objects")"
   for src in Art PluginEditor PanelView Palette; do
       nm -u "$dir/$src.cpp.o" > "$target/$src.symbols"
       if grep -E 'BitmapData|ImageCache|ImageFileFormat|(_png|_jpg|_jpeg)\b' "$target/$src.symbols"; then
           echo "FAIL $target $src"
           exit 1
       fi
       echo "PASS $target $src"
   done
done
