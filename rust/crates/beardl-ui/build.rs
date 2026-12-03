fn main() {
    #[cfg(windows)]
    {
        let icon_path = "../../../resources/org.nickvision.tubeconverter.ico";
        println!("cargo:rerun-if-changed={icon_path}");
        println!("cargo:rerun-if-env-changed=BEARDL_VERSION");

        let version = std::env::var("BEARDL_VERSION")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "2026.5.0".to_string());

        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new(icon_path).exists() {
            res.set_icon(icon_path);
        }
        res.set("ProductName", "BearDL");
        res.set("FileDescription", "BearDL — Media Downloader");
        res.set("OriginalFilename", "BearDL.exe");
        res.set("LegalCopyright", "Copyright (c) 2021-2026 BearDL / Nickvision");
        res.set("ProductVersion", &version);
        res.set("FileVersion", &version);
        res.compile()
            .expect("failed to compile Windows icon/version resource");
    }
}
