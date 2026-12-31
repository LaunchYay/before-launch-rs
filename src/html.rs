//! A small reader of HTML: tags with their attributes, and text, each with its place.
//! It forgives broken HTML, as a browser does.

pub struct Tag {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    /// Byte at which the tag begins.
    pub at: usize,
    pub closes_itself: bool,
}

impl Tag {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

pub enum Token<'a> {
    Start(Tag),
    End(String),
    Text { text: &'a str, at: usize },
}

/// What stands in these isn't HTML, up to their own end tag.
const RAW: [&str; 4] = ["script", "style", "title", "textarea"];

pub fn read(html: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < html.len() {
        let rest = &html[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            at = comment.find("-->").map_or(html.len(), |n| at + 4 + n + 3);
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            at = rest.find('>').map_or(html.len(), |n| at + n + 1);
        } else if opens(rest, "</") {
            let Some(end) = rest.find('>') else { break };
            out.push(Token::End(name_of(&rest[2..end])));
            at += end + 1;
        } else if opens(rest, "<") {
            let Some((tag, end)) = start_tag(html, at) else {
                break;
            };
            at = end;
            let raw = RAW.contains(&tag.name.as_str());
            let name = tag.name.clone();
            out.push(Token::Start(tag));
            if raw {
                let end = end_of_raw(html, at, &name);
                if end > at {
                    out.push(Token::Text {
                        text: &html[at..end],
                        at,
                    });
                }
                at = end;
            }
        } else {
            // A lone "<" is text, so the search for the next one begins behind it
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let end = rest[first..].find('<').map_or(rest.len(), |n| n + first);
            out.push(Token::Text {
                text: &rest[..end],
                at,
            });
            at += end;
        }
    }
    out
}

/// Whether a tag begins here: the sign, then a letter.
fn opens(rest: &str, sign: &str) -> bool {
    rest.strip_prefix(sign)
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic()))
}

fn name_of(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// The place of `</name`, or the end of the text.
fn end_of_raw(html: &str, from: usize, name: &str) -> usize {
    let mut at = from;
    while let Some(n) = html[at..].find("</") {
        let after = &html.as_bytes()[at + n + 2..];
        if after.len() >= name.len() && after[..name.len()].eq_ignore_ascii_case(name.as_bytes()) {
            return at + n;
        }
        at += n + 2;
    }
    html.len()
}

/// The tag that begins at `at` and the byte behind it. None: it never ends.
fn start_tag(html: &str, at: usize) -> Option<(Tag, usize)> {
    let b = html.as_bytes();
    let mut i = at + 1;
    while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'/' && b[i] != b'>' {
        i += 1;
    }
    let mut tag = Tag {
        name: html[at + 1..i].to_ascii_lowercase(),
        attrs: Vec::new(),
        at,
        closes_itself: false,
    };
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            tag.closes_itself = b[i] == b'/';
            i += 1;
        }
        if *b.get(i)? == b'>' {
            return Some((tag, i + 1));
        }
        tag.closes_itself = false;
        let start = i;
        i += 1;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let key = html[start..i].to_ascii_lowercase();
        let mut next = i;
        while next < b.len() && b[next].is_ascii_whitespace() {
            next += 1;
        }
        let mut value = "";
        if b.get(next) == Some(&b'=') {
            i = next + 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let quote = *b.get(i)?;
            if quote == b'"' || quote == b'\'' {
                let end = i + 1 + html[i + 1..].find(quote as char)?;
                value = &html[i + 1..end];
                i = end + 1;
            } else {
                let start = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                value = &html[start..i];
            }
        }
        // The first of two attributes with one name counts
        if tag.get(&key).is_none() {
            tag.attrs.push((key, unescape(value)));
        }
    }
}

/// Only what is written with a sign in an address or a name.
fn unescape(value: &str) -> String {
    if !value.contains('&') {
        return value.to_string();
    }
    value
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&#x2F;", "/")
        .replace("&#47;", "/")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
