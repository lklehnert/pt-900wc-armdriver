fn main() {
    println!("cargo:rerun-if-changed=assets/bandwerk.rc");
    println!("cargo:rerun-if-changed=assets/bandwerk.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for(
            "assets/bandwerk.rc",
            ["bandwerk"],
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_required()
        .expect("Bandwerk-Symbol konnte nicht eingebettet werden");
    }
}
