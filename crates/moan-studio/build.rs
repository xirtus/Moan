//! Bake the shared vector hardware atlas. On Windows this also embeds the Pro Wave icon and product name in `prowave.exe`, so Explorer,
//! shortcuts and taskbar pins show the logo. Other targets set their icons at run time
//! (`ViewportBuilder::with_icon`) or through their package files (dist/linux, dist/macos).
fn main() {
    println!("cargo:rerun-if-changed=assets/symp-hardware.svg");
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("assets/symp-hardware.svg"),
        &Default::default(),
    )
    .expect("SYMP hardware artwork");
    let size = tree.size().to_int_size();
    let mut atlas = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, Default::default(), &mut atlas.as_mut());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    atlas.save_png(out.join("symp-hardware.png")).unwrap();
    for name in ["virusv", "drums808", "hexafm"] {
        let path = format!("assets/symp-{name}.svg");
        println!("cargo:rerun-if-changed={path}");
        let svg = std::fs::read_to_string(path).unwrap();
        // Moving controls come from the same coordinate system as the panel ink.
        let base = svg.split_once("<g id=\"preview\">").unwrap().0.to_owned() + "</svg>";
        let doc = roxmltree::Document::parse(&base).unwrap();
        let mut controls = String::from("&[");
        for node in doc.descendants().filter(|n| n.has_attribute("data-kind")) {
            let attr = |s: &str| node.attribute(s).unwrap();
            controls.push_str(&format!(
                "Anchor{{kind:{:?},i:{},x:{}f32,y:{}f32,r:{}f32}},\n",
                attr("data-kind"),
                attr("data-index"),
                attr("data-x"),
                attr("data-y"),
                attr("data-r")
            ));
        }
        std::fs::write(out.join(format!("{name}.rs")), controls + "]").unwrap();
        let tree = resvg::usvg::Tree::from_str(&base, &Default::default()).unwrap();
        let size = tree.size().to_int_size();
        let mut panel = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(1., 1.),
            &mut panel.as_mut(),
        );
        panel.save_png(out.join(format!("{name}.png"))).unwrap();
    }

    println!("cargo:rerun-if-changed=assets/prowave.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/prowave.ico")
        .set("ProductName", "Pro Wave")
        .set("FileDescription", "Pro Wave");
    // An icon is not worth failing a build over (e.g. no Windows SDK resource compiler).
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed the Windows icon: {e}");
    }
}
