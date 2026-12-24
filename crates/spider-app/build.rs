#![allow(clippy::disallowed_methods, reason = "läuft beim Übersetzen, nicht im Spiel")]

fn main() {
    println!("cargo:rerun-if-changed=../../icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("../../icon.ico");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=Symbol nicht eingebettet: {error}");
        }
    }
}
