use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use regex::Regex;

const ENTRYPOINTS: &[&str] = &[
    "pages/demos/index.html",
    "pages/demos/accordion.html",
    "pages/demos/bubbles.html",
    "pages/demos/dynamic-layout.html",
    "pages/demos/editorial-engine.html",
    "pages/demos/justification-comparison.html",
    "pages/demos/markdown-chat.html",
    "pages/demos/masonry/index.html",
    "pages/demos/rich-note.html",
    "pages/demos/variable-typographic-ascii.html",
];

const TARGETS: &[(&str, &str)] = &[
    ("index.html", "index.html"),
    ("accordion.html", "accordion/index.html"),
    ("bubbles.html", "bubbles/index.html"),
    ("dynamic-layout.html", "dynamic-layout/index.html"),
    ("editorial-engine.html", "editorial-engine/index.html"),
    (
        "justification-comparison.html",
        "justification-comparison/index.html",
    ),
    ("markdown-chat.html", "markdown-chat/index.html"),
    ("masonry/index.html", "masonry/index.html"),
    ("rich-note.html", "rich-note/index.html"),
    (
        "variable-typographic-ascii.html",
        "variable-typographic-ascii/index.html",
    ),
];

fn detect_repo_root() -> PathBuf {
    let direct = PathBuf::from(".");
    if direct.join("pretext/pages/demos/index.html").exists() {
        return direct;
    }
    panic!("could not find upstream pretext directory from current working directory");
}

fn resolve_built_html_path(outdir: &Path, relative_path: &str) -> PathBuf {
    let candidates = [
        outdir.join(relative_path),
        outdir.join("pages/demos").join(relative_path),
    ];
    for candidate in candidates {
        if candidate.exists() {
            return candidate;
        }
    }
    panic!("built HTML not found for {relative_path}");
}

fn rebase_relative_asset_urls(html: &str, source_path: &Path, target_path: &Path) -> String {
    let re = Regex::new(r#"\b(src|href)="([^"]+)""#).expect("valid regex");
    re.replace_all(html, |captures: &regex::Captures<'_>| {
        let attr = captures.get(1).expect("attr").as_str();
        let value = captures.get(2).expect("value").as_str();
        if !value.starts_with('.') {
            return format!(r#"{attr}="{value}""#);
        }

        let absolute_asset_path = source_path
            .parent()
            .expect("source parent")
            .join(value)
            .canonicalize()
            .unwrap_or_else(|_| source_path.parent().expect("source parent").join(value));
        let target_parent = target_path.parent().expect("target parent");
        let relative_asset_path =
            pathdiff::diff_paths(&absolute_asset_path, target_parent).expect("relative path");
        let mut relative_asset = relative_asset_path
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        if !relative_asset.starts_with('.') {
            relative_asset = format!("./{relative_asset}");
        }
        format!(r#"{attr}="{relative_asset}""#)
    })
    .into_owned()
}

fn rewrite_demo_links_for_static_root(html: &str, target_relative_path: &str) -> String {
    if target_relative_path != "index.html" {
        return html.to_string();
    }
    let re = Regex::new(r#"\bhref="/demos/([^"/]+)""#).expect("valid regex");
    re.replace_all(html, |captures: &regex::Captures<'_>| {
        let slug = captures.get(1).expect("slug").as_str();
        format!(r#"href="./{slug}""#)
    })
    .into_owned()
}

fn move_built_html(outdir: &Path, source_relative_path: &str, target_relative_path: &str) {
    let source_path = resolve_built_html_path(outdir, source_relative_path);
    let target_path = outdir.join(target_relative_path);
    let html = fs::read_to_string(&source_path)
        .unwrap_or_else(|error| panic!("read {}: {error}", source_path.display()));
    let html = rebase_relative_asset_urls(&html, &source_path, &target_path);
    let html = rewrite_demo_links_for_static_root(&html, target_relative_path);

    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("create {}: {error}", parent.display()));
    }
    fs::write(&target_path, html)
        .unwrap_or_else(|error| panic!("write {}: {error}", target_path.display()));
    if source_path != target_path {
        let _ = fs::remove_file(&source_path);
    }
}

fn main() {
    let repo_root = detect_repo_root();
    let pretext_root = repo_root.join("pretext");
    let outdir = pretext_root.join("site");

    let _ = fs::remove_dir_all(&outdir);

    let status = Command::new("bun")
        .args(["build"])
        .args(ENTRYPOINTS)
        .arg("--outdir")
        .arg(&outdir)
        .current_dir(&pretext_root)
        .status()
        .unwrap_or_else(|error| panic!("failed to launch bun build: {error}"));

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    for (source, target) in TARGETS {
        move_built_html(&outdir, source, target);
    }

    let _ = fs::remove_dir_all(outdir.join("pages"));
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{rebase_relative_asset_urls, rewrite_demo_links_for_static_root};

    #[test]
    fn rewrites_root_demo_links_on_index_page() {
        let html = r#"<a href="/demos/accordion">Accordion</a>"#;
        assert_eq!(
            rewrite_demo_links_for_static_root(html, "index.html"),
            r#"<a href="./accordion">Accordion</a>"#
        );
    }

    #[test]
    fn rebase_relative_asset_urls_keeps_non_relative_urls() {
        let html = r#"<script src="/assets/app.js"></script>"#;
        assert_eq!(
            rebase_relative_asset_urls(html, Path::new("/tmp/in.html"), Path::new("/tmp/out.html")),
            html
        );
    }
}
