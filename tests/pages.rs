use before_launch::{check, check_file, check_folder, Finding, Level};
use std::path::{Path, PathBuf};
use std::process::Command;

fn site() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/site")
}

fn words(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.what.as_str()).collect()
}

#[test]
fn every_mistake_is_named_at_its_place() {
    use Level::{Look, Mend};
    let found = check_file(&site().join("index.html"), Some(&site())).unwrap();
    let found: Vec<_> = found
        .iter()
        .map(|f| (f.line, f.column, f.level, f.what.as_str()))
        .collect();
    let want = [
        (
            2,
            1,
            Look,
            "no lang on <html>: a screen reader guesses the language",
        ),
        (
            3,
            1,
            Mend,
            "no meta description: a search engine picks a sentence itself",
        ),
        (
            3,
            1,
            Mend,
            "no viewport: a phone shows the wide page made small",
        ),
        (4, 3, Mend, "the title is still a default: Vite App"),
        (5, 3, Mend, "noindex: search engines leave this page out"),
        (
            6,
            3,
            Mend,
            "og:image has to be a whole address, with https: /share.png",
        ),
        (
            7,
            3,
            Mend,
            "this address works on your own computer only: http://localhost:3000/",
        ),
        (11, 3, Look, "2 h1 on this page"),
        (13, 6, Mend, "left over: Lorem ipsum"),
        (14, 84, Mend, "nothing stands at gone.html#x"),
        (14, 115, Mend, "nothing stands at /img/"),
        (15, 3, Look, "a link that leads nowhere"),
        (16, 32, Mend, "nothing stands at img/b.png"),
        (
            16,
            32,
            Look,
            "a picture without alt: write what it shows, or alt=\"\" when it is decoration",
        ),
        (
            19,
            3,
            Look,
            "an address of a preview or test site: https://my-app.vercel.app/x",
        ),
    ];
    assert_eq!(found, want);
}

#[test]
fn a_folder_gives_its_pages_in_order() {
    let pages = check_folder(&site()).unwrap();
    let found: Vec<_> = pages
        .iter()
        .map(|p| {
            let path = p.path.strip_prefix(site()).unwrap();
            (path.to_string_lossy().replace('\\', "/"), p.findings.len())
        })
        .collect();
    let want = [
        ("_nav.html", 1),
        ("about.html", 0),
        ("good.html", 0),
        ("index.html", 15),
        ("blog/index.html", 0),
    ];
    assert_eq!(found, want.map(|(p, n)| (p.to_string(), n)));
}

#[test]
fn without_a_folder_no_file_is_looked_up() {
    assert_eq!(
        check(r#"<a href="gone.html">x</a><img src="/b.png" alt="">"#),
        []
    );
}

#[test]
fn broken_html_and_nothing_at_all() {
    for text in [
        "",
        "<",
        "</",
        "<a",
        "<a href",
        "<a href=",
        "<a href=\"",
        "<html><head><title>",
        "<p <b>>",
        "<!--",
        "<!",
        "<a / b>",
        "</script></svg>",
        "\u{feff}<!-- -->",
        "a < b && c > d",
        "<é>",
        "<a href=é>é</a>",
        "<script>",
        "<svg><svg></svg>",
        "%",
    ] {
        check(text);
    }
    assert_eq!(words(&check("<svg/><p>TODO</p>")), ["left over: TODO"]);
    assert_eq!(words(&check("1 < 2 <p>TODO</p>")), ["left over: TODO"]);
    assert_eq!(
        words(&check(
            "<svg><svg></svg>TODO</svg><!-- TODO --><script>'</b> TODO'</script>"
        )),
        [""; 0]
    );
}

#[test]
fn letters_are_counted_and_not_bytes() {
    let found = check("<p>é</p>\n<p>éé TODO</p>");
    assert_eq!((found[0].line, found[0].column), (2, 7));
}

#[test]
fn what_a_template_fills_in_is_left_alone() {
    let found = check(
        r#"<a href="{{ url }}">x</a><img src="<%= x %>" alt=""><p>Hi {{ name }}, Your company here</p>"#,
    );
    assert_eq!(words(&found), ["words of an example: Your company here"]);
}

#[test]
fn attributes_in_every_way_they_are_written() {
    let found =
        check("<A HREF=http://localhost/>x</A><a href = '#' >y</a><a href>z</a><img alt src=x>");
    assert_eq!(
        words(&found),
        [
            "this address works on your own computer only: http://localhost/",
            "a link that leads nowhere",
            "a link that leads nowhere"
        ]
    );
}

fn run(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_before-launch"))
        .args(args)
        .current_dir(site().parent().unwrap())
        .output()
        .unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn the_command_ends_with_what_it_found() {
    let (code, out) = run(&["site"]);
    assert_eq!(code, Some(1));
    assert!(
        out.ends_with("5 pages read, 11 to mend, 5 to look at.\n"),
        "{out}"
    );
    assert!(
        out.contains("  4:3  MEND  the title is still a default: Vite App\n"),
        "{out}"
    );

    assert_eq!(
        run(&["site/good.html"]),
        (Some(0), "1 page read, 0 to mend, 0 to look at.\n".into())
    );
    assert_eq!(run(&["site/img"]).0, Some(2));
    assert_eq!(run(&["nowhere"]).0, Some(2));
    assert_eq!(run(&["--nothing"]).0, Some(2));
    assert_eq!(run(&[]).0, Some(2));

    let (_, out) = run(&["--github", "site/index.html"]);
    assert!(
        out.contains(
            "::error file=site/index.html,line=4,col=3::the title is still a default: Vite App\n"
        ),
        "{out}"
    );
}

#[test]
fn a_page_that_sends_you_on_is_not_asked_for_a_picture() {
    let page = r#"<html><head><meta http-equiv="Refresh" content="0; url=/new"></head></html>"#;
    assert_eq!(check(page), []);
}

#[test]
fn what_stands_on_many_pages_is_told_once() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("many");
    std::fs::create_dir_all(&folder).unwrap();
    for n in 1..=4 {
        let link = if n == 2 { "<a href=gone>x</a>" } else { "" };
        let page = format!("<p>TODO</p>{link}<p>TODO</p>");
        std::fs::write(folder.join(format!("{n}.html")), page).unwrap();
    }
    let (code, out) = run(&[folder.to_str().unwrap()]);
    assert_eq!(code, Some(1));
    assert_eq!(out.matches("left over: TODO").count(), 1, "{out}");
    assert!(out.contains("On 4 pages: look  left over: TODO"), "{out}");
    assert!(out.contains("MEND  nothing stands at gone"), "{out}");
    assert!(
        out.ends_with("4 pages read, 1 to mend, 8 to look at.\n"),
        "{out}"
    );
}
