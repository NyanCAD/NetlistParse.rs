//! Spectre error reporting: a malformed statement must produce an `Error`
//! token (what consumers count as a parse error) and leave the statements
//! around it intact. A CST dump alone cannot catch a silent drop: skipped
//! text is trivia and does not appear in it.

use netlist_syntax::{SyntaxKind, SyntaxNode};

fn parse(src: &str) -> SyntaxNode {
    let tree = netlist_syntax::parse_spectre(src);
    assert_eq!(tree.text().to_string(), src, "lossless round-trip failed");
    tree
}

fn error_count(tree: &SyntaxNode) -> usize {
    tree.descendants_with_tokens()
        .filter(|e| e.kind() == SyntaxKind::Error)
        .count()
}

/// Top-level statements as `(kind, trimmed text)`.
fn statements(tree: &SyntaxNode) -> Vec<(SyntaxKind, String)> {
    tree.children()
        .map(|n| (n.kind(), n.text().to_string().trim().to_string()))
        .collect()
}

const NEXT: &str = "r9 (a b) resistor r=1k\n";

/// `src` followed by `NEXT` has `errors` errors, and `NEXT` still parses as
/// its own top-level `Instance`.
fn assert_errors_then_instance(src: &str, errors: usize) {
    let src = format!("{src}{NEXT}");
    let tree = parse(&src);
    assert_eq!(error_count(&tree), errors, "{src:?}\n{tree:#?}");
    let last = statements(&tree).pop().expect("no statements");
    assert_eq!(
        last,
        (SyntaxKind::Instance, NEXT.trim().to_string()),
        "{src:?}\n{tree:#?}"
    );
}

#[test]
fn dotted_name_in_parameter_value_is_an_error() {
    // `x.5` lexes as `x` `.` `5`: a dotted reference is not an expression.
    assert_errors_then_instance("parameters p=x.5 q=1\n", 1);
    assert_errors_then_instance("r1 (a b) resistor r=x.5\n", 1);
    assert_errors_then_instance("r1 a b resistor r=x.5\n", 1);
}

#[test]
fn non_name_in_parameter_list_is_an_error() {
    assert_errors_then_instance("parameters a=1 , b=2\n", 1);
    assert_errors_then_instance("r1 (a b) resistor r=1k 2\n", 1);
    assert_errors_then_instance("r1 (a b) resistor r=1k)\n", 1);
    assert_errors_then_instance("opt options reltol=1e-3 ]\n", 1);
    assert_errors_then_instance("model m resistor tc1 5\n", 1);
}

#[test]
fn model_without_master_is_an_error() {
    assert_errors_then_instance("model m\n", 1);
    assert_errors_then_instance("model m 3 r=1\n", 1);
    assert_errors_then_instance("model (m) resistor\n", 1);
}

#[test]
fn non_name_in_declaration_is_an_error() {
    assert_errors_then_instance("statistics {\nvary 5 dist=gauss std=1\n}\n", 1);
    assert_errors_then_instance("include \"f.scs\" section=1\n", 1);
    assert_errors_then_instance("include \"f.scs\" section=\n", 1);
    assert_errors_then_instance("section s\nendsection 1\n", 1);
    assert_errors_then_instance("library l\nendlibrary 1\n", 1);
    // The header fails, so its block terminator is a stray statement too.
    assert_errors_then_instance("section 1\nendsection\n", 2);
    assert_errors_then_instance("library 1\nendlibrary\n", 2);
    // ... and a function body's `return` line and `}`.
    assert_errors_then_instance("real 2(real x) {\nreturn x\n}\n", 3);
    assert_errors_then_instance("real f(real 1) {\nreturn x\n}\n", 3);
}
