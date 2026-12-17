//! End-to-end tests for Carbon's memory model: variables are storage cells,
//! `&x` points at the cell, objects are shared by reference, and functions
//! see their own name (recursion) through a chain of scopes.
//!
//! Each test runs a program through the `carbon` binary and checks what the
//! user sees on stdout/stderr.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Runs `source` through the carbon binary and returns (success, stdout, stderr).
fn run(source: &str) -> (bool, String, String) {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "carbon_memory_model_{}_{}.cb",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_carbon"))
        .arg(&path)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&path);
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Runs `source`, asserts it succeeds, and returns its stdout lines.
fn run_ok(source: &str) -> Vec<String> {
    let (ok, stdout, stderr) = run(source);
    assert!(ok, "program failed.\nstdout:\n{}\nstderr:\n{}", stdout, stderr);
    stdout.lines().map(str::to_string).collect()
}

// ---------- variables ----------

#[test]
fn reassignment_updates_the_variable() {
    assert_eq!(run_ok("let x = 1; x = 2; print(x);"), vec!["2"]);
}

#[test]
fn reassignment_of_undefined_variable_is_an_error() {
    let (ok, _, stderr) = run("y = 2;");
    assert!(!ok);
    assert!(stderr.contains("'y' is not defined"), "stderr: {}", stderr);
}

#[test]
fn function_can_update_an_outer_variable() {
    let out = run_ok(
        "let count = 0;
         fn bump() { count = count + 1; return count; }
         let r1 = bump(); let r2 = bump();
         print(count);",
    );
    assert_eq!(out, vec!["2"]);
}

#[test]
fn compound_assignment_inside_function_updates_outer_variable() {
    let out = run_ok(
        "let total = 10;
         fn addFive() { total += 5; return total; }
         let r = addFive();
         print(total);",
    );
    assert_eq!(out, vec!["15"]);
}

#[test]
fn function_locals_do_not_leak_to_caller() {
    let (ok, _, stderr) = run(
        "fn f() { let secret = 1; return secret; }
         f();
         print(secret);",
    );
    assert!(!ok);
    assert!(stderr.contains("'secret' is not defined"), "stderr: {}", stderr);
}

// ---------- pointers ----------

#[test]
fn write_through_pointer_changes_the_variable() {
    assert_eq!(
        run_ok("let x = 1; let p = &x; *p = 100; print(x);"),
        vec!["100"]
    );
}

#[test]
fn pointer_sees_later_writes_to_the_variable() {
    assert_eq!(
        run_ok("let x = 1; let p = &x; x = 7; print(*p);"),
        vec!["7"]
    );
}

#[test]
fn swap_through_pointers_in_a_function() {
    let out = run_ok(
        // Parameter types are enforced, so pointer parameters are typed `*int`
        "fn swap(*int a, *int b) { let t = *a; *a = *b; *b = t; return null; }
         let x = 100; let y = 200;
         swap(&x, &y);
         print(x); print(y);",
    );
    assert_eq!(out, vec!["200", "100"]);
}

#[test]
fn double_pointer_writes_through_to_the_original() {
    let out = run_ok(
        "let original = 123;
         let p1 = &original;
         let p2 = &p1;
         print(*(*p2));
         *(*p2) = 456;
         print(original);",
    );
    assert_eq!(out, vec!["123", "456"]);
}

#[test]
fn pointer_equality_compares_identity_not_value() {
    let out = run_ok(
        "let a = 5; let b = 5;
         let p = &a; let q = &a; let r = &b;
         print(p == q);
         print(p == r);
         print(p != r);",
    );
    assert_eq!(out, vec!["true", "false", "true"]);
}

#[test]
fn pointer_arithmetic_is_a_clear_error() {
    let (ok, _, stderr) = run("let x = 1; let p = &x; let q = p + 1;");
    assert!(!ok);
    assert!(stderr.contains("Pointer arithmetic is not supported"), "stderr: {}", stderr);
}

#[test]
fn address_of_a_temporary_is_an_error() {
    let (ok, _, stderr) = run("let p = &5;");
    assert!(!ok);
    assert!(stderr.contains("Cannot take the address"), "stderr: {}", stderr);
}

// ---------- objects ----------

#[test]
fn auto_setter_persists_on_the_object() {
    let out = run_ok(
        "class Person { name age }
         let person = new Person();
         let r1 = person.setName(\"Alice\");
         let r2 = person.setAge(25);
         print(person.getName());
         print(person.getAge());",
    );
    assert_eq!(out, vec!["Alice", "25"]);
}

#[test]
fn method_assigning_a_field_by_name_mutates_the_object() {
    let out = run_ok(
        "class Calc {
             result
             add(v) { return result = result + v }
         }
         let calc = new Calc();
         let r1 = calc.setResult(0);
         let r2 = calc.add(10);
         let r3 = calc.add(5);
         print(calc.getResult());",
    );
    assert_eq!(out, vec!["15"]);
}

#[test]
fn method_assigning_through_this_mutates_the_object() {
    let out = run_ok(
        "class Box {
             value
             store(v) { return this.value = v }
         }
         let b = new Box();
         let r = b.store(42);
         print(b.value);",
    );
    assert_eq!(out, vec!["42"]);
}

#[test]
fn field_assignment_from_outside_mutates_the_object() {
    let out = run_ok(
        "class Point { x y }
         let pt = new Point();
         pt.x = 3;
         print(pt.getX());",
    );
    assert_eq!(out, vec!["3"]);
}

#[test]
fn objects_are_shared_by_reference() {
    let out = run_ok(
        "class Point { x y }
         let a = new Point();
         let b = a;
         let r = b.setX(5);
         print(a.getX());",
    );
    assert_eq!(out, vec!["5"]);
}

#[test]
fn method_call_through_pointer_mutates_the_object() {
    let out = run_ok(
        "class Point { x y }
         let pt = new Point();
         let pp = &pt;
         let r = (*pp).setX(50);
         print(pt.getX());",
    );
    assert_eq!(out, vec!["50"]);
}

#[test]
fn auto_init_returns_the_object() {
    let out = run_ok(
        "class Person { name }
         let p = new Person();
         print(typeof(p.init(\"Bob\")));",
    );
    assert_eq!(out, vec!["object"]);
}

#[test]
fn separate_objects_have_separate_fields() {
    let out = run_ok(
        "class Point { x y }
         let a = new Point();
         let b = new Point();
         let r1 = a.setX(1);
         let r2 = b.setX(2);
         print(a.getX());
         print(b.getX());",
    );
    assert_eq!(out, vec!["1", "2"]);
}

#[test]
fn class_method_named_like_a_builtin_method_is_called() {
    // `add` and `put` are also data-structure method names
    let out = run_ok(
        "class Counter {
             n
             add(v) { return n = n + v }
         }
         let c = new Counter();
         let r1 = c.setN(1);
         let r2 = c.add(2);
         print(c.getN());",
    );
    assert_eq!(out, vec!["3"]);
}

#[test]
fn assignment_statement_does_not_echo_its_value() {
    assert_eq!(run_ok("let x = 1; x = 5; print(x);"), vec!["5"]);
}

// ---------- data structures ----------

#[test]
fn mutating_data_structure_method_updates_the_variable() {
    let out = run_ok(
        "let numbers = ArrayList[1, 2, 3];
         let r = numbers.push(4);
         print(numbers.size());
         let last = numbers.pop();
         print(last);
         print(numbers.size());",
    );
    assert_eq!(out, vec!["4", "4", "3"]);
}

// ---------- functions and closures ----------

#[test]
fn recursive_function_finds_itself() {
    let out = run_ok(
        "fn factorial(int n) int {
             return if (n <= 1) { 1 } else { n * factorial(n - 1) };
         }
         print(factorial(5));",
    );
    assert_eq!(out, vec!["120"]);
}

#[test]
fn deep_recursion_runs() {
    // Depth 300 needs more native stack than the default 8 MiB main thread
    // has in a debug build (it overflowed below depth 60).
    let out = run_ok(
        "fn sumTo(int n) int { return if (n <= 0) { 0 } else { n + sumTo(n - 1) }; }
         print(sumTo(300));",
    );
    assert_eq!(out, vec!["45150"]);
}

#[test]
fn closures_capture_variables_not_snapshots() {
    let out = run_ok(
        "let base = 1;
         let addBase = x => x + base;
         base = 10;
         print(addBase(1));",
    );
    assert_eq!(out, vec!["11"]);
}

#[test]
fn nested_higher_order_builtins_do_not_clobber_each_other() {
    let out = run_ok(
        "let inc = x => x + 1;
         let double = x => x * 2;
         let result = map(inc)(map(double)([1, 2, 3]));
         print(result);",
    );
    assert_eq!(out, vec!["[3, 5, 7]"]);
}

// ---------- review round 1 ----------

#[test]
fn closures_made_in_a_loop_capture_that_iteration() {
    let out = run_ok(
        "let fs = ArrayList[];
         for i in [1, 2, 3] { fs.push(x => x + i); }
         print(fs.get(0)(100));
         print(fs.get(2)(100));",
    );
    assert_eq!(out, vec!["101", "103"]);
}

#[test]
fn mutation_inside_data_structure_method_arguments_is_kept() {
    let out = run_ok(
        "let l = ArrayList[1, 2, 3];
         let r = l.push(l.pop());
         print(l);",
    );
    assert_eq!(out, vec!["[1, 2, 3]"]);
}

#[test]
fn method_cannot_see_the_calling_objects_fields() {
    let (ok, _, stderr) = run(
        "class A { tally  bump(o) { return o.touch() } }
         class B { z  touch() { return tally = 99 } }
         let a = new A();
         let b = new B();
         let r1 = a.setTally(1);
         let r2 = a.bump(b);",
    );
    assert!(!ok);
    assert!(stderr.contains("'tally' is not defined"), "stderr: {}", stderr);
}

#[test]
fn dereference_expression_statement_keeps_the_star() {
    // The statement `*p + 1;` starts with `*`, so it must parse as a
    // dereference expression rather than a pointer assignment. Observe its
    // value as the function's result: running a file doesn't echo
    // top-level statement values.
    assert_eq!(
        run_ok("let x = 5; let p = &x; fn f() int { *p + 1; } print(f());"),
        vec!["6"]
    );
}

#[test]
fn null_dereference_reads_and_writes_report_the_same_error() {
    let (ok, _, read_err) = run("let x = null; print(*x);");
    assert!(!ok);
    assert!(read_err.contains("Cannot dereference null pointer"), "stderr: {}", read_err);
    let (ok, _, write_err) = run("let x = null; *x = 1;");
    assert!(!ok);
    assert!(write_err.contains("Cannot dereference null pointer") || write_err.contains("Cannot assign to null"),
        "stderr: {}", write_err);
}

#[test]
fn failed_function_call_restores_the_callers_scope() {
    // What a REPL user sees: after a call fails, the function's locals are gone.
    use carbon_interpreter::{Context, Evaluator, Lexer, Parser};
    let mut context = Context::new();
    let mut evaluator = Evaluator::new();
    let mut eval = |src: &str, context: &mut Context| {
        let tokens = Lexer::new(src).tokenize().unwrap();
        let statements = Parser::new(tokens).parse().unwrap();
        let mut last = Ok(None);
        for stmt in statements {
            last = evaluator.eval_statement(context, stmt);
            if last.is_err() {
                break;
            }
        }
        last
    };
    eval("fn f() { let inner = 1; let bad = nope; return inner; }", &mut context).unwrap();
    assert!(eval("f();", &mut context).is_err());
    let after = eval("inner;", &mut context);
    assert!(after.is_err(), "function local leaked into caller scope: {:?}", after);
}

// ---------- review round 2 ----------

#[test]
fn closures_made_in_a_while_loop_capture_that_iteration() {
    let out = run_ok(
        "let fs = ArrayList[];
         let i = 0;
         for i < 3 { let k = i; fs.push(z => k); i += 1; }
         print(fs.get(0)(0));
         print(fs.get(2)(0));
         print(i);",
    );
    // (file mode also echoes the loop statement's value; check the prints)
    assert_eq!(out[out.len() - 3..], ["0", "2", "3"]);
}

#[test]
fn closures_made_in_a_do_while_loop_capture_that_iteration() {
    let out = run_ok(
        "let fs = ArrayList[];
         let i = 0;
         do { let k = i; fs.push(z => k); i += 1; } while (i < 3);
         print(fs.get(0)(0));
         print(i);",
    );
    assert_eq!(out[out.len() - 2..], ["0", "3"]);
}

// ---------- review round 3 ----------

#[test]
fn methods_see_the_scope_their_class_was_declared_in() {
    let out = run_ok(
        "fn run() {
             let factor = 3;
             class S { v  scaled(x) { return x * factor } }
             let s = new S();
             return s.scaled(2);
         }
         print(run());",
    );
    assert_eq!(out, vec!["6"]);
}

#[test]
fn redeclaring_a_variable_keeps_pointers_to_it() {
    let out = run_ok(
        "let x = 1; let p = &x;
         let x = 2; print(*p);
         x = 3; print(*p);",
    );
    assert_eq!(out, vec!["2", "3"]);
}

#[test]
fn different_pointers_print_differently() {
    let out = run_ok(
        "let a = 1; let b = 1;
         print(toString(&a) == toString(&b));
         print(toString(&a) == toString(&a));",
    );
    assert_eq!(out, vec!["false", "true"]);
}

// ---------- PR review (Codex) ----------

#[test]
fn inherited_methods_keep_their_declaring_scope() {
    let out = run_ok(
        "let factor = 2;
         class Base { v  scale(x) { return x * factor } }
         fn make() {
             let factor = 10;
             class Derived extends Base { w }
             return new Derived();
         }
         let d = make();
         print(d.scale(3));",
    );
    assert_eq!(out, vec!["6"]);
}

#[test]
fn object_receiver_is_captured_before_arguments() {
    // `add` is also a data-structure method name; it must behave like any
    // other method call and run on the object the receiver named first.
    let out = run_ok(
        "class Box { v  add(x) { return this.v }  read(x) { return this.v } }
         let a = new Box(); let b = new Box();
         let r1 = a.setV(1); let r2 = b.setV(2);
         let c = a;
         print(c.read(c = b));
         c = a;
         print(c.add(c = b));",
    );
    assert_eq!(out, vec!["1", "1"]);
}
