/// Names the app never shows and never lets an agent touch.
pub fn is_excluded(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}
