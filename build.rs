fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_resource::compile("assets/app.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to compile assets/app.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
    }
}
