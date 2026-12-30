fn main() {
    println!("cargo:rerun-if-changed=resources/hub.ico");
    if std::path::Path::new("resources/hub.ico").exists() { winresource::WindowsResource::new().set_icon("resources/hub.ico").set("FileDescription", "RustyHub").set("ProductName", "RustyHub").compile().unwrap(); }
}
