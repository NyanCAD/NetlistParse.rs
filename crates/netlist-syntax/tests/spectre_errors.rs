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

/// `src` parses without error into one top-level statement of `kind`.
fn assert_clean_statement(src: &str, kind: SyntaxKind) {
    let tree = parse(src);
    assert_eq!(error_count(&tree), 0, "{src:?}\n{tree:#?}");
    let stmts = statements(&tree);
    assert_eq!(stmts.len(), 1, "{src:?}\n{tree:#?}");
    assert_eq!(stmts[0].0, kind, "{src:?}\n{tree:#?}");
    assert!(
        tree.descendants()
            .all(|n| n.kind() != SyntaxKind::Incomplete),
        "{src:?}\n{tree:#?}"
    );
}

#[test]
fn statement_in_brace_body_ends_at_closing_brace() {
    use SyntaxKind::{AlterGroup, ConditionalBlock, Model, Statistics};
    // The one-line form of the Spectre manual.
    assert_clean_statement("ag altergroup { R1 1 0 Resistor R=5k }\n", AlterGroup);
    assert_clean_statement("ag altergroup { parameters a=1 }\n", AlterGroup);
    assert_clean_statement("if (c) { r1 (a b) resistor r=1 }\n", ConditionalBlock);
    assert_clean_statement(
        "if (c) { r1 (a b) resistor r=1 } else { r1 (a b) resistor r=2 }\n",
        ConditionalBlock,
    );
    assert_clean_statement(
        "if (c) { parameters a=1 } else if (d) { parameters a=2 } else { parameters a=3 }\n",
        ConditionalBlock,
    );
    assert_clean_statement(
        "if (c) {\nr1 (a b) resistor r=1 } else { r2 a b resistor }\n",
        ConditionalBlock,
    );
    assert_clean_statement("if (c) { save a b:i }\n", ConditionalBlock);
    assert_clean_statement("if (c) { ic a=1 }\n", ConditionalBlock);
    assert_clean_statement("if (c) { nodeset a=1 }\n", ConditionalBlock);
    assert_clean_statement("if (c) { global gnd }\n", ConditionalBlock);
    assert_clean_statement(
        "if (c) { include \"x.scs\" section=tt }\n",
        ConditionalBlock,
    );
    assert_clean_statement("if (c) { model m resistor r=1 }\n", ConditionalBlock);
    assert_clean_statement("if (c) { tr tran stop=1u }\n", ConditionalBlock);
    assert_clean_statement("if (c) { o1 options reltol=1e-3 }\n", ConditionalBlock);
    assert_clean_statement(
        "if (c) { if (d) { r1 (a b) resistor r=1 } }\n",
        ConditionalBlock,
    );
    assert_clean_statement("if (c) { model x m { 1: a=1 } }\n", ConditionalBlock);
    assert_clean_statement("model x m { 1: a=1 2: a=2 }\n", Model);
    assert_clean_statement("statistics { vary x dist=gauss std=1 }\n", Statistics);
    assert_clean_statement(
        "statistics { process { vary x dist=gauss std=1 } }\n",
        Statistics,
    );
}

#[test]
fn error_at_end_of_file_is_reported() {
    // Nothing is left to mark at EOF, so the error is a zero-width token.
    for src in [
        "parameters a=",
        "r1 (a b) resistor r=",
        "subckt s (a b)\nr1 (a b) resistor r=1k\n",
        "library l\nsection s\n",
        "statistics {\nvary x dist=gauss std=1\n",
    ] {
        let tree = parse(src);
        assert_eq!(error_count(&tree), 1, "{src:?}\n{tree:#?}");
    }
}

#[test]
fn error_at_closing_brace_is_reported() {
    // The `}` itself is the offending token but belongs to the body, so the
    // error is a zero-width token before it.
    assert_errors_then_instance("if (c) {\nr1 (a b) resistor r= }\n", 1);
    assert_errors_then_instance("ag altergroup {\nparameters a= }\n", 1);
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
