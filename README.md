# Carbon & Carbon-Oxide Programming Language

Carbon is a modern programming language that amalgamates syntax from Go, JavaScript, Rust, Haskell, C#, Java, and C. It features clean, expressive syntax with powerful functional programming capabilities including Haskell-inspired pattern matching and Go-style error handling.

This repository contains **two implementations** of the Carbon language:
- **Carbon** - The original implementation written in Haskell
- **Carbon-Oxide (Rust)** - A modern reimplementation written in Rust

## 📖 Project Origins

This started as a fork of British, an impractical programming language made for my programming languages course. Carbon was made with the goal of making British a language I would actually want to use by adding some of my favorite syntax elements from other languages such as Haskell, Rust, Go, Java, C#, C, Javascript, and some new ideas. Oxide is a refactor of Carbon in Rust with additional features. The goal of Oxide will be an efficient versatile language that will be fun to work with. At this current point I am not sure how far I want to go with this, but for now it is a fun summer project.

## 🚀 Quick Start

### Carbon
```bash
cd Carbon
make
bin/carbon
```

### Oxide (Rust)
```bash
cd Carbon-Oxide
cargo build
cargo run
```

The two implementations share most of the language but not every detail. The samples
below use the **Carbon-Oxide** syntax and were run against the Rust interpreter. The
Haskell parser writes return types with an arrow (`fn add(int a, int b) => int { ... }`).

```carbon
// Go-style for loops (no parentheses)
let numbers = [1, 2, 3];
for num in numbers { print(num * 2); }      // 2, 4, 6

let i = 0;
for i < 3 { print(i); i = i + 1; }          // 0, 1, 2

// Function declarations: type before each parameter name, return type after the list
fn add(int a, int b) int { return a + b; }
print(add(5, 3));                           // 8

// Pattern matching with guards and ranges
let r = match 25 {
    x if x > 50 => "large",
    18..30 => "young adult",
    _ => "other"
};
print(r);                                   // young adult
```

## Language Features

Carbon borrows from several languages:

- **JavaScript**: `let`/`const` declarations, arrow functions (`x => x + 1`, `(a, b) => a + b`)
- **Go**: `for` loops without parentheses (`for x in xs { }`, `for cond { }`), multiple return values, explicit error values
- **Rust**: `match` with guards and ranges
- **Haskell**: destructuring patterns, curried higher-order functions
- **C/Java**: familiar operators, including bitwise operators

### Example Code (Carbon-Oxide)

```carbon
// Variables
let x = 42;
const limit = 10;          // reassigning limit is a runtime error
int y = 100;               // typed declaration, checked at runtime
string greeting = "Hello Carbon";

// Loops
let numbers = [1, 2, 3];
for num in numbers {
    print(num * num);
}
let counter = 0;
for counter < 3 {
    print(counter);
    counter = counter + 1;
}

// Functions: fn name(type param, ...) returnType { ... }
fn add(int a, int b) int {
    return a + b;
}
print(add(5, 3));          // 8
// add("5", 3) fails: Type error: parameter 'a' expects int but got string

// Multiple return values: (type1, type2)
fn divmod(int a, int b) (int, int) {
    return a / b, a % b;
}
q, r := divmod(17, 5);     // q = 3, r = 2

// Pattern matching
fn describe(int n) string {
    return match n {
        0 => "zero",
        k if k < 0 => "negative",
        1..9 => "single digit",
        _ => "large"
    };
}
print(describe(7));        // single digit

// Go-style errors: err(...) may be returned from any typed function
fn safe_divide(int a, int b) int {
    return b == 0 ? err("division by zero") : a / b;
}
print(isErr(safe_divide(10, 0)));   // true

// Lambdas and higher-order functions
let double = n => n * 2;
print(map(double)(numbers));        // [2, 4, 6]
let mul = (a, b) => a * b;
print(mul(3, 4));                   // 12
```

## Implementation Status

### Carbon (Haskell) - Status: ⚠️ Partially working
Located in `Carbon/`. See `Carbon/README.md`; this README does not track it in detail.

- For-in loops, function declarations with return types, pattern matching, classes
- ⚠️ While-style for loops: `for condition { }` (parser conflicts being resolved)

### Carbon-Oxide (Rust) - Status: ⚠️ Experimental
Located in `Carbon-Oxide/`. The core language works; several features are broken or
incomplete. See [Carbon-Oxide/README.md](Carbon-Oxide/README.md#known-issues) for the full list.

**Working:**
- ✅ For-in and while-style `for` loops
- ✅ Function declarations with typed parameters and return types (checked at runtime)
- ✅ `const` bindings (reassignment, `+=`, `++` and `--` are runtime errors)
- ✅ Pattern matching: literals, variables, arrays, tuples, guards, ranges
- ✅ Lambdas, currying and higher-order builtins (`map`, `filter`, `fold`, ...)
- ✅ Go-style errors with `err()` / `isErr()`, multiple return values

**Known broken (as of this writing):**
- ❌ Recursive named functions (`factorial` can't see itself)
- ❌ `if` blocks as statements (`if c { return 1; }`) and the `while` keyword; use `for cond { }` and `if ... else` expressions
- ❌ Class objects: fields stay `null`, setters don't persist, inheritance is incomplete
- ❌ Collection methods that mutate (`push`, `add`, `put`) don't update the variable; `Stack.push` and `Map.get` hit the ArrayList methods
- ❌ 9 of the 10 programs in `Carbon-Oxide/examples/` stop with a lexer or parser error

**Tests:** `cargo test` runs the unit tests and end-to-end tests in `Carbon-Oxide/tests/`.
Coverage is partial, and 2 class-related tests in `test_automatic_methods.rs` currently fail.

## Implementation Comparison

| Feature | Carbon (Haskell) | Carbon-Oxide (Rust) |
|---------|--------|-------|
| **For-in loops** | ✅ Working | ✅ Working |
| **While-style for loops** | ⚠️ In progress | ✅ Working |
| **Function return types** | ✅ Parsed (`=> type`) | ✅ Checked at runtime |
| **Pattern matching** | ✅ Working | ✅ Working |
| **Classes** | ✅ Working | ❌ Broken (see above) |
| **Memory model** | Garbage collected | Rust ownership; values are copied, no shared references |

### Carbon - Original Implementation

**Architecture:**
- `Lexer.x` - Alex-based lexical analyzer
- `Parser.y` - Happy-based parser generator with enhanced grammar
- `Evaluator.hs` - Pure functional evaluation engine with pattern matching
- `Main.hs` - REPL and file execution

**Recent Enhancements:**
- Enhanced for loop grammar supporting both patterns
- Function return type annotations in AST
- Advanced pattern matching infrastructure
- Class and method support

**Building:**
```bash
cd Carbon
make            # Build interpreter
make clean      # Clean build artifacts
make install    # Build and install to bin/
bin/carbon examples/for_loops.cb  # Test enhanced loops
```

### Oxide (Rust) - Modern Reimplementation

**Architecture:**
- `lexer.rs` - Hand-written lexer with enhanced token support
- `parser.rs` - Recursive descent parser with lookahead for loop disambiguation
- `evaluator.rs` - Environment-based evaluator with advanced pattern matching
- `error.rs` - Error types with colored output
- `value.rs` - Enhanced value type system
- `ast.rs` - Extended AST with new language constructs

**Recent Enhancements:**
- For loop parsing with `peek_for_in()` lookahead
- Pattern matching with guards and ranges
- Runtime checks for typed parameters, declarations and return types
- `const` enforcement and real argument lists for calls

**Building:**
```bash
cd Carbon-Oxide
cargo build --release  # Optimized build
cargo run           # Run REPL
cargo run examples/01_basics.cb      # Run a Carbon file
cargo test          # Run the test suite
```

## Example Files

- `Carbon/examples/` (Haskell): `demo.cb`, `pattern_matching.cb`, `error_handling.cb`,
  `if_expressions.cb`, `for_loops.cb`, `test_oop.cb` and others.
- `Carbon-Oxide/examples/` (Rust): `01_basics.cb` through `10_comprehensive_demo.cb`.
  Only `01_basics.cb` currently runs to completion; the others use syntax the Rust
  parser doesn't accept yet (see Carbon-Oxide's known issues).

## Usage

### Interactive REPL

Both implementations provide an enhanced interactive REPL:

```bash
# Haskell version
cd Carbon && bin/carbon

# Rust version
cd Carbon-Oxide && cargo run
```

### Running Carbon Files

```bash
# Haskell version
cd Carbon && bin/carbon examples/demo.cb

# Rust version
cd Carbon-Oxide && cargo run examples/01_basics.cb
```

## Development Status

### ✅ Recently Implemented
- **Enhanced For Loops**: Go-style syntax without parentheses
- **Function Return Types**: Type annotations on parameters and returns (checked at runtime in Carbon-Oxide)
- **Advanced Pattern Matching**: Guards, ranges, tuples
- **Class System**: Object-oriented programming features (Haskell; broken in Carbon-Oxide)
- **Enhanced Error Handling**: Better error messages and handling

### 🚧 In Development
- **Haskell parser optimization**: Resolving while-loop conflicts
- **Module system**: Import/export functionality
- **Standard library expansion**: More built-in functions
- **Type inference**: Automatic type deduction

### 🎯 Future Goals
- **Static type checking**: Compile-time type verification
- **Compile-time optimizations**: Performance improvements
- **Package management**: Dependency management system
- **IDE integration**: Language server protocol support
- **WebAssembly compilation target**: Browser execution support

## Language Philosophy

Carbon aims to be:
- **Familiar**: Syntax elements from popular languages, enhanced with modern features
- **Safe**: Memory safety and explicit error handling
- **Expressive**: Powerful pattern matching and functional features
- **Practical**: Real-world applicability
- **Modern**: Contemporary language design principles with advanced type systems
- **Clean**: Go-style syntax without unnecessary parentheses or ceremony
