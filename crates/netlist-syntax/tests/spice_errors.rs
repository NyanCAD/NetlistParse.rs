//! SPICE error reporting: a malformed statement must produce an `Error` token
//! (what consumers count as a parse error). A CST dump alone cannot catch a
//! silent drop: skipped text is trivia and does not appear in it, and a
//! production cut short at end of file leaves only an `Incomplete` node.

use netlist_syntax::{Dialect, SyntaxKind, SyntaxNode};

fn error_count(tree: &SyntaxNode) -> usize {
    tree.descendants_with_tokens()
        .filter(|e| e.kind() == SyntaxKind::Error)
        .count()
}

/// `src` parses losslessly with exactly one `Error` in both SPICE dialects.
fn assert_one_error(src: &str) {
    for dialect in [Dialect::Ngspice, Dialect::Hspice] {
        let tree = netlist_syntax::parse_spice_dialect(src, dialect);
        assert_eq!(tree.text().to_string(), src, "lossless round-trip failed");
        assert_eq!(error_count(&tree), 1, "{dialect:?} {src:?}\n{tree:#?}");
    }
}

#[test]
fn unterminated_block_at_end_of_file_is_reported() {
    // The block runs to EOF without its closing card: nothing is left to
    // mark, so the error is a zero-width token.
    assert_one_error("* t\n.subckt s a b\nR1 a b 1k\n");
    assert_one_error("* t\n.subckt s a b\nR1 a b 1k");
    assert_one_error("* t\n.lib l\nR1 a b 1k\n");
    assert_one_error("* t\n.lib l\n.param a=1\n");
    assert_one_error("* t\n.if (a)\nR1 a b 1k\n");
}

#[test]
fn statement_cut_short_at_end_of_file_is_reported() {
    // No trailing newline: the statement ends at EOF mid-production.
    assert_one_error("* t\n.param a=");
    assert_one_error("* t\n.subckt s a b params: x=");
    assert_one_error("* t\n.func f(x)=");
    assert_one_error("* t\n.model");
    assert_one_error("* t\n.model m");
    assert_one_error("* t\n.include");
    assert_one_error("* t\n.ic v(a)=");
    assert_one_error("* t\nR1");
    assert_one_error("* t\nR1 a b");
    assert_one_error("* t\nR1 a b r=");
    assert_one_error("* t\nR1 a b {1+");
    assert_one_error("* t\nR1 a b 'a+");
}

#[test]
fn same_statement_before_a_newline_is_reported() {
    // The newline-terminated forms already reported an error: EOF must
    // match them, not be the one silent case.
    assert_one_error("* t\n.param a=\n");
    assert_one_error("* t\nR1 a b\n");
}

#[test]
fn spice_region_of_a_spectre_file_reports_end_of_file() {
    // `simulator lang=spice` hands the rest of the file to the SPICE parser.
    for src in [
        "simulator lang=spice\n.subckt s a b\nR1 a b 1k\n",
        "simulator lang=spice\n.param a=",
        "simulator lang=spice\n.lib l\nR1 a b 1k\n",
    ] {
        let tree = netlist_syntax::parse_spectre(src);
        assert_eq!(tree.text().to_string(), src, "lossless round-trip failed");
        assert_eq!(error_count(&tree), 1, "{src:?}\n{tree:#?}");
    }
}
