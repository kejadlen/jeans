/// The guide `jeans guide NAME` prints, or `None` for an unknown name.
pub fn guide(name: &str) -> Option<&'static str> {
    match name {
        "stakeholder" => Some(include_str!("guides/stakeholder.md")),
        "developer" => Some(include_str!("guides/developer.md")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_are_embedded() {
        assert!(guide("stakeholder").unwrap().starts_with("# Stakeholder"));
        assert!(guide("developer").unwrap().contains("jeans show"));
        assert!(guide("nobody").is_none());
    }
}
