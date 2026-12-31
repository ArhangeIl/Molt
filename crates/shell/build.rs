//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/molt.ico")
        .set_manifest_file("res/molt.manifest")
        .set("ProductName", "Molt")
        .set("FileDescription", "Molt")
        .set("CompanyName", "Molt contributors")
        .set("OriginalFilename", "molt.exe")
        .set("InternalName", "molt")
        .set("LegalCopyright", "Molt contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
