//! End-to-end tests for control flow and block parsing: each test runs a
//! Carbon program through the `carbon` binary and checks what it prints.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static NEXT_FILE: AtomicUsize = AtomicUsize::new(0);

/// Run `source` as a Carbon file and return (success, stdout, stderr).
/// Kills the program after 10s so a non-terminating loop fails the test.
fn run(source: &str) -> (bool, String, String) {
    let path = std::env::temp_dir().join(format!(
        "carbon_control_flow_{}_{}.cb",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::File::create(&path)
        .and_then(|mut f| f.write_all(source.as_bytes()))
        .expect("write temp program");

    let mut child = Command::new(env!("CARGO_BIN_EXE_carbon"))
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn carbon");

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait for carbon") {
            break Some(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let _ = std::fs::remove_file(&path);

    let mut stdout = String::new();
    let mut stderr = String::new();
    child.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    if status.is_none() {
        stderr.push_str("\n[timed out after 10s]");
    }
    (status.map_or(false, |s| s.success()), stdout, stderr)
}

fn assert_output(source: &str, expected: &str) {
    let (ok, stdout, stderr) = run(source);
    assert!(ok, "program failed.\nstdout:\n{}\nstderr:\n{}", stdout, stderr);
    assert_eq!(stdout, expected, "stderr:\n{}", stderr);
}

// --- 1. `return` exits the function from inside nested blocks -------------

#[test]
fn return_inside_for_in_exits_function() {
    assert_output(
        r#"
fn first(int unused) {
    for x in [7, 8, 9] {
        return x;
    }
    return 0;
}
print(first(1));
"#,
        "7\n",
    );
}

#[test]
fn return_inside_while_exits_function() {
    // Without return propagation this loop never terminates.
    assert_output(
        r#"
fn spin(int n) {
    for n > 0 {
        return "left loop";
    }
    return "never";
}
print(spin(1));
"#,
        "left loop\n",
    );
}

#[test]
fn return_inside_if_exits_function() {
    assert_output(
        r#"
fn classify(int n) {
    if n > 0 {
        return "positive";
    }
    return "non-positive";
}
print(classify(5));
print(classify(-1));
"#,
        "positive\nnon-positive\n",
    );
}

#[test]
fn return_inside_if_inside_loop() {
    assert_output(
        r#"
fn findFirstOver(int limit) {
    for x in [1, 5, 10, 20] {
        if x > limit {
            return x;
        }
    }
    return -1;
}
print(findFirstOver(6));
print(findFirstOver(100));
"#,
        "10\n-1\n",
    );
}

#[test]
fn statements_after_return_do_not_run() {
    assert_output(
        r#"
fn early() {
    if true {
        return 1;
    }
    for x in [1] {
        print("should not print");
    }
    return 2;
}
print(early());
"#,
        "1\n",
    );
}

#[test]
fn return_in_callee_does_not_exit_caller() {
    assert_output(
        r#"
fn inner() {
    if true { return "inner"; }
    "unreachable"
}
fn outer() {
    let v = inner();
    return v + " then outer";
}
print(outer());
"#,
        "inner then outer\n",
    );
}

#[test]
fn return_outside_function_is_an_error() {
    let (ok, _stdout, stderr) = run("return 5;\n");
    assert!(!ok);
    assert!(stderr.contains("return"), "stderr: {}", stderr);
}

// --- 2. `if` blocks are statement blocks, `else` is optional --------------

#[test]
fn if_without_else_yields_null() {
    assert_output(
        r#"
let a = if true { "ok" };
let b = if false { "ok" };
print(a);
print(b == null);
"#,
        "ok\ntrue\n",
    );
}

#[test]
fn if_block_value_is_last_expression() {
    assert_output(
        r#"
let v = if true {
    let y = 2;
    y * 3
} else {
    0
};
print(v);
"#,
        "6\n",
    );
}

#[test]
fn else_if_chain() {
    assert_output(
        r#"
fn grade(int s) {
    if s >= 90 { "A" } else if s >= 80 { "B" } else if s >= 70 { "C" } else { "F" }
}
print(grade(95));
print(grade(85));
print(grade(75));
print(grade(10));
"#,
        "A\nB\nC\nF\n",
    );
}

#[test]
fn else_if_without_final_else() {
    assert_output(
        r#"
let x = 5;
let r = if x > 10 { "big" } else if x > 1 { "medium" };
print(r);
let s = if x > 10 { "big" } else if x > 100 { "huge" };
print(s == null);
"#,
        "medium\ntrue\n",
    );
}

#[test]
fn if_statement_runs_only_taken_branch() {
    assert_output(
        r#"
if 1 > 2 {
    print("wrong");
} else {
    print("right");
}
if true {
    print("first");
    print("second");
}
print("done");
"#,
        "right\nfirst\nsecond\ndone\n",
    );
}

#[test]
fn if_still_works_as_inline_expression() {
    assert_output(
        "print(if 3 > 2 { \"yes\" } else { \"no\" });\n",
        "yes\n",
    );
}

#[test]
fn readme_style_factorial_with_guard_clause() {
    // The README's loop-based factorial, plus an early `return` in an `if`.
    // (Recursion depends on the environment rework in a separate change.)
    assert_output(
        r#"
fn factorial(int n) {
    if n < 0 {
        return -1;
    }
    let result = 1;
    let i = 1;
    for i <= n {
        result *= i;
        i++;
    }
    return result;
}
print(factorial(6));
print(factorial(-3));
"#,
        "720\n-1\n",
    );
}

// --- 3. a function body's last statement runs exactly once ----------------

#[test]
fn last_statement_runs_once() {
    assert_output(
        r#"
fn loud() {
    for i in [1] {
        print("hi");
    }
}
fn wrapper() {
    loud();
}
wrapper();
"#,
        "hi\n",
    );
}

#[test]
fn every_print_in_function_body_is_shown() {
    assert_output(
        r#"
fn greet() {
    print("a");
    print("b");
    print("c");
}
greet();
"#,
        "a\nb\nc\n",
    );
}

#[test]
fn function_value_is_last_expression() {
    assert_output(
        r#"
fn twice(int n) {
    let d = n * 2;
    d
}
print(twice(21));
"#,
        "42\n",
    );
}

// --- 4. class methods: `fn`, multiple typed params, statement bodies ------

#[test]
fn fn_methods_with_multiple_params_and_statement_bodies() {
    assert_output(
        r#"
class Calc {
    label

    fn add(int a, int b) {
        let s = a + b;
        return s;
    }

    fn sign(int n) {
        if n < 0 {
            return "neg";
        }
        "non-neg"
    }

    fn hello() {
        print("hello");
        print("world");
    }
}

let c = new Calc();
print(c.add(2, 3));
print(c.sign(-4));
print(c.sign(4));
c.hello();
"#,
        "5\nneg\nnon-neg\nhello\nworld\n",
    );
}

#[test]
fn fn_method_can_read_this() {
    assert_output(
        r#"
class Box {
    width
    fn describe(string prefix) {
        let w = this.width;
        prefix + toString(w)
    }
}
let b = new Box();
print(b.describe("width: "));
"#,
        "width: null\n",
    );
}

#[test]
fn fn_method_wrong_arg_count_is_an_error() {
    let (ok, _stdout, stderr) = run(r#"
class Calc {
    fn add(int a, int b) { a + b }
}
let c = new Calc();
print(c.add(1));
"#);
    assert!(!ok);
    assert!(stderr.to_lowercase().contains("argument"), "stderr: {}", stderr);
}

#[test]
fn legacy_method_syntax_still_works() {
    assert_output(
        r#"
class Doubler {
    double(x) { return x * 2 }
}
let d = new Doubler();
print(d.double(21));
"#,
        "42\n",
    );
}

#[test]
fn fields_without_semicolons_and_example_class_parses() {
    assert_output(
        r#"
class Calculator {
    result

    fn add(int value) {
        result = result + value;
    }

    fn reset() {
        result = 0;
    }
}
let calc = new Calculator();
print("parsed");
"#,
        "parsed\n",
    );
}

// --- review follow-ups -----------------------------------------------------

#[test]
fn let_inside_if_block_does_not_clobber_outer_variable() {
    assert_output(
        r#"
let x = 5;
if true {
    let x = 1;
    print(x);
}
print(x);
"#,
        "1\n5\n",
    );
}

#[test]
fn updates_to_outer_variables_inside_if_block_persist() {
    assert_output(
        r#"
let count = 0;
if true {
    count += 2;
    count++;
}
print(count);
"#,
        "3\n",
    );
}

#[test]
fn if_statement_ends_at_closing_brace() {
    // The next line must not be parsed as a continuation of the `if`.
    assert_output(
        r#"
let a = 5;
if a > 10 { print("big") }
-1;
if a > 1 { print("small") }
(a);
print("done");
"#,
        "small\ndone\n",
    );
}

#[test]
fn method_arity_is_checked_for_zero_and_one_params() {
    let (ok, _stdout, stderr) = run(r#"
class P {
    fn zero() { 7 }
}
let p = new P();
print(p.zero(5));
"#);
    assert!(!ok, "calling a zero-param method with an argument should fail");
    assert!(stderr.to_lowercase().contains("argument"), "stderr: {}", stderr);
}

// --- while loops -------------------------------------------------------------

#[test]
fn while_loop_runs_until_condition_is_false() {
    assert_output(
        r#"
let i = 0;
while i < 3 {
    print(i);
    i++;
}
print("end");
"#,
        "0\n1\n2\nend\n",
    );
}

#[test]
fn return_inside_while_keyword_loop() {
    assert_output(
        r#"
fn firstMultipleOf(int k) {
    let n = 1;
    while true {
        if n % k == 0 { return n; }
        n++;
    }
}
print(firstMultipleOf(7));
"#,
        "7\n",
    );
}

// --- postfix indexing and tuple access ---------------------------------------

#[test]
fn index_binds_in_let_and_call_arguments() {
    assert_output(
        r#"
let a = [10, 20, 30];
let x = a[1];
print(x);
print(toString(a[0]) + "," + toString(a[2]));
print(a[0] + a[1] * 2);
let grid = [[1, 2], [3, 4]];
print(grid[1][0]);
print("hey"[1]);
"#,
        "20\n10,30\n50\n3\ne\n",
    );
}

#[test]
fn index_out_of_bounds_is_an_error() {
    let (ok, _stdout, stderr) = run("let a = [1, 2];\nprint(a[5]);\n");
    assert!(!ok);
    assert!(stderr.to_lowercase().contains("out of bounds"), "stderr: {}", stderr);
}

#[test]
fn tuple_access_by_position() {
    assert_output(
        r#"
let p = (5, 15, "x");
print(toString(p.0) + " " + toString(p.1) + " " + p.2);
"#,
        "5 15 x\n",
    );
}

// --- print is a side effect; files don't echo statement values ---------------

#[test]
fn print_happens_when_called_not_when_returned() {
    assert_output(
        r#"
fn f(int n) {
    if n > 0 { print("pos") }
}
let r = f(1);
print("after");
print(r == null);
"#,
        "pos\nafter\ntrue\n",
    );
}

#[test]
fn file_execution_does_not_echo_statement_values() {
    assert_output(
        r#"
let x = 5;
x++;
x += 4;
x;
10;
print(x);
"#,
        "10\n",
    );
}

#[test]
fn chained_tuple_access() {
    assert_output(
        r#"
let t = ((1, 2), (3, 4));
print(t.0.1);
print(t.1.0);
print(1.5 + 2.25);
"#,
        "2\n3\n3.75\n",
    );
}

#[test]
fn non_integer_index_is_an_error() {
    for program in ["let a = [1, 2, 3];\nprint(a[1.9]);\n", "let a = [1, 2, 3];\nprint(a[true]);\n"] {
        let (ok, stdout, stderr) = run(program);
        assert!(!ok, "expected an error for {:?}, got stdout {:?}", program, stdout);
        assert!(stderr.to_lowercase().contains("index"), "stderr: {}", stderr);
    }
}

#[test]
fn update_before_shadowing_declaration_persists() {
    assert_output(
        r#"
let count = 1;
if true {
    count += 1;
    let count = 100;
    print(count);
}
print(count);
"#,
        "100\n2\n",
    );
}
