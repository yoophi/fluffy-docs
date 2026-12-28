use std::path::Path;

/// Names the app never shows and never lets an agent touch.
pub fn is_excluded(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

pub fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
    })
}

/// A link as written in a document: its decoded path and the heading after `#`.
pub fn parse_link(href: &str) -> (String, Option<String>) {
    let decode = |text: &str| {
        percent_encoding::percent_decode_str(text)
            .decode_utf8_lossy()
            .into_owned()
    };
    match href.split_once('#') {
        Some((path, heading)) => (decode(path), Some(decode(heading))),
        None => (decode(href), None),
    }
}

/// The viewer turns `[[note#heading]]` into a link to `note#heading.md`.
pub fn split_wikilink_heading(path: &str) -> Option<(String, String)> {
    let (note, heading) = path.strip_suffix(".md")?.split_once('#')?;
    Some((format!("{note}.md"), heading.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_split_into_its_path_and_heading() {
        let link = |href| {
            let (path, heading) = parse_link(href);
            (path, heading.unwrap_or_default())
        };
        assert_eq!(link("a.md#h"), ("a.md".into(), "h".into()));
        assert_eq!(
            link("./%ED%95%9C%EA%B8%80.md"),
            ("./한글.md".into(), "".into())
        );
        assert_eq!(link("#h"), ("".into(), "h".into()));
        // The hash of a wikilink stays in the path until no file is found under that name.
        assert_eq!(link("./a%23h.md"), ("./a#h.md".into(), "".into()));
        assert_eq!(
            split_wikilink_heading("./a#h.md"),
            Some(("./a.md".into(), "h".into()))
        );
        assert_eq!(split_wikilink_heading("./a.md"), None);
    }
}
