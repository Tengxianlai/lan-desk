fn main() {
    println!("cargo:rerun-if-changed=native/permissions.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-env-changed=LANDESK_MACOS_TEAM_ID");
        let mut build = cc::Build::new();
        let own_team = std::env::var("LANDESK_MACOS_TEAM_ID").ok();
        let team = own_team.as_deref().unwrap_or("893V37X2CW");
        assert!(
            team.len() == 10 && team.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()),
            "LANDESK_MACOS_TEAM_ID must be ten uppercase letters or digits"
        );
        let bundle = if own_team.is_some() {
            "io.github.tengxianlai.landesk"
        } else {
            "com.hachiwii.oink"
        };
        build.define("OINK_MAC_TEAM_ID", Some(format!("\"{team}\"").as_str()));
        build.define("OINK_MAC_BUNDLE_ID", Some(format!("\"{bundle}\"").as_str()));
        for (name, id) in [
            ("OINK_MIC_HOST_REQUIREMENT", bundle.to_owned()),
            ("OINK_MIC_PLUGIN_REQUIREMENT", format!("{bundle}.microphone.driver")),
        ] {
            println!(
                "cargo:rustc-env={name}==identifier \"{id}\" and anchor apple generic and certificate leaf[subject.OU] = \"{team}\""
            );
        }
        build
            .file("native/permissions.m")
            .file("native/local-update.m")
            .file("native/startup-alert.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-mmacosx-version-min=14.2")
            .warnings(true)
            .compile("oink_permissions");
        println!("cargo:rerun-if-changed=native/local-update.m");
        println!("cargo:rerun-if-changed=native/startup-alert.m");
        println!("cargo:rustc-link-lib=framework=Security");
        println!("cargo:rustc-link-lib=framework=Network");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
    println!("cargo:rerun-if-env-changed=OINK_RELEASE_BUILD");
    println!("cargo:rerun-if-env-changed=RELEASE_BUILD");
    // Release controller exports RELEASE_BUILD for every build/package job.
    // The explicit prefixed variable is also supported for isolated build proofs.
    let build = std::env::var("OINK_RELEASE_BUILD")
        .or_else(|_| std::env::var("RELEASE_BUILD"))
        .unwrap_or_else(|_| "0".into());
    let numeric: u64 = build.parse().expect("OINK_RELEASE_BUILD must be a numeric build");
    assert!(numeric < (1u64 << 31), "release build exceeds MSI range");
    println!("cargo:rustc-env=OINK_RELEASE_BUILD={numeric}");
    println!("cargo:rerun-if-env-changed=OINK_RELEASE_VERSION");
    let version = std::env::var("OINK_RELEASE_VERSION")
        .unwrap_or_else(|_| std::env::var("CARGO_PKG_VERSION").expect("package version"));
    println!("cargo:rustc-env=OINK_RELEASE_VERSION={version}");
    println!("cargo:rerun-if-env-changed=OINK_SOURCE_TREE_SHA256");
    let tree = std::env::var("OINK_SOURCE_TREE_SHA256").unwrap_or_else(|_| "unrecorded".into());
    assert!(
        tree == "unrecorded"
            || (tree.len() == 64 && tree.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))),
        "OINK_SOURCE_TREE_SHA256 must be 64 lowercase hexadecimal characters"
    );
    println!("cargo:rustc-env=OINK_DIAGNOSTIC_SOURCE_TREE_SHA256={tree}");
}
