use std::path::Path;

fn main() {
    let dist = Path::new("../dist");
    if !dist.exists() {
        std::fs::create_dir_all(dist).expect("create dist");
        std::fs::write(
            dist.join("index.html"),
            "<!doctype html><html><body><div id=\"app\"></div></body></html>",
        )
        .expect("write dist/index.html");
    }
    tauri_build::build()
}
