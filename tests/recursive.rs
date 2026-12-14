//! Recursive types walk through the sink without a generic per level.
//!
//! Written by hand: `#[derive(Validate)]` rejects a `nested` field of the type's own type,
//! because the derived error set would contain itself.

use std::ops::ControlFlow;

use vetter::{
    Builtin, Constraint, ErrorKind, RuleEntry, RuleTable, Segment, Sink, Validate, ValidateExt,
    ValidationError,
};

const NAME: RuleEntry<<Builtin as vetter::ErrorSet>::Code> =
    RuleEntry::new("name", "length", ErrorKind::Length, Constraint::Opaque);
const VALUE: RuleEntry<<Builtin as vetter::ErrorSet>::Code> =
    RuleEntry::new("value", "range", ErrorKind::Range, Constraint::Opaque);

/// A tree whose every node needs a non-empty name.
struct Node {
    name: String,
    children: Vec<Node>,
}

impl RuleTable for Node {
    type Errors = Builtin;

    const RULES: &'static [RuleEntry<<Builtin as vetter::ErrorSet>::Code>] = &[NAME];
}

impl Validate for Node {
    fn violations_in(&self, cx: &(), sink: &mut Sink<'_, Builtin>) -> ControlFlow<()> {
        if self.name.is_empty() {
            sink(ValidationError::from_entry(&Self::RULES[0]))?;
        }

        self.children
            .violations_in(cx, &mut |error| sink(error.at(Segment::Field("children"))))
    }
}

/// A list whose every link needs a positive value.
struct List {
    value: u32,
    next: Option<Box<List>>,
}

impl RuleTable for List {
    type Errors = Builtin;

    const RULES: &'static [RuleEntry<<Builtin as vetter::ErrorSet>::Code>] = &[VALUE];
}

impl Validate for List {
    fn violations_in(&self, cx: &(), sink: &mut Sink<'_, Builtin>) -> ControlFlow<()> {
        if self.value == 0 {
            sink(ValidationError::from_entry(&Self::RULES[0]))?;
        }

        self.next
            .violations_in(cx, &mut |error| sink(error.at(Segment::Field("next"))))
    }
}

fn node(name: &str, children: Vec<Node>) -> Node {
    Node {
        name: name.to_owned(),
        children,
    }
}

fn list(values: &[u32]) -> Option<Box<List>> {
    values
        .iter()
        .rev()
        .fold(None, |next, &value| Some(Box::new(List { value, next })))
}

/// A tree with empty names at `children[0].children[1]` and `children[1]`.
fn broken_tree() -> Node {
    node(
        "root",
        vec![
            node("a", vec![node("a0", Vec::new()), node("", Vec::new())]),
            node("", Vec::new()),
        ],
    )
}

#[test]
fn a_valid_tree_and_list_pass() {
    let tree = node("root", vec![node("a", vec![node("b", Vec::new())])]);
    let list = list(&[1, 2, 3]).expect("three links");

    assert!(tree.validate().is_ok());
    assert!(tree.validate_all().is_ok());
    assert!(list.validate().is_ok());
    assert!(list.validate_all().is_ok());
}

#[test]
fn a_tree_fails_fast_at_the_first_bad_node() {
    let error = broken_tree().validate().expect_err("empty names");

    assert_eq!(error.path().to_string(), "children[0].children[1].name");
}

#[test]
fn a_tree_collects_every_bad_node_in_walk_order() {
    let errors = broken_tree().validate_all().expect_err("empty names");
    let paths: Vec<String> = errors.iter().map(|e| e.path().to_string()).collect();

    assert_eq!(paths, ["children[0].children[1].name", "children[1].name"]);
}

#[test]
fn a_list_reports_the_depth_of_each_bad_link() {
    let list = list(&[1, 0, 2, 0]).expect("four links");
    let first = list.validate().expect_err("zero value");
    let all = list.validate_all().expect_err("zero values");
    let paths: Vec<String> = all.iter().map(|e| e.path().to_string()).collect();

    assert_eq!(first.path().to_string(), "next.value");
    assert_eq!(paths, ["next.value", "next.next.next.value"]);
}

#[test]
fn a_sink_that_breaks_after_two_violations_sees_exactly_two() {
    let tree = node(
        "",
        vec![
            node("", Vec::new()),
            node("", Vec::new()),
            node("", Vec::new()),
        ],
    );
    let mut seen = Vec::new();

    let flow = tree.violations(&mut |error| {
        seen.push(error.path().to_string());

        match seen.len() {
            2 => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        }
    });

    assert_eq!(flow, ControlFlow::Break(()));
    assert_eq!(seen, ["name", "children[0].name"]);
}

#[test]
fn a_sink_that_never_breaks_sees_every_violation() {
    let tree = broken_tree();
    let mut count = 0;

    let flow = tree.violations(&mut |_| {
        count += 1;

        ControlFlow::Continue(())
    });

    assert_eq!(flow, ControlFlow::Continue(()));
    assert_eq!(count, 2);
}
