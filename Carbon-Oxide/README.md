# Carbon-Oxide Programming Language
(an extension of Carbon, implemented in Rust)

Carbon-Oxide is an experimental language that mixes syntax from Go, JavaScript, Rust,
Haskell, C#, Java and C: Go-style loops and multiple returns, JavaScript-style
lambdas, Rust-style `match`, Haskell-style currying and destructuring.

**Status: experimental.** The core language below works and is covered by tests, but
several advertised features are broken; see [Known issues](#known-issues).

## Quick Start

```bash
cargo build
cargo run                          # start the REPL
cargo run examples/01_basics.cb    # run a file
cargo test                         # run the tests
```

The binary is `target/debug/carbon`.

```carbon
> match 42 { 42 => "Hello Carbon!", _ => "not found" };
Hello Carbon!
```

## Language Guide

Every sample in this section was run against the interpreter. `//` starts a line
comment; block comments (`/* */`) are not supported.

### Variables

```carbon
let x = 42;            // mutable, type inferred
var y = 10;            // same as let
const limit = 100;     // can't be reassigned, compound-assigned, ++/--'d or redeclared
int count = 0;         // typed declaration
let int z = 5;         // typed declaration, let form
string name = "Carbon";
bool[] flags = [true, false];

x = 7;                 // plain assignment (the variable must already exist)
x += 3;                // +=, -=, *=, /=, %=
x++;                   // ++ and --
```

Typed declarations are checked when they run: `int n = "a";` fails with
`Type error: variable 'n' is declared as int but was given string`. Only declarations
are checked; a later `n = "a"` is not. Typed declarations that start a statement work for
`int`, `bool`, `string` and arrays of them (`int[]`); other types can be used in
function signatures.

### Functions

Declared functions put the type before each parameter name and the return type after
the parameter list (Go style). Multiple return types go in parentheses.

```carbon
fn add(int a, int b) int {
    return a + b;
}

fn divmod(int a, int b) (int, int) {
    return a / b, a % b;
}

fn first((int, string) pair) int {
    return match pair { (n, s) => n };
}

print(add(5, 3));          // 8
q, r := divmod(17, 5);     // q = 3, r = 2
print(first((1, "a")));    // 1
```

Parameter and return types are checked at runtime:

- `add("5", 3)` fails with `Type error: parameter 'a' expects int but got string`
- returning the wrong type fails with `Type error: function declared to return string but returned int`
- the wrong number of arguments fails with `Arity mismatch: expected 2 arguments, got 3`
- a tuple argument stays one argument, so `add((1, 2))` is an arity error

Checked types: `int`, `bool`, `string`, arrays (`int[]`), tuples (`(int, string)`),
`ArrayList<T>`, `Stack<T>`, `Queue<T>`, `LinkedList<T>`, `Map<K, V>` (values only) and
`Set<T>` (the set itself only, see known issues). A function may return `err(...)`
whatever its declared return type.

Lambdas are untyped and curried; calling one with several arguments applies them in
turn:

```carbon
let double = x => x * 2;
let mul = (a, b) => a * b;
print(double(21));    // 42
print(mul(3, 4));     // 12, same as mul(3)(4)
```

### Control flow

```carbon
let numbers = [1, 2, 3];
for n in numbers { print(n); }             // for-in

let i = 0;
for i < 3 { print(i); i++; }               // while-style for

let j = 0;
do { j++; } while (j < 3);                 // do-while (condition needs parentheses)

let sign = if i > 0 { "positive" } else { "non-positive" };   // if expression
let big = i > 10 ? "big" : "small";                            // ternary
```

`if` is an expression with a required `else`; see known issues for `if` blocks used as
statements.

### Pattern matching

```carbon
match 42 { 42 => "found", _ => "not found" };          // literal
match [1, 2, 3] { [a, b, c] => a + b + c, _ => 0 };    // array destructuring
match (1, 2) { (a, b) => a + b };                      // tuple destructuring
match 25 {
    x if x > 50 => "large",                            // guard
    18..30 => "young adult",                           // inclusive range
    _ => "other"
};
```

### Errors

```carbon
fn safe_divide(int a, int b) int {
    return b == 0 ? err("division by zero") : a / b;
}
let r = safe_divide(10, 0);
print(isErr(r));    // true
```

### Data structures

```carbon
let list = ArrayList[1, 2, 3];
let fruits = Set{"apple", "banana", "apple"};    // size 2
let ages = Map{"alice": 30, "bob": 25};
let stack = Stack[1, 2, 3];
let queue = Queue["first", "second"];
let linked = LinkedList[1, 2, 3];

print(list.size());              // 3
print(fruits.contains("apple")); // true
print(ages.containsKey("bob"));  // true
print(stack.peek());             // 3
print(queue.front());            // first
print(linked.head());            // 1
print(sum([1, 2, 3]));           // 6
print([1, 2, 3].len);            // 3 (no parentheses; also works on strings)
```

See [docs/DATA_STRUCTURES.md](docs/DATA_STRUCTURES.md) for each method.

### Built-in functions

Builtins are curried: pass one argument per call, `pow(2)(8)`, or several at once,
`pow(2, 8)`.

- **Higher-order**: `map`, `filter`, `fold`/`reduce`, `find`, `any`/`some`, `all`/`every`,
  `compose`, `zip`, `zipWith`, `flatMap`/`concatMap`, `take`, `drop`, `reverse`, `range`,
  `max`, `min`, `count`, `sum`, `product`, `head`, `tail`, `init`, `last`
- **Math**: `abs`, `floor`, `ceil`, `round`, `sqrt`, `pow`, `sin`, `cos`, `tan`, `log`,
  `log10`, `exp`; constants `PI`, `E`, `PHI`, `AVOGADRO`
- **Strings**: `length` (in characters), `toUpperCase`, `toLowerCase`, `trim`, `split`,
  `join`, `substring`, `indexOf`, `replace`, `startsWith`, `endsWith`
- **Arrays**: `empty`, `concat`, `flatten`, `includes`, `slice`
- **Types**: `typeof`, `toString`, `isNumber`, `isString`, `isBool`, `isArray`,
  `isFunction`, `isNull`, `isObject`, `toInt`, `toFloat`, `toBool`
- **Numbers**: `toBinary`, `toHex`, `toDecimal`; bitwise `&`, `|`, `^`, `~`, `<<`, `>>`
- **Random**: `random()`, `randomInt(max)(0)`
- **Pointers**: `&x`, `*p`, `nullptr`, pointer comparison

```carbon
print(map(x => x * 2)([1, 2, 3]));            // [2, 4, 6]
print(fold((acc, x) => acc + x)(0)([1, 2]));  // 3
print(join("-")(split("a,b,c")(",")));        // a-b-c
print(compose(x => x * 2)(x => x + 1)(5));    // 12
```

## Known issues

These are broken or missing as of this writing. Several are being fixed in separate
changes.

- **Recursion**: a named function can't call itself (`Variable 'factorial' is not defined`).
- **`if` statements and `while`**: `if c { return 1; }` and `if c { print(x); }` don't
  parse as statements, and the `while` keyword isn't accepted. Use `for cond { }` and
  `if ... else` expressions.
- **Return inside blocks**: `return` only ends a function when it is a top-level
  statement of the body.
- **Statement echo**: at the top level of a file, `x += 1;`, `x++;`, `a, b := f();` and
  loops print their resulting value.
- **Classes**: fields stay `null` after `new Point(3, 4)`, generated setters
  (`setName`) don't persist, and inheritance through `extends` doesn't carry state.
- **Mutating collection methods**: `push`, `add`, `put`, `prepend`, `enqueue` act on a
  copy, so the variable doesn't change. `Stack.push` and `Map.get` are dispatched to the
  ArrayList methods and fail.
- **Sets store strings**: `Set` keeps each element's string form, so `Set{1}` contains
  both `1` and `"1"`, and `Set<int>` annotations can't check element types.
- **Map keys are strings** for the same reason.
- **Pointers**: `*p = v` doesn't change the original variable, and `*(p + 1)` returns
  the whole value rather than an element.
- **Generics**: `fn id(T x) T` doesn't parse.
- **Patterns**: rest patterns (`[head, ...rest]`) aren't supported.
- **Capitalized names**: identifiers that start with an uppercase letter are lexed as
  class names, so `const MAX = 10;` or `let Total = 1;` is a parse error.
- **Non-ASCII source**: the lexer rejects source text with non-ASCII characters
  (`"héllo"`).
- **`forEach`** returns without calling its function. **`sort`** with one argument
  returns a function instead of a sorted array.
- **Examples**: only `examples/01_basics.cb` runs to completion. The others stop with
  a lexer or parser error on syntax the parser doesn't accept yet.
- **Tests**: 2 tests in `tests/test_automatic_methods.rs` fail (class setters and
  `init`).
- **Reassignment types**: typed variables are checked only when declared.

## Directory Structure

```
Carbon-Oxide/
├── src/           # lexer.rs, parser.rs, evaluator.rs, value.rs, ast.rs, error.rs, main.rs
├── examples/      # 01_basics.cb ... 10_comprehensive_demo.cb (see Known issues)
├── docs/          # Syntax guide, language specification, data structures, status report
├── tests/         # Unit tests and end-to-end tests (test_semantics.rs runs the binary)
├── Cargo.toml
└── README.md
```

## Implementation

- **Lexer** (`src/lexer.rs`): hand-written
- **Parser** (`src/parser.rs`): recursive descent
- **Evaluator** (`src/evaluator.rs`): tree-walking, environment-based; functions capture a
  copy of the environment when they are defined
- **Values** (`src/value.rs`), **AST** (`src/ast.rs`), **errors** (`src/error.rs`)
- **CLI and REPL** (`src/main.rs`)

## Documentation

- [Syntax Guide](docs/SYNTAX_GUIDE.md)
- [Language Specification](docs/CARBON_LANGUAGE_SPECIFICATION.md) (describes the
  intended language; not everything in it is implemented)
- [Data Structures](docs/DATA_STRUCTURES.md)
- [Status Report](docs/CARBON_STATUS_REPORT.md)
- [Examples](examples/README.md)

## License

[Add your license here]
