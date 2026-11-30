//! Writes the C# declarations of the C ABI (P/Invoke) from `src/lib.rs`
//! to the file named by the first argument, for `platforms/windows/dotnet`.
#![allow(clippy::print_stderr)]

fn main() {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("usage: csharp-bindgen <output .cs file>");
        std::process::exit(2);
    };
    let input = concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs");
    if let Err(e) = csbindgen::Builder::default()
        .input_extern_file(input)
        .csharp_dll_name("formula_core_ffi")
        .csharp_namespace("FormulaCore.Interop")
        .csharp_class_name("Native")
        .csharp_class_accessibility("internal")
        .generate_csharp_file(&out)
    {
        eprintln!("csharp-bindgen: {e}");
        std::process::exit(1);
    }
}
