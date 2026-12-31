/// Also used as an installer: it never asks for administrator rights, and Windows doesn't suspect a failed installation.
const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
</assembly>"#;
fn main() {
    println!("cargo:rerun-if-changed=resources/hub.ico");
    if std::path::Path::new("resources/hub.ico").exists() { winresource::WindowsResource::new().set_icon("resources/hub.ico").set("FileDescription", "RustyHub").set("ProductName", "RustyHub").set_manifest(MANIFEST).compile().unwrap(); }
}
