# before-launch

Reads the pages of a built site and names what a visitor, a chat app or a search engine would trip over, each with its line. For any site that ends up as HTML files: Zola, mdBook, Hugo, Astro, or written by hand.

```
$ before-launch public
public/index.html
  4:3  MEND  the title is still a default: Vite App
  5:3  MEND  noindex: search engines leave this page out
  7:3  MEND  this address works on your own computer only: http://localhost:3000/
  14:84  MEND  nothing stands at gone.html#x
  15:3  look  a link that leads nowhere

5 pages read, 4 to mend, 1 to look at.
```

`MEND` hurts a launch, `look` needs your judgment. It only reads, and nothing goes over the network.

What stands in more than three pages comes from their layout, so it is told once, with the number of pages.

## Install

```
cargo install before-launch
```

## What it names

- a title that is missing or still `Vite App`, no description, no `og:image` or one that isn't a whole address, no viewport
- `noindex` that was meant for the test site
- addresses that work on your own computer only, and those of a preview site
- links and pictures whose file isn't there; links that begin with `/` count from the folder you give
- lorem ipsum, `TODO`, `Your company here`
- links that lead nowhere, pictures without `alt`, no `lang`, no `h1` or several

What a template still has to fill in, such as `{{ url }}`, is left alone. Words inside a script or an SVG are skipped.

## In a workflow

It ends with 1 when there is something to mend, with `--strict` also when there is something to look at.

```yaml
- run: zola build
- run: cargo install before-launch
- run: before-launch --github public
```

`--github` writes the findings as annotations of GitHub Actions.

## As a library

```rust
for page in before_launch::check_folder("public".as_ref())? {
    for finding in page.findings {
        println!("{}: {finding}", page.path.display());
    }
}
```

`check` takes the text of one page and touches no file. The only dependency is `regex`.

## What it doesn't do

It doesn't check whether your HTML is valid, it doesn't open links to other sites, and it doesn't run scripts: a page that a script draws looks empty to it, as it does to many readers.

## Who makes it

[LaunchYay](https://launchyay.com), where founders launch together every Tuesday. An AI agent helped to write it. The same check for a page that is online stands at [launchyay.com/check](https://launchyay.com/check). MIT license.
