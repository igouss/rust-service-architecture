use domain::Id;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email(String);

impl Email {
    /// When the trimmed text has one `@` with text on both sides, `new` shall return it lowercased.
    /// If it does not, then `new` shall return `None`.
    pub fn new(text: &str) -> Option<Email> {
        let text: String = text.trim().to_lowercase();
        let shaped: bool = matches!(text.split_once('@'), Some((local, domain)) if !local.is_empty() && !domain.is_empty() && !domain.contains('@'));
        shaped.then_some(Email(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub email: Email,
}

pub type ContactId = Id<Contact>;
