/// Whose guide `jeans guide` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Role {
    Stakeholder,
    Developer,
}

/// The guide `jeans guide ROLE` prints.
pub fn guide(role: Role) -> &'static str {
    match role {
        Role::Stakeholder => include_str!("guides/stakeholder.md"),
        Role::Developer => include_str!("guides/developer.md"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_are_embedded() {
        assert!(guide(Role::Stakeholder).starts_with("# Stakeholder"));
        assert!(guide(Role::Developer).contains("jeans show"));
    }
}
