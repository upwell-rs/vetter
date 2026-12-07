//! Nested and `using` fields behind struct lifetimes, nested by reference.

use std::convert::Infallible;

use super::*;

/// A line borrowing its item: a nested field behind the struct's lifetime.
#[derive(Validate)]
struct Line<'a> {
    #[validate(nested)]
    item: &'a Item,
}

/// Borrowed lines: one behind a reference with a lifetime of its own, one held by value.
#[derive(Validate)]
struct Lines<'a, 'b> {
    #[validate(nested)]
    first: &'a Line<'b>,
    #[validate(nested)]
    rest: Line<'b>,
}

/// Codes of [`NoteShort`].
#[derive(Code)]
enum NoteCode {
    TooShort,
}

/// Rejects a borrowed note shorter than four characters.
struct NoteShort;

impl<'a> Validator<&'a str> for NoteShort {
    type Error = Infallible;
    type Code = NoteCode;

    fn validate(&self, note: &&'a str) -> Result<(), Outcome<Infallible, NoteCode>> {
        if note.chars().count() < 4 {
            return Err(Outcome::Invalid(ErrorKind::Custom(NoteCode::TooShort)));
        }

        Ok(())
    }
}

impl Resolve<NoteShort> for Shop {
    fn resolve(&self) -> Result<NoteShort, ResolveError> {
        Ok(NoteShort)
    }
}

/// A memo borrowing its note: a `using` field behind the struct's lifetime.
#[derive(Validate)]
struct Memo<'a> {
    #[validate(using = NoteShort)]
    note: &'a str,
}

/// A memo behind a reference with a lifetime of its own.
#[derive(Validate)]
struct Memos<'a, 'b> {
    #[validate(nested)]
    first: &'a Memo<'b>,
}

#[test]
fn borrowed_nested_fields_lift_their_errors_at_their_paths() {
    let shop = Shop::new(Some(CATALOGUE));
    let (known, old, unknown) = (item("abc", 1), item("old", 1), item("nope", 1));
    let (known_line, old_line) = (Line { item: &known }, Line { item: &old });
    let valid = Lines {
        first: &known_line,
        rest: Line { item: &known },
    };
    let invalid = Lines {
        first: &old_line,
        rest: Line { item: &unknown },
    };

    let error = invalid.validate_in(&shop).expect_err("discontinued sku");
    let errors = invalid.validate_all_in(&shop).expect_err("two failures");
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

    assert!(valid.validate_in(&shop).is_ok());
    assert!(valid.validate_all_in(&shop).is_ok());
    assert_eq!(
        error.kind(),
        ErrorKind::Custom(LinesCode::First(LineCode::Item(ItemCode::SkuKnown(
            SkuCode::Discontinued
        ))))
    );
    assert_eq!(error.path().to_string(), "first.item.sku");
    assert_eq!(
        lines,
        [
            "first.item.sku: custom rule `First(Item(SkuKnown(Discontinued)))` failed",
            "rest.item.sku: value not allowed",
        ]
    );
}

#[test]
fn a_borrowed_using_field_nested_through_lifetimes_lifts_its_code() {
    let shop = Shop::new(Some(CATALOGUE));
    let note = String::from("hm");
    let (long, short) = (
        Memo {
            note: "long enough",
        },
        Memo { note: &note },
    );
    let valid = Memos { first: &long };
    let invalid = Memos { first: &short };

    let error = invalid.validate_in(&shop).expect_err("short note");
    let errors = invalid.validate_all_in(&shop).expect_err("short note");

    assert!(valid.validate_in(&shop).is_ok());
    assert!(valid.validate_all_in(&shop).is_ok());
    assert_eq!(
        error.kind(),
        ErrorKind::Custom(MemosCode::First(MemoCode::NoteShort(NoteCode::TooShort)))
    );
    assert_eq!(error.rule(), "NoteShort");
    assert_eq!(error.path().to_string(), "first.note");
    assert_eq!(errors.len(), 1);
    assert_eq!(shop.lookups(), 0);
}
