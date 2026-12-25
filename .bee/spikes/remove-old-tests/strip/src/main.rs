use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

const KEPT_FILE: &str = "crates/bee/src/devtools/comment_baseline.rs";
const KEPT_TEST: &str = "every_code_file_is_at_or_below_its_comment_baseline";

#[derive(PartialEq)]
enum Side {
    Test,
    Product,
    Neither,
}

fn side(meta: &syn::Meta) -> Side {
    let text = quote_text(meta);
    match text.as_str() {
        "test" | "feature=\"test-support\"" | "any(test,feature=\"test-support\")" => Side::Test,
        "not(test)" => Side::Product,
        _ if text.starts_with("all(test,") => Side::Test,
        _ => {
            assert!(!text.contains("test)") && !text.contains("(test,"), "unknown cfg: {text}");
            Side::Neither
        }
    }
}

fn quote_text(meta: &syn::Meta) -> String {
    let span = meta.span().byte_range();
    SOURCE.with(|s| s.borrow()[span].chars().filter(|c| !c.is_whitespace()).collect())
}

thread_local! {
    static SOURCE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

struct Strip {
    cuts: Vec<Range<usize>>,
    attribute_cuts: Vec<Range<usize>>,
    mods: Vec<(Vec<String>, String, Option<String>)>,
    inline: Vec<String>,
    tests: usize,
    kept_file: bool,
}

struct CountTests(usize);

impl<'ast> Visit<'ast> for CountTests {
    fn visit_attribute(&mut self, a: &'ast syn::Attribute) {
        if a.path().is_ident("test") {
            self.0 += 1;
        }
    }
}

fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("test")
            || (a.path().is_ident("cfg") && a.parse_args::<syn::Meta>().is_ok_and(|m| side(&m) == Side::Test))
    })
}

fn path_attr(attrs: &[syn::Attribute]) -> Option<String> {
    attrs.iter().find(|a| a.path().is_ident("path")).map(|a| match &a.meta {
        syn::Meta::NameValue(nv) => match &nv.value {
            syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) => s.value(),
            _ => panic!("path attribute"),
        },
        _ => panic!("path attribute"),
    })
}

impl Strip {
    fn cut(&mut self, range: Range<usize>, counted: CountTests) {
        self.tests += counted.0;
        self.cuts.push(range);
    }
}

macro_rules! node {
    ($name:ident, $ty:ty, $attrs:expr, $walk:path) => {
        fn $name(&mut self, n: &'ast $ty) {
            let attrs: fn(&$ty) -> &[syn::Attribute] = $attrs;
            if is_test_only(attrs(n)) {
                let mut c = CountTests(0);
                c.$name(n);
                self.cut(n.span().byte_range(), c);
            } else {
                $walk(self, n);
            }
        }
    };
}

fn item_attrs(i: &syn::Item) -> &[syn::Attribute] {
    use syn::Item::*;
    match i {
        Const(x) => &x.attrs,
        Enum(x) => &x.attrs,
        ExternCrate(x) => &x.attrs,
        Fn(x) => &x.attrs,
        ForeignMod(x) => &x.attrs,
        Impl(x) => &x.attrs,
        Macro(x) => &x.attrs,
        Mod(x) => &x.attrs,
        Static(x) => &x.attrs,
        Struct(x) => &x.attrs,
        Trait(x) => &x.attrs,
        TraitAlias(x) => &x.attrs,
        Type(x) => &x.attrs,
        Union(x) => &x.attrs,
        Use(x) => &x.attrs,
        _ => &[],
    }
}

fn impl_attrs(i: &syn::ImplItem) -> &[syn::Attribute] {
    use syn::ImplItem::*;
    match i {
        Const(x) => &x.attrs,
        Fn(x) => &x.attrs,
        Type(x) => &x.attrs,
        Macro(x) => &x.attrs,
        _ => &[],
    }
}

fn trait_attrs(i: &syn::TraitItem) -> &[syn::Attribute] {
    use syn::TraitItem::*;
    match i {
        Const(x) => &x.attrs,
        Fn(x) => &x.attrs,
        Type(x) => &x.attrs,
        Macro(x) => &x.attrs,
        _ => &[],
    }
}

fn expr_attrs(e: &syn::Expr) -> &[syn::Attribute] {
    use syn::Expr::*;
    match e {
        Array(x) => &x.attrs,
        Assign(x) => &x.attrs,
        Binary(x) => &x.attrs,
        Block(x) => &x.attrs,
        Call(x) => &x.attrs,
        ForLoop(x) => &x.attrs,
        If(x) => &x.attrs,
        Loop(x) => &x.attrs,
        Macro(x) => &x.attrs,
        Match(x) => &x.attrs,
        MethodCall(x) => &x.attrs,
        Path(x) => &x.attrs,
        Return(x) => &x.attrs,
        Struct(x) => &x.attrs,
        Tuple(x) => &x.attrs,
        Unsafe(x) => &x.attrs,
        While(x) => &x.attrs,
        _ => &[],
    }
}

fn stmt_attrs(s: &syn::Stmt) -> &[syn::Attribute] {
    match s {
        syn::Stmt::Local(l) => &l.attrs,
        syn::Stmt::Macro(m) => &m.attrs,
        syn::Stmt::Expr(e, _) => expr_attrs(e),
        syn::Stmt::Item(i) => item_attrs(i),
    }
}

impl<'ast> Visit<'ast> for Strip {
    fn visit_attribute(&mut self, a: &'ast syn::Attribute) {
        let product = if a.path().is_ident("cfg") {
            a.parse_args::<syn::Meta>().is_ok_and(|m| side(&m) == Side::Product)
        } else if a.path().is_ident("cfg_attr") {
            let text: String = SOURCE.with(|s| s.borrow()[a.span().byte_range()].chars().filter(|c| !c.is_whitespace()).collect());
            text.starts_with("#[cfg_attr(not(test),") || text.starts_with("#[cfg_attr(test,")
        } else {
            false
        };
        if product {
            self.attribute_cuts.push(a.span().byte_range());
        }
    }

    fn visit_item(&mut self, i: &'ast syn::Item) {
        if let syn::Item::Mod(m) = i {
            let test = is_test_only(&m.attrs);
            if test && self.kept_file && m.ident == "tests" {
                for inner in &m.content.as_ref().unwrap().1 {
                    let keep = matches!(inner, syn::Item::Use(_))
                        || matches!(inner, syn::Item::Fn(f) if f.sig.ident == KEPT_TEST);
                    if !keep {
                        let mut c = CountTests(0);
                        c.visit_item(inner);
                        self.cut(inner.span().byte_range(), c);
                    }
                }
                return;
            }
            if m.content.is_none() && test {
                self.mods.push((self.inline.clone(), m.ident.to_string(), path_attr(&m.attrs)));
            }
        }
        if is_test_only(item_attrs(i)) {
            let mut c = CountTests(0);
            c.visit_item(i);
            self.cut(i.span().byte_range(), c);
        } else if let syn::Item::Mod(m) = i {
            self.inline.push(m.ident.to_string());
            visit::visit_item(self, i);
            self.inline.pop();
        } else {
            visit::visit_item(self, i);
        }
    }

    node!(visit_impl_item, syn::ImplItem, impl_attrs, visit::visit_impl_item);
    node!(visit_trait_item, syn::TraitItem, trait_attrs, visit::visit_trait_item);
    node!(visit_stmt, syn::Stmt, stmt_attrs, visit::visit_stmt);
    node!(visit_expr, syn::Expr, expr_attrs, visit::visit_expr);
    node!(visit_field, syn::Field, |f| &f.attrs, visit::visit_field);
    node!(visit_variant, syn::Variant, |f| &f.attrs, visit::visit_variant);
    node!(visit_arm, syn::Arm, |f| &f.attrs, visit::visit_arm);
    node!(visit_field_value, syn::FieldValue, |f| &f.attrs, visit::visit_field_value);
}

fn widen(text: &str, r: Range<usize>, with_comments: bool) -> Range<usize> {
    let mut start = r.start;
    let mut end = r.end;
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let own_line = text[line_start..start].trim().is_empty();
    if text[end..].starts_with(',') {
        end += 1;
    }
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i + 1);
    let rest = text[end..line_end].trim();
    if own_line && (rest.is_empty() || rest.starts_with("//")) {
        start = line_start;
        end = line_end;
        while with_comments && start > 0 {
            let prev = text[..start - 1].rfind('\n').map_or(0, |i| i + 1);
            let line = text[prev..start].trim();
            if line.starts_with("//") && !line.starts_with("//!") && !line.starts_with("// SAFETY:") {
                start = prev;
            } else {
                break;
            }
        }
    } else {
        while text[end..].starts_with(' ') {
            end += 1;
        }
    }
    start..end
}

fn apply(text: &str, cuts: Vec<Range<usize>>, attribute_cuts: Vec<Range<usize>>) -> String {
    let mut cuts: Vec<Range<usize>> = cuts
        .into_iter()
        .map(|r| widen(text, r, true))
        .chain(attribute_cuts.into_iter().map(|r| widen(text, r, false)))
        .collect();
    cuts.sort_by_key(|r| r.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for c in cuts {
        match merged.last_mut() {
            Some(last) if c.start <= last.end || text[last.end..c.start].trim().is_empty() => {
                last.end = last.end.max(c.end)
            }
            _ => merged.push(c),
        }
    }
    let mut out = text.to_string();
    for c in merged.into_iter().rev() {
        out.replace_range(c.clone(), "");
        let p = c.start;
        if p > 0 && !out[..p].ends_with('\n') {
            continue;
        }
        let blank_before = out[..p].ends_with("\n\n");
        let open_before = out[..p].ends_with("{\n");
        if (blank_before || open_before || p == 0) && out[p..].starts_with('\n') {
            out.remove(p);
        } else if blank_before && (out[p..].is_empty() || out[p..].trim_start_matches(' ').starts_with('}')) {
            out.remove(p - 1);
        }
    }
    out
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn module_file(from: &Path, inline: &[String], name: &str, path: Option<&str>) -> PathBuf {
    let dir = from.parent().unwrap();
    let stem = from.file_stem().unwrap().to_str().unwrap();
    let root = matches!(stem, "mod" | "main" | "lib");
    let mut base = if root { dir.to_path_buf() } else { dir.join(stem) };
    if let Some(p) = path {
        let mut at = if inline.is_empty() { dir.to_path_buf() } else { base };
        at.extend(inline);
        return at.join(p);
    }
    base.extend(inline);
    let flat = base.join(format!("{name}.rs"));
    if flat.exists() { flat } else { base.join(name).join("mod.rs") }
}

fn children(file: &Path, out: &mut BTreeSet<PathBuf>) {
    let file = file.canonicalize().unwrap_or_else(|_| panic!("missing {}", file.display()));
    if !out.insert(file.clone()) {
        return;
    }
    let text = std::fs::read_to_string(&file).unwrap();
    struct Mods<'a> {
        file: &'a Path,
        inline: Vec<String>,
        found: Vec<PathBuf>,
    }
    impl<'ast> Visit<'ast> for Mods<'_> {
        fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
            if m.content.is_none() {
                let p = path_attr(&m.attrs);
                self.found.push(module_file(self.file, &self.inline, &m.ident.to_string(), p.as_deref()));
            } else {
                self.inline.push(m.ident.to_string());
                visit::visit_item_mod(self, m);
                self.inline.pop();
            }
        }
    }
    let mut mods = Mods { file: &file, inline: Vec::new(), found: Vec::new() };
    mods.visit_file(&syn::parse_file(&text).unwrap());
    for child in mods.found {
        children(&child, out);
    }
}

fn main() {
    let workspace = PathBuf::from(std::env::args().nth(1).expect("workspace folder"));
    let mut files = Vec::new();
    for name in ["bee", "fleet"] {
        rust_files(&workspace.join("crates").join(name).join("src"), &mut files);
    }
    files.sort();
    let mut gone: BTreeSet<PathBuf> = BTreeSet::new();
    let mut edits = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        assert!(!text.starts_with('\u{feff}') && !text.starts_with("#!/"), "{}", file.display());
        SOURCE.with(|s| *s.borrow_mut() = text.clone());
        let ast = syn::parse_file(&text).unwrap();
        let kept_file = file.ends_with(KEPT_FILE);
        let mut strip = Strip { cuts: Vec::new(), attribute_cuts: Vec::new(), mods: Vec::new(), inline: Vec::new(), tests: 0, kept_file };
        if is_test_only(&ast.attrs) {
            let mut c = CountTests(0);
            c.visit_file(&ast);
            gone.insert(file.canonicalize().unwrap());
            println!("whole {} {}", c.0, file.display());
            continue;
        }
        strip.visit_file(&ast);
        for (inline, name, path) in &strip.mods {
            children(&module_file(file, inline, name, path.as_deref()), &mut gone);
        }
        if !strip.cuts.is_empty() || !strip.attribute_cuts.is_empty() {
            edits.push((file.clone(), strip.tests, apply(&text, strip.cuts, strip.attribute_cuts)));
        }
    }
    let mut total = 0;
    for (file, tests, out) in edits {
        if gone.contains(&file.canonicalize().unwrap()) {
            continue;
        }
        total += tests;
        std::fs::write(&file, out).unwrap();
        println!("edit {tests} {}", file.display());
    }
    let mut in_gone = 0;
    for file in &gone {
        let mut c = CountTests(0);
        c.visit_file(&syn::parse_file(&std::fs::read_to_string(file).unwrap()).unwrap());
        in_gone += c.0;
        println!("remove {} {}", c.0, file.display());
    }
    println!("tests cut in place {total}, tests in removed files {in_gone}");
}
