//! Ícone do executável e aviso de abertura no Windows
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/splash");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .append_rc_content("1 BITMAP \"assets/splash/splash.bmp\"\n2 AVI \"assets/splash/loading.avi\"")
        .compile()
        .expect("recursos do executável");
}
