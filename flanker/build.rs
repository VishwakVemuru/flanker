fn main() {
    println!("cargo:rerun-if-changed=flanker.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("flanker.ico").set("ProductName", "Flanker").set("FileDescription", "Flanker");
    r.compile().expect("embed icon");
}
