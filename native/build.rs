fn main() {
    println!("cargo:rerun-if-changed=../Haru.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("../Haru.ico");
    resource.set("FileDescription", "Haru Dual-Agent Studio");
    resource.set("ProductName", "Haru Dual-Agent Studio");
    resource.compile().expect("Windows icon resource");
}
