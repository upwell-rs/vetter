use std::borrow::Cow;

use super::*;

static SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[a-z][a-z0-9-]*$").expect("valid slug regex"));

const RULE: Pattern = Pattern::new("^[a-z][a-z0-9-]*$", &SLUG);

/// Slugs the rule accepts and rejects, as `(text, expected)`.
const CASES: [(&str, bool); 6] = [
    ("web-server-1", true),
    ("a", true),
    ("Web Server", false),
    ("1-web-server", false),
    ("web_server", false),
    ("", false),
];

#[test]
fn check_matches_every_string_type_alike() {
    for (text, expected) in CASES {
        let string = String::from(text);
        let borrowed: Cow<str> = Cow::Borrowed(text);
        let owned: Cow<str> = Cow::Owned(string.clone());
        let boxed: Box<str> = Box::from(text);

        assert_eq!(RULE.check(&string), expected, "String {text:?}");
        assert_eq!(RULE.check(&text), expected, "&str {text:?}");
        assert_eq!(RULE.check(&borrowed), expected, "borrowed Cow {text:?}");
        assert_eq!(RULE.check(&owned), expected, "owned Cow {text:?}");
        assert_eq!(RULE.check(&boxed), expected, "Box<str> {text:?}");
    }
}

#[test]
fn kind_is_pattern() {
    let kind: ErrorKind<NoCode> = <Pattern as Rule<String>>::kind(&RULE);

    assert_eq!(kind, ErrorKind::Pattern);
}

#[test]
fn constraint_is_pattern_source() {
    let constraint = <Pattern as Rule<str>>::constraint(&RULE);

    assert_eq!(constraint, Constraint::Pattern("^[a-z][a-z0-9-]*$"));
}
