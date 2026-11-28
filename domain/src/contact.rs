use serde::{Deserialize, Serialize};

use crate::Id;

const NAME_LIMIT: usize = 100;
const NAME_STORED_LIMIT: usize = 100;
const EMAIL_LIMIT: usize = 254;
const EMAIL_STORED_LIMIT: usize = 254;
const _: () = assert!(NAME_LIMIT <= NAME_STORED_LIMIT && EMAIL_LIMIT <= EMAIL_STORED_LIMIT);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

impl Name {
    /// When the trimmed text has between 1 and `NAME_LIMIT` characters, `new` shall return it as a name.
    /// If the trimmed text is empty or longer than `NAME_LIMIT`, then `new` shall return `None`.
    pub fn new(text: &str) -> Option<Name> {
        Name::within(text.trim(), NAME_LIMIT)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn within(text: &str, limit: usize) -> Option<Name> {
        let length: usize = text.chars().count();
        (length > 0 && length <= limit).then(|| Name(text.to_string()))
    }
}

impl TryFrom<String> for Name {
    type Error = String;

    fn try_from(text: String) -> Result<Name, String> {
        Name::within(&text, NAME_STORED_LIMIT).ok_or(text)
    }
}

impl From<Name> for String {
    fn from(name: Name) -> String {
        name.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Email(String);

impl Email {
    /// When the trimmed text has one `@` with text on both sides and at most `EMAIL_LIMIT` characters, `new` shall return it lowercased.
    /// If the text has no `@`, more than one, nothing on one side of it, or more than `EMAIL_LIMIT` characters, then `new` shall return `None`.
    pub fn new(text: &str) -> Option<Email> {
        Email::within(&text.trim().to_lowercase(), EMAIL_LIMIT)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn within(text: &str, limit: usize) -> Option<Email> {
        let parts: Vec<&str> = text.split('@').collect();
        let shaped: bool = matches!(parts.as_slice(), [local, domain] if !local.is_empty() && !domain.is_empty());
        (shaped && text.chars().count() <= limit).then(|| Email(text.to_string()))
    }
}

impl TryFrom<String> for Email {
    type Error = String;

    fn try_from(text: String) -> Result<Email, String> {
        Email::within(&text, EMAIL_STORED_LIMIT).ok_or(text)
    }
}

impl From<Email> for String {
    fn from(email: Email) -> String {
        email.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Name,
    Email,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub name: Name,
    pub email: Email,
}

impl Contact {
    /// When both the name and the email are valid, `parse` shall return the contact.
    /// If any field is invalid, then `parse` shall return every invalid field, in field order.
    pub fn parse(name: &str, email: &str) -> Result<Contact, Vec<Field>> {
        match (Name::new(name), Email::new(email)) {
            (Some(name), Some(email)) => Ok(Contact { name, email }),
            (None, Some(_)) => Err(vec![Field::Name]),
            (Some(_), None) => Err(vec![Field::Email]),
            (None, None) => Err(vec![Field::Name, Field::Email]),
        }
    }
}

pub type ContactId = Id<Contact>;

#[cfg(test)]
mod tests {
    use super::{Contact, Email, Field, Name};

    #[test]
    fn name_new_returns_trimmed_text_of_one_to_limit_characters() {
        assert_eq!(Name::new("  a  ").as_ref().map(Name::as_str), Some("a"));
        assert_eq!(Name::new(&"é".repeat(100)).as_ref().map(Name::as_str), Some("é".repeat(100).as_str()));
    }

    #[test]
    fn name_new_returns_none_for_empty_or_over_limit_text() {
        assert_eq!(Name::new(""), None);
        assert_eq!(Name::new("   "), None);
        assert_eq!(Name::new(&"a".repeat(101)), None);
    }

    #[test]
    fn email_new_returns_one_at_with_text_on_both_sides_within_limit_lowercased() {
        assert_eq!(Email::new("  Ada@Example.COM ").as_ref().map(Email::as_str), Some("ada@example.com"));
        let longest: String = format!("{}@b", "a".repeat(252));
        assert_eq!(Email::new(&longest).as_ref().map(Email::as_str), Some(longest.as_str()));
    }

    #[test]
    fn email_new_returns_none_for_no_at_several_at_an_empty_side_or_over_limit() {
        assert_eq!(Email::new("ada.example.com"), None);
        assert_eq!(Email::new("ada@ex@ample.com"), None);
        assert_eq!(Email::new("@example.com"), None);
        assert_eq!(Email::new("ada@"), None);
        assert_eq!(Email::new(&format!("{}@b", "a".repeat(253))), None);
    }

    #[test]
    fn parse_returns_the_contact_when_both_fields_are_valid() {
        assert_eq!(
            Contact::parse(" Ada ", "Ada@Example.com"),
            Ok(Contact {
                name: Name("Ada".to_string()),
                email: Email("ada@example.com".to_string()),
            })
        );
    }

    #[test]
    fn parse_returns_every_invalid_field_in_field_order() {
        assert_eq!(Contact::parse("", "ada@example.com"), Err(vec![Field::Name]));
        assert_eq!(Contact::parse("Ada", "ada"), Err(vec![Field::Email]));
        assert_eq!(Contact::parse("", "ada"), Err(vec![Field::Name, Field::Email]));
    }
}
