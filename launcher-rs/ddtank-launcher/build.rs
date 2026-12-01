fn main() {
    // Flash SWFs (especially complex AS3 games like DDTank 4.1) can recurse deeply
    // through display-tree updates, `gotoAndStop`, and AVM2 call chains.
    // Windows defaults to a tiny 1 MiB main-thread stack (vs 8 MiB on Linux),
    // which causes silent STATUS_STACK_OVERFLOW (0xC00000FD) crashes after playing
    // for a while. Raise the Windows stack size to 8 MiB to match Linux/Ruffle tests.
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("windows") {
        if target.contains("msvc") {
            println!("cargo:rustc-link-arg=/STACK:8388608");
        } else {
            println!("cargo:rustc-link-arg=-Xlinker");
            println!("cargo:rustc-link-arg=--stack");
            println!("cargo:rustc-link-arg=8388608");
        }
    }
}
