use before_launch::{check_file, check_folder, Level, Page};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
Names what visitors, chat apps and search engines would trip over in the pages of a built site.
It reads files and changes nothing, and nothing goes over the network.

Usage: before-launch [OPTIONS] PATH..

PATH is the folder that becomes the site, such as public, dist or book, or one .html file.

Options:
  --strict   what somebody has to judge counts as a fault too
  --github   write annotations for GitHub Actions
  --help     this text
  --version  the version

Ends with 0 when there is nothing to mend, 1 when there is, 2 when a path can't be read.";

fn main() -> ExitCode {
    let (mut strict, mut github, mut paths) = (false, false, Vec::new());
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("--strict") => strict = true,
            Some("--github") => github = true,
            Some("--help" | "-h") => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            Some("--version" | "-V") => {
                println!("before-launch {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            Some(other) if other.starts_with("--") => {
                eprintln!("There is no option {other}.\n\n{HELP}");
                return ExitCode::from(2);
            }
            _ => paths.push(arg),
        }
    }
    if paths.is_empty() {
        eprintln!("{HELP}");
        return ExitCode::from(2);
    }

    let mut pages = Vec::new();
    for path in &paths {
        let path = Path::new(path);
        let read = if path.is_dir() {
            check_folder(path)
        } else {
            check_file(path, None).map(|findings| {
                vec![Page {
                    path: path.to_path_buf(),
                    findings,
                }]
            })
        };
        match read {
            Ok(found) => pages.extend(found),
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::from(2);
            }
        }
    }

    for page in pages.iter().filter(|p| !p.findings.is_empty()) {
        if github {
            annotate(page);
            continue;
        }
        println!("{}", page.path.display());
        for finding in &page.findings {
            println!("  {finding}");
        }
        println!();
    }
    let all = || pages.iter().flat_map(|p| &p.findings);
    let mend = all().filter(|f| f.level == Level::Mend).count();
    let look = all().count() - mend;
    let read = pages.len();
    let s = if read == 1 { "" } else { "s" };
    println!("{read} page{s} read, {mend} to mend, {look} to look at.");
    if read == 0 {
        eprintln!("There is no .html file here. Build the site first?");
        return ExitCode::from(2);
    }
    ExitCode::from(u8::from(mend > 0 || strict && look > 0))
}

/// <https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-commands>
fn annotate(page: &Page) {
    let escape = |text: &str| {
        text.replace('%', "%25")
            .replace('\r', "%0D")
            .replace('\n', "%0A")
    };
    let file = escape(&page.path.display().to_string())
        .replace(':', "%3A")
        .replace(',', "%2C");
    for f in &page.findings {
        let level = match f.level {
            Level::Mend => "error",
            Level::Look => "notice",
        };
        println!(
            "::{level} file={file},line={},col={}::{}",
            f.line,
            f.column,
            escape(&f.what)
        );
    }
}
