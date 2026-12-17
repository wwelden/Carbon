# Carbon Language Syntax Guide

This guide documents the syntax the Carbon-Oxide parser (`src/parser.rs`) accepts. The
samples were run against the interpreter. For what is broken, see
[Known issues](../README.md#known-issues).

## Basic Syntax Rules

### 1. Semicolons
Semicolons after statements are optional. The examples in this repository use them.

```carbon
let x = 42
print(x)
let y = 1;
print(y);
```

### 2. Variable Declarations

```carbon
// Typed declarations (checked when they run)
int x = 42;
string name = "Carbon";
int[] arr = [1, 2, 3];
bool flag = true;
let int n = 7;            // typed, let form

// Inferred types (let and var behave the same: both are mutable)
var count = 0;
let label = "Carbon";

// Constants
const limit = 100;

// Assignment and updates (the variable must already exist)
count = 5;
count += 1;               // +=, -=, *=, /=, %=
count++;                  // ++, --
```

- `int x = "a";` fails: `Type error: variable 'x' is declared as int but was given string`.
- Assigning to, compound-assigning, incrementing or redeclaring a `const` fails:
  `Runtime error: cannot assign to constant 'limit'`.
- Typed declarations that start a statement accept `int`, `bool`, `string` and arrays of
  them. Other types (`ArrayList<int>`, tuples, ...) can be used in function signatures.
- `array arr = [1, 2, 3]` is not valid; use `int[]`.

### 3. Function Declarations
Go-style: the type comes before each parameter name and the return type follows the
parameter list. There is no `->` arrow.

```carbon
fn add(int x, int y) int {
    return x + y;
}

fn greet(string name) string {
    return "Hello " + name;
}

// Multiple return values
fn divmod(int a, int b) (int, int) {
    return a / b, a % b;
}
q, r := divmod(17, 5);

// No return type
fn show(int x) {
    print(x);
}
```

Not valid:

```text
fn add(int x, int y) -> int { ... }    // no arrow
fn add(x: int, y: int) int { ... }     // type goes before the name
function add(x, y) { ... }
```

Parameter types, argument counts and return types are checked at runtime. A call keeps
its argument list, so `f((1, 2))` passes one tuple and `f(1, 2)` passes two arguments.
A function may return `err(...)` whatever its declared return type.

### 4. Lambda Functions
Lambdas take an expression body (no `{ }` block):

```carbon
let double = x => x * 2;
let add = x => y => x + y;          // curried
let add2 = (x, y) => x + y;         // multi-parameter, also curried
let abs = x => if x >= 0 { x } else { -x };

print(add(1)(2));     // 3
print(add2(1, 2));    // 3, same as add2(1)(2)
print(fold((acc, x) => acc + x)(0)([1, 2, 3]));   // 6
```

### 5. Control Flow

```carbon
let arr = [1, 2, 3];

// For-in
for item in arr {
    print(item);
}

// While-style for
let i = 0;
for i < 3 {
    print(i);
    i++;
}

// Do-while (parentheses required around the condition)
let j = 0;
do { j++; } while (j < 3);

// If expressions (else is required) and the ternary operator
let sign = if i > 0 { "positive" } else { "non-positive" };
let size = i > 10 ? "big" : "small";
```

Not supported yet: C-style `for i = 0; i < n; i++ { }`, the `while` keyword,
and `if` blocks used as statements (`if c { print(x); }`).

### 6. Arrays and Data Structures

```carbon
let numbers = [1, 2, 3, 4, 5];
let mixed = ["hello", 42, true];
let nested = [[1, 2], [3, 4]];
print(numbers.len);       // 5 (no parentheses)

let list = ArrayList[1, 2, 3];
let set = Set{"apple", "banana"};
let map = Map{"key": "value"};
let stack = Stack[1, 2];
let queue = Queue[1, 2];
let linked = LinkedList[1, 2];
```

Index syntax (`arr[0]`) is not supported. Use pattern matching or `head`, `last`,
`take` and `drop`.

### 7. String Operations

```carbon
let str = "Hello World";
let upper = toUpperCase(str);
let len = length(str);            // characters, same as str.len
let sub = substring(str)(0)(5);   // "Hello"
let parts = split("a,b")(",");    // ["a", "b"]: string first, then delimiter
```

### 8. Higher-Order Functions
Builtins are curried. Pass one argument per call, or several at once:

```carbon
let numbers = [1, 2, 3, 4, 5];
let doubled = map(x => x * 2)(numbers);
let filtered = filter(x => x > 3)(numbers);
let sum = fold(acc => x => acc + x)(0)(numbers);
print(pow(2, 8));                  // 256.0, same as pow(2)(8)
```

### 9. Type Checking

```carbon
print(isNumber(42));        // true
print(isString("hello"));   // true
print(isArray([1, 2, 3]));  // true
print(isBool(true));        // true
print(typeof(42));          // number
```

### 10. Comments
Only line comments are supported:

```carbon
// Single line comment
print(1); // trailing comment
```

Block comments (`/* ... */`) are not supported.

## Standard Library Functions

### Math Functions
- `abs(x)`
- `floor(x)`, `ceil(x)`, `round(x)`
- `sqrt(x)`, `pow(base)(exp)`
- `sin(x)`, `cos(x)`, `tan(x)`
- `log(x)`, `log10(x)`, `exp(x)`

### String Functions
- `length(str)`: length in characters
- `toUpperCase(str)`, `toLowerCase(str)`
- `trim(str)`
- `split(str)(delimiter)`
- `join(delimiter)(array)`
- `substring(str)(start)(end)`
- `indexOf(str)(search)`
- `replace(str)(old)(new)`
- `startsWith(str)(prefix)`, `endsWith(str)(suffix)`

### Array Functions
- `empty(arr)`: whether the array is empty
- `concat(arr1)(arr2)`
- `includes(arr)(item)`
- `slice(arr)(start)(end)`
- `flatten(nestedArr)`
- `reverse(arr)`
- `unique(arr)`
- `take(n)(arr)`, `drop(n)(arr)`

### Higher-Order Functions
- `map(fn)(arr)`
- `filter(fn)(arr)`
- `fold(fn)(initial)(arr)`

### Type Functions
- `isNumber(x)`, `isString(x)`, `isBool(x)`, `isArray(x)`, `isNull(x)`, `isFunction(x)`
- `toInt(x)`, `toFloat(x)`, `toBool(x)`, `toString(x)`

### Utility Functions
- `random()`: random float from 0 to 1
- `randomInt(max)(0)`: random integer from 0 to max-1
- `print(x)`

## Current Parser Limitations

1. No C-style `for` loops, `while` keyword or `if` statements (use `for cond { }` and
   `if ... else` expressions)
2. No index syntax (`arr[i]`) and no tuple field access (`t.0`); destructure with `match`
   or `a, b := t`
3. No block-bodied lambdas (`x => { ... }`) and no block comments
4. No rest patterns (`[head, ...rest]`) and no generic parameters (`fn id(T x) T`)
5. Non-ASCII characters in source text are rejected by the lexer
