//! End-to-end checks of language semantics: each test runs the `carbon`
//! binary on a small program and checks what it prints or the error it reports.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Run {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run(source: &str) -> Run {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "carbon_semantics_{}_{}.cb",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_carbon")).arg(&path).output().unwrap();
    let _ = std::fs::remove_file(&path);
    Run {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn lines(r: &Run) -> Vec<&str> {
    r.stdout.lines().collect()
}

/// Top-level compound assignments, increments and `a, b := ...` echo their
/// value, so tests that use them check only the trailing `print` lines.
fn last_lines(r: &Run, n: usize) -> Vec<&str> {
    let all = lines(r);
    all[all.len().saturating_sub(n)..].to_vec()
}

fn assert_fails_with(source: &str, needles: &[&str]) {
    let r = run(source);
    assert!(!r.ok, "expected failure, got success. stdout:\n{}", r.stdout);
    for n in needles {
        assert!(r.stderr.contains(n), "stderr {:?} should contain {:?}", r.stderr, n);
    }
}

// ---------- assignment and const ----------

#[test]
fn plain_assignment_updates_variable() {
    let r = run("let x = 1;\nx = 5;\nprint(x);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["5"]);
}

#[test]
fn assignment_to_undefined_variable_is_error() {
    assert_fails_with("y = 5;\n", &["'y' is not defined"]);
}

#[test]
fn const_reassignment_is_error() {
    assert_fails_with("const c = 10;\nc = 20;\n", &["constant 'c'"]);
}

#[test]
fn const_compound_assignment_is_error() {
    assert_fails_with("const c = 10;\nc += 1;\n", &["constant 'c'"]);
}

#[test]
fn const_increment_and_decrement_are_errors() {
    assert_fails_with("const c = 10;\nc++;\n", &["constant 'c'"]);
    assert_fails_with("const c = 10;\nc--;\n", &["constant 'c'"]);
}

#[test]
fn const_redeclaration_with_let_is_error() {
    assert_fails_with("const c = 10;\nlet c = 2;\n", &["constant 'c'"]);
}

#[test]
fn const_cannot_be_redeclared_as_function_or_loop_variable() {
    assert_fails_with("const c = 1;\nfn c() int { return 2; }\n", &["constant 'c'"]);
    assert_fails_with("const c = 1;\nprint(for c in [2, 3] { c });\n", &["constant 'c'"]);
    assert_fails_with("const c = 1;\nfor c in [2, 3] { print(c); }\n", &["constant 'c'"]);
}

#[test]
fn const_can_be_read() {
    let r = run("const c = 10;\nprint(c + 1);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["11"]);
}

#[test]
fn function_param_may_shadow_a_const() {
    let r = run("const n = 1;\nfn bump(int n) int {\n  n += 1;\n  return n;\n}\nprint(bump(5));\nprint(n);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["6", "1"]);
}

#[test]
fn captured_const_cannot_be_mutated_inside_function() {
    assert_fails_with("const c = 1;\nfn f() int {\n  c++;\n  return c;\n}\nprint(f());\n", &["constant 'c'"]);
}

#[test]
fn const_inside_loop_body_is_fresh_each_iteration() {
    // The bodies end with print so the loops don't echo a value at top level.
    let r = run("let i = 0;\nfor i < 3 {\n  i++;\n  const y = i * 2;\n  print(y);\n}\nfor x in [5, 6] {\n  const d = x;\n  print(d);\n}\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["2", "4", "6", "5", "6"]);
    assert_fails_with("for x in [1] {\n  const d = x;\n  d++;\n}\n", &["constant 'd'"]);
}

#[test]
fn function_sees_consts_as_of_its_definition() {
    // This test used to expect bump to change its own copy of x (printing 2, 5).
    // Functions no longer take a snapshot of their environment: with the memory
    // model's scope chain they resolve x when called, and by then x has been
    // redeclared `const` in the same scope, so the assignment is rejected.
    assert_fails_with(
        "let x = 1;\nfn bump() int {\n  x = x + 1;\n  return x;\n}\nconst x = 5;\nprint(bump());\n",
        &["cannot assign to constant 'x'"],
    );
}

#[test]
fn let_variables_stay_mutable() {
    let r = run("let x = 1;\nx += 2;\nx++;\nprint(x);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(last_lines(&r, 1), vec!["4"]);
}

// ---------- type annotations ----------

#[test]
fn typed_param_rejects_wrong_type() {
    assert_fails_with("fn f(int x) int { return x; }\nprint(f(\"hello\"));\n", &["parameter 'x'", "int", "string"]);
}

#[test]
fn typed_declaration_rejects_wrong_type() {
    assert_fails_with("int y = \"a\";\n", &["'y'", "int", "string"]);
    assert_fails_with("let bool b = 1;\n", &["'b'", "bool"]);
    assert_fails_with("string s = true;\n", &["'s'", "string"]);
}

#[test]
fn typed_array_declaration_checks_elements() {
    let ok = run("int[] a = [1, 2, 3];\nprint(a);\n");
    assert!(ok.ok, "{}", ok.stderr);
    assert_eq!(lines(&ok), vec!["[1, 2, 3]"]);
    assert_fails_with("int[] a = [1, \"two\"];\n", &["'a'", "int[]"]);
}

#[test]
fn declared_return_type_is_checked() {
    assert_fails_with("fn h(int a) string { return a; }\nprint(h(3));\n", &["return", "string", "int"]);
}

#[test]
fn multiple_return_types_are_checked() {
    let ok = run("fn dm(int a, int b) (int, int) { return a / b, a % b; }\nq, r := dm(17, 5);\nprint(q);\nprint(r);\n");
    assert!(ok.ok, "{}", ok.stderr);
    assert_eq!(last_lines(&ok, 2), vec!["3", "2"]);
    assert_fails_with("fn bad() (int, string) { return 1, 2; }\nprint(bad());\n", &["return", "string"]);
}

#[test]
fn error_values_pass_return_and_declaration_types() {
    let r = run("fn safe_div(int a, int b) int { return b == 0 ? err(\"div by zero\") : a / b; }\nint r = safe_div(1, 0);\nprint(isErr(r));\nprint(safe_div(6, 3));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["true", "2"]);
}

#[test]
fn collection_param_types_are_checked() {
    let ok = run("fn total(ArrayList<int> xs) int { return xs.size(); }\nprint(total(ArrayList[1, 2]));\n");
    assert!(ok.ok, "{}", ok.stderr);
    assert_eq!(lines(&ok), vec!["2"]);
    assert_fails_with("fn total(ArrayList<int> xs) int { return xs.size(); }\nprint(total([1, 2]));\n", &["parameter 'xs'", "ArrayList<int>"]);
}

#[test]
fn well_typed_code_still_runs() {
    let r = run("fn add(int a, int b) int { return a + b; }\nint z = add(2, 3);\nbool t = true;\nstring s = \"hi\";\nprint(z);\nprint(t);\nprint(s);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["5", "true", "hi"]);
}

#[test]
fn untyped_code_still_runs() {
    let r = run("let x = 1;\nlet y = \"a\";\nlet f = (a) => a + 1;\nprint(f(x));\nprint(y);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["2", "a"]);
}

// ---------- argument lists ----------

#[test]
fn tuple_argument_is_not_spread_over_params() {
    assert_fails_with("fn g(int a, int b) int { return a + b; }\nprint(g((1, 2)));\n", &["expected 2 arguments, got 1"]);
}

#[test]
fn single_param_function_accepts_a_tuple() {
    let r = run("fn same((int, int) p) (int, int) { return p; }\nprint(same((7, 8)));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["(7, 8)"]);
}

#[test]
fn multiple_arguments_bind_to_params() {
    let r = run("fn g(int a, int b) int { return a - b; }\nprint(g(5, 2));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["3"]);
}

#[test]
fn wrong_argument_count_is_error() {
    assert_fails_with("fn g(int a, int b) int { return a + b; }\nprint(g(1, 2, 3));\n", &["expected 2 arguments, got 3"]);
    assert_fails_with("fn g(int a) int { return a; }\nprint(g());\n", &["expected 1 arguments, got 0"]);
}

#[test]
fn multi_param_lambda_takes_multiple_arguments() {
    let r = run("let add = (x, y) => x + y;\nprint(add(2, 3));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["5"]);
}

#[test]
fn multi_arg_builtins_still_work() {
    let r = run("print(pow(2, 3));\nprint(substring(\"hello\", 1, 3));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["8.0", "el"]);
}

// ---------- strings ----------

// Library-level check of the same rule, for `.len` and `length` directly.
#[test]
fn string_len_counts_characters() {
    use carbon_interpreter::{ast::Expr, evaluator::{Context, Evaluator}, value::Value};
    let mut eval = Evaluator::new();
    let mut ctx = Context::new();
    let s = || Expr::StringExpr("héllo".to_string());
    let len = eval.eval_expr(&mut ctx, Expr::ArrayLenExpr(Box::new(s()))).unwrap();
    assert_eq!(len, Value::Int(5));
    let length = eval
        .eval_expr(&mut ctx, Expr::ApplyExpr(Box::new(Expr::VarExpr("length".to_string())), vec![s()]))
        .unwrap();
    assert_eq!(length, Value::Int(5));
}

// ---------- lexer: non-ASCII text, names, positions ----------

#[test]
fn non_ascii_strings_lex_and_count_characters() {
    let r = run("let s = \"héllo\";\nprint(s.len);\nprint(s);\nprint(\"10 ÷ 2\");\nprint(5);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["5", "héllo", "10 ÷ 2", "5"]);
}

#[test]
fn non_ascii_in_comments_is_ignored() {
    let r = run("// café ☕\nprint(1); // naïve\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["1"]);
}

#[test]
fn builtin_constants_can_be_read_and_shadowed() {
    let r = run("print(PI > 3);\nlet E = 5;\nprint(E);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["true", "5"]);
}

#[test]
fn capitalized_names_can_be_variables_and_constants() {
    let r = run("let Total = 1;\nTotal = Total + 1;\nprint(Total);\nconst MAX = 10;\nprint(MAX);\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["2", "10"]);
    assert_fails_with("const MAX = 10;\nMAX += 5;\n", &["constant 'MAX'"]);
}

#[test]
fn class_names_still_work_with_new() {
    let r = run("class Point { x; y; }\nlet p = new Point();\nprint(typeof(p));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["object"]);
}

#[test]
fn underscore_prefixed_identifiers() {
    let r = run("let _tmp = 3;\nprint(_tmp);\nprint(match 4 { _ => \"any\" });\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["3", "any"]);
}

#[test]
fn parser_errors_report_real_line_and_column() {
    assert_fails_with("let a = 1;\nlet b = 2;\nlet c = ;\n", &["line 3, column 9"]);
    assert_fails_with("let a = 1;\n  fn (int x) {}\n", &["line 2, column 6"]);
}

#[test]
fn lexer_errors_report_real_line_and_column() {
    assert_fails_with("let a = 1;\nlet b = 2 @ 3;\n", &["'@'", "line 2, column 11"]);
    assert_fails_with("let a = 1;\nlet s = \"open\nlet c = 3;\nlet d = 4;\n", &["Unterminated string", "line 2, column 9"]);
}

#[test]
fn string_builtins_use_character_positions() {
    let r = run("let s = \"héllo\";\nprint(substring(s)(0)(2));\nprint(substring(s)(0)(length(s)));\nprint(indexOf(s)(\"l\"));\n");
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(lines(&r), vec!["hé", "héllo", "2"]);
}
