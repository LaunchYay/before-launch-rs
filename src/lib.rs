//! Names what a visitor, a chat app or a search engine would trip over in the pages of a site,
//! each with its line. It reads files and changes nothing, and nothing goes over the network.
//!
//! ```
//! let page = r#"<html lang="en"><head><title>Vite App</title></head><body><h1>Hi</h1></body></html>"#;
//! let found = before_launch::check(page);
//! assert!(found.iter().any(|f| f.what == "the title is still a default: Vite App"));
//! ```
//!
//! [`check_folder`] reads the folder that becomes the site, such as `public` or `book`, and also
//! looks whether every file a page links to is there. The same check for a page that is online
//! stands at [launchyay.com/check](https://launchyay.com/check).

mod html;

use html::{Tag, Token};
use regex::Regex;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

/// How much a finding weighs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// It hurts a launch.
    Mend,
    /// Somebody has to judge.
    Look,
}

/// One thing in a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    pub what: String,
    /// Line in the file, the first is 1.
    pub line: usize,
    /// Letter in the line, the first is 1.
    pub column: usize,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Level::Mend => "MEND",
            Level::Look => "look",
        })
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}  {}  {}",
            self.line, self.column, self.level, self.what
        )
    }
}

/// A page of a folder with what was found in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub path: PathBuf,
    pub findings: Vec<Finding>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a pattern of our own")
}

static DEFAULT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:vite(?: app| \+ [\w+ ]+)?|create next app|react app|home(?: ?page)?|untitled(?: document)?|document|index)$",
    )
});
/// "todo" is Spanish for "all", so only the capitals count.
static LEFT_OVER: LazyLock<Regex> = LazyLock::new(|| re(r"(?i:lorem ipsum)|\bTODO\b|\bFIXME\b"));
static EXAMPLE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)your (?:company|product|tagline) here|john doe|jane doe|acme inc"));
static OWN_COMPUTER: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:https?:)?//(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\]|[\w.-]+\.(?:test|local|localhost))(?:[:/?#]|$)|^file:",
    )
});
static PREVIEW: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:https?:)?//[^/?#]*(?:\.vercel\.app|\.netlify\.app|\.pages\.dev|\.ngrok(?:-free)?\.app|\.ngrok\.io|\.trycloudflare\.com)",
    )
});
/// `{{ x }}`, `{% x %}`, `<%= x %>`, `${x}`: a template fills these in, nobody can say with what.
static FILLED_IN: LazyLock<Regex> = LazyLock::new(|| re(r"\{\{|\{%|<%|\$\{|<\?|\{#"));
static WHOLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^https?://"));
static SCHEME: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:[a-z][a-z0-9+.-]*:|//)"));

/// What stands in these isn't read by a visitor.
const SILENT: [&str; 5] = ["script", "style", "noscript", "template", "svg"];
const SKIPPED_FOLDERS: [&str; 3] = ["node_modules", "bower_components", "vendor"];
/// With one of these a link without an address does something after all.
const SCRIPTED: [&str; 6] = [
    "onclick",
    "role",
    "@click",
    "x-on:click",
    "data-toggle",
    "data-bs-toggle",
];

/// What is found in the text of one page. Links to files aren't looked up.
pub fn check(html: &str) -> Vec<Finding> {
    look(html, None, None)
}

/// Reads one file. `root` is the folder that becomes the site: links that begin with `/` count
/// from there, and without it they aren't looked up.
pub fn check_file(path: &Path, root: Option<&Path>) -> io::Result<Vec<Finding>> {
    let text = fs::read(path)?;
    Ok(look(&String::from_utf8_lossy(&text), path.parent(), root))
}

/// Reads every `.html` and `.htm` file under `root`, in the order of their names. Hidden folders,
/// `node_modules`, `bower_components` and `vendor` are left out, and links to folders aren't
/// followed.
pub fn check_folder(root: &Path) -> io::Result<Vec<Page>> {
    let mut pages = Vec::new();
    walk(root, root, &mut pages)?;
    Ok(pages)
}

fn walk(folder: &Path, root: &Path, pages: &mut Vec<Page>) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    let (folders, files): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .partition(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    for file in files {
        let path = file.path();
        let is_page = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm"));
        if is_page && path.is_file() {
            let findings = check_file(&path, Some(root))?;
            pages.push(Page { path, findings });
        }
    }
    for sub in folders {
        let name = sub.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with('.') && !SKIPPED_FOLDERS.contains(&name.as_ref()) {
            walk(&sub.path(), root, pages)?;
        }
    }
    Ok(())
}

/// Collects findings by the byte at which they stand.
#[derive(Default)]
struct Found(Vec<(usize, Level, String)>);

impl Found {
    fn mend(&mut self, at: usize, what: impl Into<String>) {
        self.0.push((at, Level::Mend, what.into()));
    }

    fn look(&mut self, at: usize, what: impl Into<String>) {
        self.0.push((at, Level::Look, what.into()));
    }

    /// In the order of the page, each with its line and letter.
    fn placed(mut self, html: &str) -> Vec<Finding> {
        self.0.sort_by_key(|f| f.0);
        let (mut line, mut line_start, mut read) = (1, 0, 0);
        self.0
            .into_iter()
            .map(|(at, level, what)| {
                line += html[read..at].matches('\n').count();
                if let Some(n) = html[read..at].rfind('\n') {
                    line_start = read + n + 1;
                }
                read = at;
                Finding {
                    level,
                    what,
                    line,
                    column: html[line_start..at].chars().count() + 1,
                }
            })
            .collect()
    }
}

/// The tags and the words of a page that a visitor gets.
struct Seen<'a> {
    tags: Vec<Tag>,
    title: Option<(String, usize)>,
    words: Vec<(&'a str, usize)>,
}

fn seen(html: &str) -> Seen<'_> {
    let mut out = Seen {
        tags: Vec::new(),
        title: None,
        words: Vec::new(),
    };
    // The silent element we are in, and how many of its kind stand in each other
    let mut silent: Option<(String, usize)> = None;
    let mut in_title = false;
    for token in html::read(html) {
        if let Some((name, depth)) = &mut silent {
            match token {
                Token::Start(tag) if tag.name == *name && !tag.closes_itself => *depth += 1,
                Token::End(end) if end == *name => *depth -= 1,
                _ => {}
            }
            if *depth == 0 {
                silent = None;
            }
            continue;
        }
        match token {
            Token::Start(tag) => {
                let raw = tag.name == "script" || tag.name == "style";
                if SILENT.contains(&tag.name.as_str()) && (raw || !tag.closes_itself) {
                    silent = Some((tag.name.clone(), 1));
                }
                if tag.name == "title" && out.title.is_none() {
                    in_title = true;
                    out.title = Some((String::new(), tag.at));
                }
                out.tags.push(tag);
            }
            Token::End(name) => in_title &= name != "title",
            Token::Text { text, at } => {
                if let (true, Some((title, _))) = (in_title, &mut out.title) {
                    title.push_str(text);
                }
                out.words.push((text, at));
            }
        }
    }
    out
}

fn look(html: &str, folder: Option<&Path>, root: Option<&Path>) -> Vec<Finding> {
    let page = seen(html);
    let mut found = Found::default();
    let mut meta: HashMap<String, (&str, usize)> = HashMap::new();
    for tag in page.tags.iter().filter(|t| t.name == "meta") {
        let name = tag.get("property").or_else(|| tag.get("name"));
        if let Some(name) = name.filter(|n| !n.is_empty()) {
            let content = tag.get("content").unwrap_or("").trim();
            meta.entry(name.to_lowercase()).or_insert((content, tag.at));
        }
    }

    // A layout or a partial has no head of its own: what it lacks may stand somewhere else.
    // A page that sends you on at once is seen by nobody.
    let sends_on = page.tags.iter().any(|t| {
        t.name == "meta"
            && t.get("http-equiv")
                .is_some_and(|v| v.eq_ignore_ascii_case("refresh"))
    });
    let first = |name: &str| page.tags.iter().find(|t| t.name == name);
    if let (Some(html), Some(head), false) = (first("html"), first("head"), sends_on) {
        whole_page(&page, html, head.at, &meta, &mut found);
    }
    for name in ["robots", "googlebot"] {
        if let Some((content, at)) = meta.get(name) {
            if content.to_lowercase().contains("noindex") {
                found.mend(*at, "noindex: search engines leave this page out");
            }
        }
    }
    for tag in &page.tags {
        addresses(tag, folder, root, &mut found);
    }
    for (text, at) in &page.words {
        for (pattern, name) in [(&LEFT_OVER, "left over"), (&EXAMPLE, "words of an example")] {
            for m in pattern.find_iter(text) {
                let (at, what) = (at + m.start(), format!("{name}: {}", m.as_str()));
                if what.to_lowercase().contains("lorem") {
                    found.mend(at, what);
                } else {
                    found.look(at, what);
                }
            }
        }
    }
    found.placed(html)
}

fn whole_page(
    page: &Seen<'_>,
    html: &Tag,
    head: usize,
    meta: &HashMap<String, (&str, usize)>,
    found: &mut Found,
) {
    let (title, at) = page
        .title
        .as_ref()
        .map_or((String::new(), head), |(t, at)| {
            (t.split_whitespace().collect::<Vec<_>>().join(" "), *at)
        });
    if title.is_empty() {
        found.mend(
            at,
            "no title: the browser tab and the search result show the address",
        );
    } else if DEFAULT.is_match(&title) {
        found.mend(at, format!("the title is still a default: {title}"));
    }
    for (name, what) in [
        (
            "description",
            "no meta description: a search engine picks a sentence itself",
        ),
        (
            "viewport",
            "no viewport: a phone shows the wide page made small",
        ),
    ] {
        let (content, at) = meta.get(name).copied().unwrap_or(("", head));
        if content.is_empty() {
            found.mend(at, what);
        }
    }
    let (picture, at) = ["og:image", "og:image:url", "twitter:image"]
        .iter()
        .find_map(|name| meta.get(*name).copied())
        .unwrap_or(("", head));
    if picture.is_empty() {
        found.mend(at, "no og:image: a shared link shows no picture");
    } else if !FILLED_IN.is_match(picture) && !WHOLE.is_match(picture) {
        found.mend(
            at,
            format!("og:image has to be a whole address, with https: {picture}"),
        );
    }
    if html.get("lang").is_none_or(str::is_empty) {
        found.look(
            html.at,
            "no lang on <html>: a screen reader guesses the language",
        );
    }
    let h1: Vec<usize> = page
        .tags
        .iter()
        .filter(|t| t.name == "h1")
        .map(|t| t.at)
        .collect();
    match h1[..] {
        [] => found.look(head, "no h1 on this page"),
        [_] => {}
        [_, second, ..] => found.look(second, format!("{} h1 on this page", h1.len())),
    }
}

fn addresses(tag: &Tag, folder: Option<&Path>, root: Option<&Path>, found: &mut Found) {
    for key in ["href", "src", "action", "content"] {
        let value = tag.get(key).unwrap_or("").trim();
        if value.is_empty() || FILLED_IN.is_match(value) {
            continue;
        }
        let leads_to_file =
            key == "src" || (key == "href" && ["a", "link", "area"].contains(&tag.name.as_str()));
        if OWN_COMPUTER.is_match(value) {
            found.mend(
                tag.at,
                format!("this address works on your own computer only: {value}"),
            );
        } else if key != "content" && PREVIEW.is_match(value) {
            found.look(
                tag.at,
                format!("an address of a preview or test site: {value}"),
            );
        } else if leads_to_file && folder.is_some_and(|f| missing(value, f, root)) {
            found.mend(tag.at, format!("nothing stands at {value}"));
        }
    }
    if tag.name == "a"
        && tag
            .get("href")
            .is_some_and(|h| matches!(h.trim(), "" | "#"))
        && !SCRIPTED.iter().any(|k| tag.get(k).is_some())
    {
        found.look(tag.at, "a link that leads nowhere");
    } else if tag.name == "img" && tag.get("alt").is_none() {
        found.look(
            tag.at,
            "a picture without alt: write what it shows, or alt=\"\" when it is decoration",
        );
    }
}

/// Whether an address leads to a file that isn't there. An address of another site, or one from
/// the root when the root isn't known, is never called missing.
fn missing(address: &str, folder: &Path, root: Option<&Path>) -> bool {
    let path = address.split(['?', '#']).next().unwrap_or("");
    if path.is_empty() || SCHEME.is_match(address) {
        return false;
    }
    let path = percent_decoded(path);
    let target = match (path.strip_prefix('/'), root) {
        (Some(rest), Some(root)) => root.join(rest.trim_start_matches('/')),
        (Some(_), None) => return false,
        (None, _) => folder.join(&path),
    };
    let target = without_dots(&target);
    if target.is_dir() {
        return !["index.html", "index.htm"]
            .iter()
            .any(|p| target.join(p).is_file());
    }
    // Many hosts show about.html at /about
    let mut with_html = target.clone().into_os_string();
    with_html.push(".html");
    !target.is_file() && !Path::new(&with_html).is_file()
}

fn percent_decoded(path: &str) -> String {
    let (bytes, mut out, mut i) = (path.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        let code = path
            .get(i + 1..i + 3)
            .filter(|_| bytes[i] == b'%')
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `blog/../about` is `about`, also when there is no folder `blog`.
fn without_dots(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(out.components().next_back(), Some(Component::Normal(_))) =>
            {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}
