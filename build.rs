use std::env;

fn main() {
    cc::Build::new()
        .file("shim/copia_shim.m")
        .flag("-fobjc-arc")
        .compile("copia_shim");
    for framework in [
        "AppKit",
        "Foundation",
        "Carbon",
        "LocalAuthentication",
        "Security",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    let plist = format!("{}/Info.plist", env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,{plist}");
    println!("cargo:rerun-if-changed=shim/copia_shim.m");
    println!("cargo:rerun-if-changed=shim/copia_shim.h");
    println!("cargo:rerun-if-changed=Info.plist");
}
