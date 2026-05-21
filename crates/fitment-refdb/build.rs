fn main() {
    // DuckDB bundled build on Windows MSVC needs Restart Manager symbols.
    // https://github.com/duckdb/duckdb-rs/issues/544
    if cfg!(target_os = "windows") {
        println!("cargo:rustc-link-lib=Rstrtmgr");
    }
}
