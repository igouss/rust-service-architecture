use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use regex::Regex;
use syn::visit::{self, Visit};
use syn::{Item, ItemFn};

use crate::tokens::Source;
use crate::workspace::Workspace;
use crate::{Unread, Verdict};

fn pattern(text: &str) -> Result<Regex, Unread> {
    Regex::new(text).map_err(|error| Unread(format!("the pattern {text} does not compile: {error}")))
}

/// The text with every line trimmed and the blank ones dropped.
pub fn normalized(text: &str) -> String {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<&str>>().join("\n")
}

/// A normalized block without the braces that close it, so a block may stop before its item does.
pub fn open_ended(normalized: &str) -> String {
    let lines: Vec<&str> = normalized.lines().collect();
    let kept: usize = lines.iter().rposition(|line| *line != "}").map_or(0, |last| last + 1);
    lines.iter().take(kept).copied().collect::<Vec<&str>>().join("\n")
}

pub fn rust_blocks(text: &str) -> Result<Vec<String>, Unread> {
    Ok(pattern(r"(?s)```rust\n(.*?)```")?
        .captures_iter(text)
        .filter_map(|found| found.get(1))
        .map(|block| block.as_str().to_string())
        .collect())
}

/// A Rust block of one document that no source of the workspace holds.
pub fn missing(name: &str, text: &str, sources: &[String]) -> Result<Vec<String>, Unread> {
    let mut missing: Vec<String> = Vec::new();
    for (index, block) in rust_blocks(text)?.iter().enumerate() {
        let wanted: String = open_ended(&normalized(block));
        if !sources.iter().any(|source| source.contains(&wanted)) {
            missing.push(format!("{name} rust block {}: {}", index + 1, block.lines().next().unwrap_or("")));
        }
    }
    Ok(missing)
}

/// What a document may not name: a path into a member, and a name the example declares.
pub struct Example {
    pub members: Vec<String>,
    pub modules: Vec<String>,
    pub names: BTreeSet<String>,
}

impl Example {
    fn pattern(&self) -> Result<Option<Regex>, Unread> {
        let members: Vec<String> = self.members.iter().map(|member| format!(r"\b{}/", regex::escape(member))).collect();
        let names: Vec<String> = self.names.iter().map(|name| format!(r"\b{}\b", regex::escape(name))).collect();
        let modules: Vec<String> = self.modules.iter().map(|module| format!(r"::{0}\b|\b{0}::", regex::escape(module))).collect();
        let every: Vec<String> = members.into_iter().chain(modules).chain(names).collect();
        if every.is_empty() {
            return Ok(None);
        }
        pattern(&every.join("|")).map(Some)
    }

    /// Each line of the document that names the example, with what it names.
    pub fn mentions(&self, name: &str, text: &str) -> Result<Vec<String>, Unread> {
        let Some(found): Option<Regex> = self.pattern()? else {
            return Ok(Vec::new());
        };
        Ok(text
            .lines()
            .enumerate()
            .flat_map(|(index, line)| {
                found
                    .find_iter(line)
                    .map(move |hit| format!("{name}:{}: names the example: {}", index + 1, hit.as_str()))
            })
            .collect())
    }
}

struct Tests(Vec<String>);

impl<'ast> Visit<'ast> for Tests {
    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        if node
            .attrs
            .iter()
            .any(|attribute| attribute.path().segments.last().is_some_and(|last| last.ident == "test"))
        {
            self.0.push(node.sig.ident.to_string());
        }
        visit::visit_item_fn(self, node);
    }
}

fn declared(item: &Item) -> Option<String> {
    match item {
        Item::Const(inner) => Some(inner.ident.to_string()),
        Item::Enum(inner) => Some(inner.ident.to_string()),
        Item::Fn(inner) => Some(inner.sig.ident.to_string()),
        Item::Static(inner) => Some(inner.ident.to_string()),
        Item::Struct(inner) => Some(inner.ident.to_string()),
        Item::Trait(inner) => Some(inner.ident.to_string()),
        Item::Type(inner) => Some(inner.ident.to_string()),
        Item::Union(inner) => Some(inner.ident.to_string()),
        Item::ExternCrate(_) | Item::ForeignMod(_) | Item::Impl(_) | Item::Macro(_) | Item::Mod(_) | Item::TraitAlias(_) | Item::Use(_) | Item::Verbatim(_) => {
            None
        }
        _ => None,
    }
}

fn variants(item: &Item) -> Vec<String> {
    let Item::Enum(inner) = item else {
        return Vec::new();
    };
    inner.variants.iter().map(|variant| variant.ident.to_string()).collect()
}

fn parsed(workspace: &Workspace, path: &Path) -> Result<syn::File, Unread> {
    Source::read(path, workspace.relative(path))?.parsed()
}

/// The example is every feature module of the core and the shell, the modules their roots name beside the fixed machinery, and every test.
fn example(workspace: &Workspace) -> Result<Example, Unread> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut tests: Tests = Tests(Vec::new());
    let mut modules: Vec<String> = Vec::new();
    for package in &workspace.packages {
        for under in ["src", "tests"] {
            for path in workspace.rust_files(package, &[under])? {
                let file: syn::File = parsed(workspace, &path)?;
                tests.visit_file(&file);
                let feature: bool = under == "src" && package.has_role(&["domain", "usecase"]) && path.file_name().is_some_and(|name| name != "lib.rs");
                if feature {
                    names.extend(file.items.iter().filter_map(declared).filter(|name| name != "_"));
                    names.extend(file.items.iter().flat_map(variants));
                    modules.extend(path.file_stem().map(|stem| stem.to_string_lossy().into_owned()));
                }
            }
        }
    }
    names.extend(tests.0);
    Ok(Example {
        members: workspace.packages.iter().map(|package| package.name.clone()).collect(),
        modules,
        names,
    })
}

fn documents(folder: &Path, found: &mut Vec<PathBuf>) -> Result<(), Unread> {
    let entries: std::fs::ReadDir = std::fs::read_dir(folder).map_err(|error| Unread(format!("{}: {error}", folder.display())))?;
    for entry in entries.filter_map(Result::ok) {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            documents(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
    Ok(())
}

fn sources(workspace: &Workspace) -> Result<Vec<String>, Unread> {
    let mut sources: Vec<String> = Vec::new();
    for package in &workspace.packages {
        for path in workspace.rust_files(package, &["src"])? {
            let text: String = std::fs::read_to_string(&path).map_err(|error| Unread(format!("{}: {error}", workspace.relative(&path))))?;
            sources.push(normalized(&text));
        }
    }
    Ok(sources)
}

pub fn docs(_asked: &[String]) -> Result<Verdict, Unread> {
    let workspace: Workspace = Workspace::read()?;
    let mut paths: Vec<PathBuf> = Vec::new();
    documents(&workspace.root.join("docs"), &mut paths)?;
    paths.sort();
    let sources: Vec<String> = sources(&workspace)?;
    let example: Example = example(&workspace)?;
    let (mut missing, mut named, mut total): (Vec<String>, Vec<String>, usize) = (Vec::new(), Vec::new(), 0);
    for path in &paths {
        let name: String = workspace.relative(path);
        let text: String = std::fs::read_to_string(path).map_err(|error| Unread(format!("{name}: {error}")))?;
        if name.starts_with("docs/architecture/") {
            total += rust_blocks(&text)?.len();
            missing.append(&mut self::missing(&name, &text, &sources)?);
        }
        named.append(&mut example.mentions(&name, &text)?);
    }
    let green: bool = total != 0 && missing.is_empty() && named.is_empty();
    let mut lines: Vec<String> = missing.iter().chain(named.iter()).cloned().collect();
    lines.push(format!(
        "{total} rust blocks, {} not found in the workspace; {} mentions of the example",
        missing.len(),
        named.len()
    ));
    if !missing.is_empty() {
        lines.push(String::from(
            "arch-ajd: a Rust block in docs/architecture must be code in the workspace, verbatim.",
        ));
        lines.push(String::from("Fix: copy the changed machinery into the block, or drop the block."));
    }
    if !named.is_empty() {
        lines.push(String::from(
            "docs/ is a standalone specification: it names no member path, no test and nothing the example declares.",
        ));
        lines.push(String::from(
            "Fix: name the kind of thing (a lifecycle, a use-case test, the store adapter) instead.",
        ));
    }
    if green {
        lines.iter().for_each(|line| println!("{line}"));
        return Ok(Verdict {
            found: Vec::new(),
            fix: Vec::new(),
        });
    }
    Ok(Verdict { found: lines, fix: Vec::new() })
}
