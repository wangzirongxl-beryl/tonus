fn main() {
    let pw = pkg_config::Config::new()
        .atleast_version("0.3")
        .probe("libpipewire-0.3")
        .expect("libpipewire-0.3 development headers required");

    let mut build = cc::Build::new();
    build.file("src/pipewire_rt.c");
    build.flag_if_supported("-std=gnu11");
    build.flag_if_supported("-O3");
    build.flag_if_supported("-Wall");
    build.flag_if_supported("-Wextra");
    for path in &pw.include_paths {
        build.include(path);
    }
    build.compile("tonus_pipewire_rt");
    println!("cargo:rerun-if-changed=src/pipewire_rt.c");
}
