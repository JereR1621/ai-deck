fn main() {
    #[cfg(windows)]
    {
        if std::path::Path::new("build/icon.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("build/icon.ico");
            res.set("ProductName", "AI DECK");
            res.set("FileDescription", "AI DECK - Consolas de agentes IA");
            if let Err(e) = res.compile() {
                println!("cargo:warning=winresource skipped: {}", e);
            }
        }
    }
}
