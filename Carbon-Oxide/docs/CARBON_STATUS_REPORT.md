# Carbon Language Implementation Status Report

## Overview
Carbon is a modern programming language that combines syntax from Go, JavaScript, Rust, Haskell, C#, Java, and C. This document details the current implementation status of the Rust-based interpreter (Carbon-Oxide).

**Status: experimental.** The features under "Working Features" were checked against the
interpreter. Many other features parse but are broken; see "Known Broken" below and
[Known issues](../README.md#known-issues).

## 🛠️ Implementation Architecture

**Language**: Rust
**Parser**: Hand-written recursive descent parser
**Lexer**: Hand-written tokenizer; tokens carry line/column for error messages
**Evaluator**: Tree-walking interpreter with environment-based scoping
**Build System**: Cargo (Rust's package manager)

### Core Modules
- **`src/main.rs`** - CLI interface and REPL
- **`src/lexer.rs`** - Tokenization and lexical analysis
- **`src/parser.rs`** - Syntax analysis and AST construction
- **`src/evaluator.rs`** - Expression evaluation and execution
- **`src/ast.rs`** - Abstract syntax tree definitions
- **`src/value.rs`** - Runtime value system
- **`src/error.rs`** - Error types

## ✅ Working Features

### Basic Data Types and Literals
- **Integers**: `42`, `-10`, `1000`
- **Floating point**: `3.14`, `2.718`, `-1.5`
- **Booleans**: `true`, `false`
- **Strings**: `"Hello World"`, `"Carbon is awesome"`
- **Null**: `null`
- **Arrays**: `[1, 2, 3, 4, 5]`, `["a", "b", "c"]`

### Mathematical Constants
- **PI**: `3.141592653589793`
- **E**: `2.718281828459045`
- **PHI**: `1.618033988749895` (Golden ratio)
- **AVOGADRO**: `6.02214076e23`

### Arithmetic Operations
- **Addition**: `42 + 10` → `52`
- **Subtraction**: `42 - 10` → `32`
- **Multiplication**: `42 * 2` → `84`
- **Division**: `42 / 2` → `21`
- **Modulo**: `42 % 5` → `2`
- **Exponentiation**: `2 ** 3` → `8`

### Compound Assignment Operators
- **Add assign**: `x += 5` (equivalent to `x = x + 5`)
- **Subtract assign**: `x -= 3` (equivalent to `x = x - 3`)
- **Multiply assign**: `x *= 2` (equivalent to `x = x * 2`)
- **Divide assign**: `x /= 4` (equivalent to `x = x / 4`)
- **Modulo assign**: `x %= 7` (equivalent to `x = x % 7`)

### Increment/Decrement Operators
- **Increment**: `x++` (add 1 to x)
- **Decrement**: `x--` (subtract 1 from x)

### Comparison Operations
- **Equality**: `42 == 42` → `true`
- **Inequality**: `42 != 30` → `true`
- **Greater than**: `42 > 30` → `true`
- **Less than**: `30 < 42` → `true`
- **Greater or equal**: `42 >= 42` → `true`
- **Less or equal**: `30 <= 42` → `true`

### Boolean Operations
- **Logical AND**: `true && true` → `true`
- **Logical OR**: `false || true` → `true`
- **Logical NOT**: `!true` → `false`

### Variable Declaration
- **Let/var declarations**: `let x = 42;`, `var x = 42;` (both mutable)
- **Const declarations**: `const y = 10;` (reassignment, `+=`, `++`, `--` and redeclaration are runtime errors)
- **Typed declarations**: `int x = 42;`, `let int x = 42;`, `int[] xs = [1, 2];` (checked at runtime)
- **Assignment**: `x = 5;` (the variable must already exist)

### Control Flow
- **If expressions**: `if x > y { "greater" } else { "lesser" }`
- **Nested if**: `if x > 0 { if y > 0 { "both positive" } else { "mixed" } } else { "negative" }`
- **Ternary operator**: `x > y ? "greater" : "lesser"`

### Pattern Matching (Haskell-inspired)
- **Literal patterns**: `match 42 { 42 => "found", _ => "not found" }`
- **Variable binding**: `match value { x => x * 2 }`
- **Boolean patterns**: `match flag { true => "on", false => "off" }`
- **String patterns**: `match name { "Alice" => "Hello Alice", _ => "Hello stranger" }`
- **Null patterns**: `match value { null => "empty", x => "has value" }`
- **Array destructuring**: `match [1,2,3] { [a,b,c] => a+b+c, _ => 0 }`
- **Mixed patterns**: `match [1,x,3] { [1,2,3] => "exact", [1,y,3] => y*10, _ => 0 }`
- **Wildcard patterns**: `_` matches anything

### Functions
- **Arrow functions**: `let double = x => x * 2;`
- **Multi-parameter arrow functions**: `(x, y) => x + y`, callable as `f(1, 2)` or `f(1)(2)`
- **Function application**: `double(21)` → `42`
- **Higher-order functions**: `let apply = f => x => f(x);`
- **Function declarations**: `fn add(int a, int b) int { return a + b; }`
- **Multiple return types**: `fn divmod(int a, int b) (int, int) { return a / b, a % b; }`
- **Runtime type checks**: parameter types, argument counts and declared return types

### Loops
- **For-in loops**: `for item in array { print(item); }`
- **While-style loops**: `for condition { ... }`
- **Do-while**: `do { ... } while (condition);`

### Array Operations
- **Array length**: `[1, 2, 3].len` → `3`
- **Array access**: Arrays can be used in loops and patterns

### Type System
- **Type checking**: `typeof(42)` → `"number"`
- **Type checking**: `typeof("hello")` → `"string"`
- **Type checking**: `typeof(true)` → `"boolean"`
- **Type checking**: `typeof(null)` → `"null"`
- **Type checking**: `typeof([1,2,3])` → `"array"`

### Utility Functions
- **String conversion**: `toString(42)` → `"42"`
- **String conversion**: `toString(true)` → `"true"`
- **Print function**: `print("Hello Carbon")` → outputs to console

### Go-Style Error Handling
- **Error creation**: `err("something went wrong")`
- **Error checking**: `isErr(value)` → boolean
- **Explicit error handling**: `if isErr(result) { "failed" } else { "ok" }` (as an expression)
- **Tuples for multiple returns**: `(result, error)` pattern

### Tuples
- **Tuple creation**: `(42, "hello", true)`
- **Multiple value returns**: Functions can return tuples
- **Pattern matching**: Tuples work with pattern matching

## ❌ Known Broken

- **Recursion**: a named function can't call itself
- **`if` statements and `while`**: `if c { ... }` used as a statement and the `while` keyword don't parse
- **Return inside blocks**: `return` only ends a function at the top level of its body
- **Classes**: `class`, `new` and method calls parse, but fields stay `null`, setters don't persist and inheritance doesn't carry state
- **Mutating collection methods**: `push`, `add`, `put`, `enqueue`, ... don't update the variable
- **Pointers**: `*p = v` doesn't modify the original variable
- **Generics**: `fn id(T x) T` doesn't parse
- **Examples**: 9 of the 10 programs in `examples/` stop with a lexer or parser error

## 🚧 Not Implemented

- **Block-bodied arrow functions**: `x => { let y = x * 2; y + 1; }`
- **For loops with ranges**: `for i in 0..10 { ... }` (use `for i in range(0)(10)`)
- **Break and continue**
- **Or patterns**: `match x { 1 | 2 | 3 => "small", _ => "other" }`
- **Rest patterns**: `[head, ...rest]`
- **Index syntax**: `arr[0]`

## 🎯 Language Design Philosophy

Carbon successfully combines the best features from multiple programming languages:

### From Go
- ✅ Clean `if` syntax without parentheses: `if condition { ... } else { ... }`
- ✅ For-in loops: `for item in array { ... }`
- ✅ Function syntax: `fn name(type param) returnType { ... }`
- ✅ Multiple return values: `q, r := divmod(17, 5);`

### From JavaScript
- ✅ Dynamic typing, with optional type annotations checked at runtime
- ✅ Arrow functions: `x => x + 1`
- ✅ Ternary operator: `condition ? true : false`
- ✅ Let/const declarations: `let x = 42;`

### From Rust
- ✅ Pattern matching syntax: `match value { pattern => result }`
- ✅ Memory-safe implementation (thanks to Rust)
- ✅ Pattern guards and ranges: `x if x > 10 => ...`, `1..9 => ...`

### From Haskell
- ✅ Pattern matching semantics: destructuring, variable binding
- ✅ Functional programming: higher-order functions
- ✅ Mathematical constants and operations

### From C/Java
- ✅ Familiar operators: `+`, `-`, `*`, `/`, `%`, `**`
- ✅ Comparison operators: `==`, `!=`, `>`, `<`, `>=`, `<=`
- ✅ Boolean operators: `&&`, `||`, `!`
- ❌ Object-oriented programming (parses, but objects don't keep state)

## 🧪 Testing and Examples

### Tests
`cargo test` runs the unit tests (lexer, AST, values, errors, evaluator) and
`tests/test_semantics.rs`, which runs the `carbon` binary on small programs and checks
their output and errors (assignment, `const`, type annotations, argument lists, string
length). Coverage is partial. 2 tests in `tests/test_automatic_methods.rs` fail
(class setters and `init`).

### Examples
`examples/01_basics.cb` through `examples/10_comprehensive_demo.cb`. Only
`01_basics.cb` currently runs to completion.

## 🔧 Build and Usage

### Building Carbon
```bash
# Build the interpreter
cargo build

# Build optimized version
cargo build --release

# Run with Cargo
cargo run

# Run a Carbon file
cargo run examples/01_basics.cb
```

### REPL Usage
```bash
# Start interactive REPL
cargo run

# Try some Carbon code
> let x = 42;
> x + 1;
43
> match x { 42 => "answer", _ => "other" };
answer
```

## 🏆 Current Status Summary

Carbon-Oxide is an **experimental interpreter**. These work:

✅ **Basic language features** - variables, `const`, operators, loops, if expressions
✅ **Functions** - declarations with runtime-checked types, lambdas, currying, multiple returns
✅ **Pattern matching** - literals, variables, arrays, tuples, guards, ranges
✅ **Functional programming** - higher-order builtins (`map`, `filter`, `fold`, `compose`, ...)
✅ **Go-style error handling** - explicit error values and checking
✅ **Interactive REPL**

Recursion, `if` statements, classes, mutating collection methods and most of the
example programs are broken; see "Known Broken" above.

**Next Priority**: recursion and statement-level control flow, then classes and
collection mutation.
