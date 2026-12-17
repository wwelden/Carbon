//! End-to-end checks of language semantics: each test runs the `carbon`
//! binary on a small program and checks what it prints or the error it reports.

use assert_cmd::Command;
use std::io::Write;

struct Run {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run(source: &str) -> Run {
    let mut file = tempfile::Builder::new().suffix(".cb").tempfile().unwrap();
    file.write_all(source.as_bytes()).unwrap();
    let out = Command::cargo_bin("carbon").unwrap().arg(file.path()).output().unwrap();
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

// The lexer can't read non-ASCII source text yet, so these build the string
// through the library API instead of a .cb program.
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
