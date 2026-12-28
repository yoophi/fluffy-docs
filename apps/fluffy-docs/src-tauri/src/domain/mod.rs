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
