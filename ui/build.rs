#[cfg(windows)]
fn find_windows_sdk_rc() -> Option<(std::path::PathBuf, Option<std::path::PathBuf>)> {
    let kits_bin = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits_bin.is_dir() {
        let mut versions: Vec<std::path::PathBuf> = std::fs::read_dir(kits_bin)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("x64").join("rc.exe").is_file())
            .collect();
        versions.sort();
        if let Some(ver_dir) = versions.pop() {
            let rc_exe = ver_dir.join("x64").join("rc.exe");
            let ver_name = ver_dir.file_name()?;
            let inc_dir = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\Include")
                .join(ver_name);
            let include_root = inc_dir.is_dir().then_some(inc_dir);
            return Some((rc_exe, include_root));
        }
    }
    None
}

#[cfg(windows)]
fn compile_main_bin_windows_resource(out_dir: &std::path::Path) {
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/icons/app.ico");
    res.set_manifest_file("counterrush.exe.manifest");

    println!("cargo:rerun-if-changed=assets/icons/app.ico");
    println!("cargo:rerun-if-changed=counterrush.exe.manifest");

    let rc_path = out_dir.join("counterrush_ui.rc");
    let res_path = out_dir.join("counterrush_ui.res");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR não definido");

    if res.write_resource_file(&rc_path).is_ok() {
        if let Some((rc_exe, include_root)) = find_windows_sdk_rc() {
            let mut cmd = std::process::Command::new(&rc_exe);
            cmd.arg(format!("/I{manifest_dir}"));
            if let Some(inc) = include_root {
                cmd.arg(format!("/I{}", inc.join("um").display()));
                cmd.arg(format!("/I{}", inc.join("shared").display()));
            }
            cmd.arg(format!("/fo{}", res_path.display()));
            cmd.arg(&rc_path);
            if let Ok(output) = cmd.output() {
                if output.status.success() && res_path.is_file() {
                    println!("cargo:rustc-link-arg-bin=counterrush-ui={}", res_path.display());
                    return;
                }
            }
        }
    }

    res.compile()
        .expect("Falha ao compilar recurso de ícone e manifesto do Windows");
}

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("../locale")
        // Os catálogos em ../locale foram escritos sem msgctxt (sem contexto por
        // componente), então o contexto padrão precisa ser desativado para que os
        // textos de @tr(...) sejam encontrados nos arquivos .po.
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("main.slint", config).expect("Falha ao compilar arquivos Slint");

    let out_dir = std::path::PathBuf::from(
        std::env::var_os("OUT_DIR").expect("OUT_DIR não definido"),
    );
    let crosshair_config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("../locale")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    let crosshair_deps = slint_build::compile_with_output_path(
        "crosshair_window.slint",
        out_dir.join("crosshair_window.rs"),
        crosshair_config,
    )
    .expect("Falha ao compilar crosshair_window.slint");
    for dep in crosshair_deps {
        println!("cargo:rerun-if-changed={}", dep.display());
    }

    #[cfg(windows)]
    compile_main_bin_windows_resource(&out_dir);
}
