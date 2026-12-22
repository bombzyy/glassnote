use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(root, &p, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(root) {
                let key = rel.to_string_lossy().replace('\\', "/");
                out.push((key, p));
            }
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ui_root = manifest_dir.join("../../ui");
    let canonical_root = fs::canonicalize(&ui_root).unwrap_or(ui_root);
    println!("cargo:rerun-if-changed={}", canonical_root.display());

    let mut files = Vec::new();
    collect(&canonical_root, &canonical_root, &mut files);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out_dir.join("embedded_assets.rs");
    let mut f = File::create(&dest).expect("create embedded_assets.rs");

    writeln!(f, "pub fn lookup_asset(key: &str) -> Option<(&'static [u8], &'static str)> {{").unwrap();
    writeln!(f, "    match key {{").unwrap();
    for (key, abs_path) in &files {
        let mime = mime_for(abs_path);
        let escaped_key = key.replace('\\', "\\\\").replace('"', "\\\"");
        let escaped_path = abs_path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
        writeln!(
            f,
            "        \"{}\" => Some((include_bytes!(\"{}\"), \"{}\")),",
            escaped_key, escaped_path, mime
        )
        .unwrap();
    }
    writeln!(f, "        _ => None,").unwrap();
    writeln!(f, "    }}").unwrap();
    writeln!(f, "}}").unwrap();
}
