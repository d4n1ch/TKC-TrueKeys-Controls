// The patcher's runtime has no entry point (the game's entry stub calls truekeys_start); the
// stand-in DLL has one (DllMain: standin.rs).
fn popup_guard() {
    use std::{env, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=src/tkc_popup.c");
    println!("cargo:rerun-if-env-changed=TKC_CL");
    let compiler = env::var_os("TKC_CL").map(PathBuf::from).unwrap_or_else(|| {
        let vswhere = PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Program Files"))
            .join(r"Microsoft Visual Studio\Installer\vswhere.exe");
        let output = Command::new(vswhere)
            .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                "-find", r"VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe", "-utf8"])
            .output().expect("vswhere.exe, or set TKC_CL to x64 cl.exe");
        let paths = String::from_utf8_lossy(&output.stdout);
        PathBuf::from(paths.lines().max().expect("Install MSVC x64 build tools or set TKC_CL"))
    });
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("tkc_popup.obj");
    let status = Command::new(&compiler)
        .args(["/nologo", "/c", "/Zl", "/GS-", "/O2", "/W4", "/WX"])
        .arg(format!("/Fo{}", obj.display())).arg("src/tkc_popup.c")
        .status().expect("compile popup SEH guard");
    assert!(status.success(), "popup guard compilation failed");
    println!("cargo:rustc-link-arg={}", obj.display());
    // /NODEFAULTLIB: the SDK's ntdll.lib omits the x64 exception handler.
    // Use the OS export directly so the mod still needs no VC runtime.
    let def = obj.with_extension("def");
    let lib = obj.with_extension("lib");
    std::fs::write(&def, "LIBRARY ntdll.dll\nEXPORTS\n    __C_specific_handler\n").unwrap();
    let status = Command::new(compiler.with_file_name("lib.exe"))
        .args(["/nologo", "/machine:x64"])
        .arg(format!("/def:{}", def.display()))
        .arg(format!("/out:{}", lib.display()))
        .status().expect("create ntdll import library");
    assert!(status.success(), "creating SEH import library failed");
    println!("cargo:rustc-cdylib-link-arg={}", lib.display());
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if !std::env::var("TARGET").is_ok_and(|t| t.contains("windows-msvc")) {
        return;
    }
    // Freestanding: no C runtime or default libraries; relocatable (the patcher places it).
    println!("cargo:rustc-cdylib-link-arg=/NODEFAULTLIB");
    println!("cargo:rustc-cdylib-link-arg=/DYNAMICBASE");
    let on = |feature: &str| std::env::var_os(format!("CARGO_FEATURE_{feature}")).is_some();
    // The original DLL's exports, each a jump to the original (standin.rs).
    let exports: &[(&str, &str)] = match (on("STANDIN"), on("PENGVIN")) {
        (true, true) => panic!("one stand-in per build: standin or pengvin"),
        (true, false) => &[
            ("ffxConfigure", "truekeys_ffx_configure"),
            ("ffxCreateContext", "truekeys_ffx_create_context"),
            ("ffxDestroyContext", "truekeys_ffx_destroy_context"),
            ("ffxDispatch", "truekeys_ffx_dispatch"),
            ("ffxQuery", "truekeys_ffx_query"),
        ],
        (false, true) => &[
            ("__CxxFrameHandler4", "truekeys_frame_handler4"),
            ("__NLG_Dispatch2", "truekeys_nlg_dispatch2"),
            ("__NLG_Return2", "truekeys_nlg_return2"),
        ],
        (false, false) => &[],
    };
    if std::env::var_os("CARGO_FEATURE_TKC_STANDALONE").is_some() {
        popup_guard();
        println!("cargo:rustc-cdylib-link-arg=/ENTRY:truekeys_tkc_dll_main");
    } else if !exports.is_empty() {
        println!("cargo:rustc-cdylib-link-arg=/ENTRY:truekeys_dll_main");
        for (export, internal) in exports {
            println!("cargo:rustc-cdylib-link-arg=/EXPORT:{export}={internal}");
        }
    } else {
        println!("cargo:rustc-cdylib-link-arg=/NOENTRY");
    }
    if std::env::var_os("CARGO_FEATURE_TKC_STANDALONE").is_none() {
        println!("cargo:rustc-cdylib-link-arg=/EXPORT:truekeys_tkc_start=truekeys_tkc_start");
    }
}
