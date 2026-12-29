use std::path::Path;

/// Names the app never shows and never lets an agent touch.
pub fn is_excluded(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// Whether the app shows a file.
pub fn is_document(path: &Path) -> bool {
    has_extension(path, &["md", "markdown"]) || is_html(path)
}

pub fn is_html(path: &Path) -> bool {
    has_extension(path, &["html", "htm"])
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .is_some_and(|own| extensions.iter().any(|item| own.eq_ignore_ascii_case(item)))
}

/// Whether a file or folder may be given this name and still be shown.
pub fn valid_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("이름을 입력하세요.".into());
    }
    if name.contains(['/', ':', '\0']) {
        return Err("이름에 / 와 : 는 쓸 수 없습니다.".into());
    }
    if is_excluded(name) {
        return Err("점으로 시작하는 이름과 node_modules는 쓸 수 없습니다.".into());
    }
    if name.len() > 255 {
        return Err("이름이 너무 깁니다.".into());
    }
    Ok(())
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
