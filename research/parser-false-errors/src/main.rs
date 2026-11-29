// Prints one TSV row per test script: path, expected, then for each parser
// "ok" or "err:<line>:<message>" for its first error.
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            if p.file_name().unwrap() != "completion" { walk(&p, out) }
        } else if p.extension().is_some_and(|x| x == "gd") {
            out.push(p)
        }
    }
}

fn line_of(src: &str, byte: usize) -> usize { src[..byte.min(src.len())].matches('\n').count() + 1 }
fn clean(s: &str) -> String { s.replace(['\t', '\n'], " ") }

fn ts(src: &str) -> String {
    let mut p = tree_sitter::Parser::new();
    p.set_language(&tree_sitter_gdscript::LANGUAGE.into()).unwrap();
    let tree = p.parse(src, None).unwrap();
    if !tree.root_node().has_error() { return "ok".into() }
    let mut c = tree.walk();
    loop {
        let n = c.node();
        if n.is_error() || n.is_missing() {
            let what = if n.is_missing() { format!("MISSING {}", n.kind()) } else { "ERROR".into() };
            return format!("err:{}:{}", n.start_position().row + 1, what);
        }
        if n.has_error() && c.goto_first_child() { continue }
        while !c.goto_next_sibling() { if !c.goto_parent() { return "err:?:has_error".into() } }
    }
}

fn gds(src: &str) -> String {
    let t = gdsyntax::parse(src);
    match t.errors().first() { None => "ok".into(), Some(e) => format!("err:{}:{}", e.start.line, clean(&e.message)) }
}

fn gdsx(src: &str) -> String {
    let p = gdscript_syntax::parse(src);
    match p.errors().first() {
        None => "ok".into(),
        Some(e) => format!("err:{}:{}", line_of(src, u32::from(e.range.start()) as usize), clean(&e.message)),
    }
}

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap());
    let mut files = vec![];
    walk(&root, &mut files);
    files.sort();
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        let out = f.with_extension("out");
        let expected = std::fs::read_to_string(&out).ok()
            .and_then(|s| s.lines().next().map(str::to_string))
            .unwrap_or_else(|| "NO_OUT".into());
        println!("{}\t{}\t{}\t{}\t{}", f.strip_prefix(&root).unwrap().display(), expected, ts(&src), gds(&src), gdsx(&src));
    }
}
