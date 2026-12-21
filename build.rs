// Embeds the app icon into the Windows .exe. Does nothing on macOS and Linux.
fn main() {
    println!("cargo:rerun-if-changed=assets/icons/MaskLab.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/MaskLab.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not embed the Windows icon ({}); the app still works", e);
        }
    }
}
