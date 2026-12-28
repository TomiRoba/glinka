/// Puts the icon into the program. Only with Microsoft's tools, others would need more programs.
fn main() {
    println!("cargo:rerun-if-changed=icon/glinka.ico");
    #[cfg(all(windows, target_env = "msvc"))]
    winresource::WindowsResource::new().set_icon("icon/glinka.ico").set("ProductName", "Glinka").set("FileDescription", "Glinka").compile().expect("icon");
}
