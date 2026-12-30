fn main() {
    println!("cargo:rerun-if-changed=risorse/hub.ico");
    if std::path::Path::new("risorse/hub.ico").exists() { winresource::WindowsResource::new().set_icon("risorse/hub.ico").set("FileDescription", "RustyHub").set("ProductName", "RustyHub").compile().unwrap(); }
}
