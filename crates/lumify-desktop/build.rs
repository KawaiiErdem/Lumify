fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/lumify-icon.ico");
        res.set("ProductName", "Lumify");
        res.set("FileDescription", "Lumify Music Streaming & Experience App");
        res.set("CompanyName", "Lumi Studio");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {err}");
        }
    }
}
