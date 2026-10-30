//! Inner doc comment
/// Outer doc comment
fn main() {
    // Line comment
    let s = "// not a comment";
    let r = r#"/* raw string */"#;
    /* Block
       comment */
    println!("{s} {r}"); // end of line
}
