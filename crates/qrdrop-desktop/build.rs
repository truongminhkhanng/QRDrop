use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/QRDrop.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/QRDrop.ico")
            .set("ProductName", "QRDrop")
            .set("FileDescription", "QRDrop")
            .compile()
            .expect("Could not embed the QRDrop Windows icon");
    }

    let bundle = root.join("../qrdrop-web/bundle");
    for asset in ["qrdrop_web.js", "qrdrop_web_bg.wasm"] {
        let path = bundle.join(asset);
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(path.is_file(), "Build the QRDrop browser bundle before building desktop.");
    }
}
