fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "Kztranslate");
        res.set("FileDescription", "Kztranslate");
        // 若系统缺少 rc.exe 工具链则忽略（不阻断构建），窗口/托盘图标仍可用。
        let _ = res.compile();
    }
}