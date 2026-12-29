fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "Skill Deck").set("FileDescription", "Skill Deck").set("CompanyName", "Snowbros").set("LegalCopyright", "Copyright 2026 Ved Chauhan, Snowbros");
    r.compile().expect("embed the icon");
}
