# Carbon Language Specification

## Table of Contents
1. [Overview](#overview)
2. [Lexical Structure](#lexical-structure)
3. [Data Types](#data-types)
4. [Operators](#operators)
5. [Variables and Constants](#variables-and-constants)
6. [Expressions](#expressions)
7. [Control Flow](#control-flow)
8. [Pattern Matching](#pattern-matching)
9. [Functions](#functions)
10. [Error Handling](#error-handling)
11. [Built-in Functions](#built-in-functions)
12. [Examples](#examples)

## Overview

Carbon is a modern programming language that combines syntax elements from multiple popular programming languages:

- **Go**: Clean control flow syntax without parentheses
- **JavaScript**: Dynamic typing, arrow functions, let/const declarations
- **Rust**: Pattern matching syntax and memory safety (implementation)
- **Haskell**: Pattern matching semantics and functional programming
- **C/Java**: Familiar operators and basic syntax structure

**Design Goals:**
- Familiar syntax for developers from different language backgrounds
- Memory safety through Rust implementation
- Powerful pattern matching capabilities
- Clean, readable code structure

**Implementation status:** this document describes the language as implemented by
Carbon-Oxide (`src/parser.rs`, `src/evaluator.rs`). Some features are broken at the
moment (recursion, `if` statements, classes, mutating collection methods); see
[Known issues](../README.md#known-issues).

## Lexical Structure

### Comments
```carbon
// Single-line comments start with //
// This is a comment
let x = 42; // Comment at end of line
```

### Keywords
```
let, var, const, fn, return, if, else, match, for, in, do, while, class, extends, new, this,
true, false, null, typeof, toString, print, err, isErr, int, bool, string
```

### Mathematical Constants
```
PI, E, PHI, AVOGADRO
```

### Identifiers
- Start with a letter or underscore
- Followed by letters, digits, or underscores
- Case-sensitive
- `_` alone is the wildcard pattern
- A capitalized name is a class name after `class` and `new`, and a variable
  everywhere else. The built-in constants (`PI`, `E`, `PHI`, `AVOGADRO`) are
  ordinary variables, so a program can shadow them.

```carbon
let validName = 42;
let _underscore = true;
let camelCase = "string";
const MAX_SIZE = 100;
```

### Operators
**Arithmetic:** `+`, `-`, `*`, `/`, `%`, `**`
**Assignment:** `=`, `+=`, `-=`, `*=`, `/=`, `%=`
**Increment/Decrement:** `++`, `--`
**Comparison:** `==`, `!=`, `>`, `<`, `>=`, `<=`
**Logical:** `&&`, `||`, `!`
**Ternary:** `?`, `:`
**Arrow:** `=>`
**Pattern Matching:** `=>`

### Literals

#### Integers
```carbon
42          // Positive integer
-17         // Negative integer
0           // Zero
```

#### Floating Point
```carbon
3.14        // Decimal
-2.718      // Negative decimal
0.5         // Fractional
```

#### Booleans
```carbon
true        // Boolean true
false       // Boolean false
```

#### Strings
```carbon
"Hello"     // String literal
"World!"    // String with punctuation
""          // Empty string
```

#### Null
```carbon
null        // Null value
```

#### Arrays
```carbon
[1, 2, 3]       // Integer array
["a", "b", "c"] // String array
[]              // Empty array
[true, false]   // Boolean array
```

#### Tuples
```carbon
(42, "hello", true)  // Mixed-type tuple
(1, 2)               // Pair
()                   // Empty tuple (unit)
```

## Data Types

### Primitive Types

#### Number
- Includes both integers and floating-point numbers
- Automatic type promotion when needed
- Examples: `42`, `3.14`, `-17`

#### Boolean
- Two values: `true` and `false`
- Used in conditional expressions
- Result of comparison operations

#### String
- Sequence of characters
- Immutable
- Double-quoted literals

#### Null
- Represents absence of value
- Single value: `null`
- Used for optional values

### Compound Types

#### Array
- Ordered collection of values
- Can contain mixed types
- Access via index or iteration
- Property: `.len` for length

#### Tuple
- Fixed-size collection of values
- Can contain mixed types
- Used for multiple return values
- Destructurable in pattern matching

## Operators

### Arithmetic Operators

```carbon
let a = 10;
let b = 3;

a + b    // 13 (addition)
a - b    // 7  (subtraction)
a * b    // 30 (multiplication)
a / b    // 3  (division)
a % b    // 1  (modulo)
a ** b   // 1000 (exponentiation)
```

### Assignment Operators

```carbon
let x = 10;

x += 5;  // x = 15 (add and assign)
x -= 3;  // x = 12 (subtract and assign)
x *= 2;  // x = 24 (multiply and assign)
x /= 4;  // x = 6  (divide and assign)
x %= 4;  // x = 2  (modulo and assign)
```

### Increment and Decrement

```carbon
let counter = 5;
counter++;  // counter = 6
counter--;  // counter = 5
```

### Comparison Operators

```carbon
10 == 10    // true  (equality)
10 != 5     // true  (inequality)
10 > 5      // true  (greater than)
5 < 10      // true  (less than)
10 >= 10    // true  (greater or equal)
5 <= 10     // true  (less or equal)
```

### Logical Operators

```carbon
true && false   // false (logical AND)
true || false   // true  (logical OR)
!true           // false (logical NOT)
```

### Ternary Operator

```carbon
let result = condition ? "true value" : "false value";
let max = a > b ? a : b;
```

## Variables and Constants

### Variable Declaration

```carbon
let x = 42;              // Mutable variable
let name = "Carbon";     // String variable
let isActive = true;     // Boolean variable
let items = [1, 2, 3];   // Array variable
```

`var` is the same as `let`. Both declare a mutable variable.

### Assignment

```carbon
let count = 0;
count = 5;               // the variable must already exist
count += 1;              // +=, -=, *=, /=, %=
count++;                 // ++, --
```

Assigning to a name that was never declared is an error (`Variable 'y' is not defined`).

### Constant Declaration

```carbon
const TAU = 6.28318;     // Mathematical constant
const VERSION = "1.0";   // String constant
const MAX_SIZE = 100;    // Numeric constant
```

A constant can't be reassigned, compound-assigned, incremented, decremented,
redeclared, or used as a `for` loop or `a, b :=` target. Any of these is a runtime
error: `cannot assign to constant 'MAX_SIZE'`. A function parameter with the same name
shadows the constant inside that function.

### Typed Declarations

```carbon
int n = 42;
string label = "Carbon";
bool ready = true;
int[] xs = [1, 2, 3];
let int m = 7;
```

The value is checked when the declaration runs: `int n = "a";` fails with
`Type error: variable 'n' is declared as int but was given string`. Later assignments
are not checked. An error value from `err(...)` is accepted for any declared type.

### Type Inference

Carbon automatically infers types:

```carbon
let num = 42;           // Inferred as number
let text = "hello";     // Inferred as string
let flag = true;        // Inferred as boolean
let list = [1, 2, 3];   // Inferred as array
```

## Expressions

### Primary Expressions

```carbon
42              // Literal
x               // Variable
true            // Boolean literal
"string"        // String literal
[1, 2, 3]       // Array literal
(a, b, c)       // Tuple literal
```

### Function Call Expressions

```carbon
print("hello");         // Built-in function call
typeof(42);            // Type checking function
func(arg1, arg2);      // User function call
```

### Property Access

```carbon
array.len              // Array length property
```

### Mathematical Expressions

```carbon
2 + 3 * 4              // 14 (precedence: * before +)
(2 + 3) * 4            // 20 (parentheses change precedence)
2 ** 3 ** 2            // 512 (right-associative)
```

## Control Flow

### If Expressions

Carbon uses Go-style if syntax without parentheses around conditions:

```carbon
// Basic if-else
let result = if x > 10 { "big" } else { "small" };

// Nested if
let category = if x > 100 {
    "large"
} else {
    if x > 10 { "medium" } else { "small" }
};
```

`else` is required. `if` blocks used as statements (`if c { print(x); }`) don't parse
yet; use an `if` expression or the ternary operator.

### Ternary Expressions

```carbon
let max = a > b ? a : b;
let status = isActive ? "online" : "offline";
let grade = score >= 90 ? "A" : score >= 80 ? "B" : "C";
```

### For-In Loops

```carbon
let numbers = [1, 2, 3, 4, 5];

for num in numbers {
    print(num);
}

for item in ["apple", "banana", "cherry"] {
    print(item);
}
```

## Pattern Matching

Carbon features powerful Haskell-inspired pattern matching:

### Basic Patterns

```carbon
// Literal matching
match value {
    42 => "found the answer",
    0 => "zero",
    _ => "something else"
}

// Boolean matching
match flag {
    true => "enabled",
    false => "disabled"
}

// String matching
match name {
    "Alice" => "Hello Alice!",
    "Bob" => "Hi Bob!",
    _ => "Hello stranger"
}
```

### Variable Binding

```carbon
// Bind matched value to variable
match number {
    x => x * 2  // Binds number to x, returns x * 2
}

// Conditional binding
match value {
    x if x > 10 => "large number",
    x => "small number"
}
```

### Array Destructuring

```carbon
// Array pattern matching
match [1, 2, 3] {
    [a, b, c] => a + b + c,  // Returns 6
    _ => 0
}

// Mixed patterns
match [1, x, 3] {
    [1, 2, 3] => "exact match",
    [1, y, 3] => y * 100,    // Binds middle element to y
    _ => 0
}

// Partial matching
match array {
    [first, _] => first,     // Get first element of 2-element array
    _ => null
}
```

### Null Pattern Matching

```carbon
match maybeValue {
    null => "no value",
    x => "has value: " + toString(x)
}
```

### Wildcard Patterns

```carbon
match anything {
    _ => "matches everything"
}
```

## Functions

### Arrow Functions

```carbon
// Single parameter
let double = x => x * 2;
let square = n => n * n;

// Function application
double(21);     // Returns 42
square(5);      // Returns 25

// Multiple parameters (curried: add(1, 2) is add(1)(2))
let add = (x, y) => x + y;
add(1, 2);      // Returns 3

// Higher-order functions
let apply = f => x => f(x);
let addOne = y => y + 1;
apply(addOne)(5);  // Returns 6
```

### Function Declarations

Declarations use Go-style signatures: the type comes before each parameter name, and
the return type follows the parameter list. Multiple return types are written as a
parenthesized list.

```carbon
fn add(int a, int b) int {
    return a + b;
}

fn divmod(int a, int b) (int, int) {
    return a / b, a % b;
}

fn greet(string name) {          // no return type
    print("Hello " + name);
}

add(2, 3);                       // Returns 5
q, r := divmod(17, 5);           // q = 3, r = 2
```

Supported parameter and return types: `int`, `bool`, `string`, `T[]`, tuples
`(int, string)`, `ArrayList<T>`, `Set<T>`, `Map<K, V>`, `Stack<T>`, `Queue<T>`,
`LinkedList<T>` and pointers `*T`.

### Calls and Type Checking

A call passes its arguments as a list. `f(1, 2)` passes two arguments and `f((1, 2))`
passes one tuple. For declared functions:

- the argument count must match: `Arity mismatch: expected 2 arguments, got 3`
- each argument must match its parameter type:
  `Type error: parameter 'a' expects int but got string`
- the result must match the declared return type:
  `Type error: function declared to return string but returned int`.
  An error value from `err(...)` is accepted for any return type.

Element types are checked for arrays, tuples, `ArrayList`, `Stack`, `Queue`,
`LinkedList` and `Map` values. Set elements and map keys are stored as strings, so
they aren't checked. Lambdas and builtins are curried and untyped: `f(a, b)` is `f(a)(b)`.

### Function Composition

```carbon
let compose = f => g => x => f(g(x));
let add10 = x => x + 10;
let multiply2 = x => x * 2;

let combined = compose(add10)(multiply2);
combined(5);  // Returns 20 (5 * 2 + 10)
```

## Error Handling

Carbon uses Go-style explicit error handling:

### Error Creation

```carbon
let errorValue = err("something went wrong");
let divisionError = err("division by zero");
```

### Error Checking

```carbon
let result = someOperation();

let message = if isErr(result) { "Error occurred" } else { "Success: " + toString(result) };
print(message);
```

### Error Patterns

```carbon
// Function that may return error
let divide = x => y => if y == 0 { err("division by zero") } else { x / y };

// Declared functions may return err(...) whatever their return type
fn safeDivide(int a, int b) int {
    return b == 0 ? err("division by zero") : a / b;
}

let result = divide(10)(2);  // Returns 5
let error = divide(10)(0);   // Returns error

isErr(result);  // false
isErr(error);   // true
```

### Tuples for Multiple Returns

```carbon
// Return (result, error) tuple
let operation = x => if x < 0 { (null, err("negative number")) } else { (x * 2, null) };

value, error := operation(42);
print(if isErr(error) { "Error: " + toString(error) } else { "Result: " + toString(value) });
```

## Built-in Functions

### Type Functions

```carbon
typeof(42)          // "number"
typeof("hello")     // "string"
typeof(true)        // "boolean"
typeof(null)        // "null"
typeof([1, 2, 3])   // "array"
```

### Conversion Functions

```carbon
toString(42)        // "42"
toString(true)      // "true"
toString([1, 2, 3]) // "[1, 2, 3]"
```

### I/O Functions

```carbon
print("Hello Carbon");      // Output to console
print(42);                  // Print number
print([1, 2, 3]);          // Print array
```

### Error Functions

```carbon
err("message")              // Create error value
isErr(value)               // Check if value is error
```

### Mathematical Constants

```carbon
PI          // 3.141592653589793
E           // 2.718281828459045
PHI         // 1.618033988749895 (Golden ratio)
AVOGADRO    // 6.02214076e23
```

## Examples

### Basic Arithmetic and Variables

```carbon
let a = 10;
let b = 5;

print(a + b);    // 15
print(a - b);    // 5
print(a * b);    // 50
print(a / b);    // 2
print(a % b);    // 0
print(a ** b);   // 100000

let result = a > b ? "a is greater" : "b is greater";
print(result);   // "a is greater"
```

### Pattern Matching Examples

```carbon
// Number classification
let classify = num => match num {
    0 => "zero",
    x if x > 0 => "positive",
    x => "negative"
};

print(classify(42));   // "positive"
print(classify(0));    // "zero"
print(classify(-5));   // "negative"

// Array processing
let processArray = arr => match arr {
    [] => "empty",
    [x] => "single: " + toString(x),
    [first, second] => "pair: " + toString(first) + ", " + toString(second),
    _ => "multiple elements"
};

print(processArray([]));         // "empty"
print(processArray([42]));       // "single: 42"
print(processArray([1, 2]));     // "pair: 1, 2"
print(processArray([1, 2, 3]));  // "multiple elements"
```

### Functional Programming

```carbon
// Built-in higher-order functions are curried
let double = x => x * 2;
let numbers = [1, 2, 3, 4, 5];

print(map(double)(numbers));                  // [2, 4, 6, 8, 10]
print(filter(x => x > 2)(numbers));           // [3, 4, 5]
print(fold((acc, x) => acc + x)(0)(numbers)); // 15
```

### Error Handling Example

```carbon
fn safeDivide(int x, int y) int {
    return y == 0 ? err("Cannot divide by zero") : x / y;
}

let result1 = safeDivide(10, 2);
let result2 = safeDivide(10, 0);

print(if isErr(result1) { "Error in result1" } else { "Result1: " + toString(result1) });
// Result1: 5
print(if isErr(result2) { "Error in result2: " + toString(result2) } else { "Result2: " + toString(result2) });
// Error in result2: Error: Cannot divide by zero
```

### Complex Pattern Matching

```carbon
let analyzeData = data => match data {
    null => "no data",
    [] => "empty list",
    [x] => "single item: " + toString(x),
    [first, second] => "first: " + toString(first) + ", has more",
    x if typeof(x) == "number" => "single number: " + toString(x),
    x if typeof(x) == "string" => "text: " + x,
    _ => "unknown data type"
};

print(analyzeData(null));        // "no data"
print(analyzeData([]));          // "empty list"
print(analyzeData([42]));        // "single item: 42"
print(analyzeData([1, 2]));      // "first: 1, has more"
print(analyzeData([1, 2, 3]));   // "unknown data type" (array patterns match exact lengths)
print(analyzeData(42));          // "single number: 42"
print(analyzeData("hello"));     // "text: hello"
```

## Language Grammar Summary

```
Program     := Statement*

Statement   := VarDecl | ConstDecl | TypedDecl | Assign | MultiAssign | FnDecl
             | ForStmt | DoWhile | Return | ClassDecl | Expression ";"

VarDecl     := ("let" | "var") IDENTIFIER "=" Expression ";"
ConstDecl   := "const" IDENTIFIER "=" Expression ";"
TypedDecl   := "let"? Type IDENTIFIER "=" Expression ";"
Assign      := IDENTIFIER ("=" | "+=" | "-=" | "*=" | "/=" | "%=") Expression ";"
             | IDENTIFIER ("++" | "--") ";"
MultiAssign := "let"? IDENTIFIER ("," IDENTIFIER)+ ":=" Expression ";"
FnDecl      := "fn" IDENTIFIER "(" (Param ("," Param)*)? ")" ReturnType? "{" Statement* "}"
Param       := Type IDENTIFIER
ReturnType  := Type | "(" Type ("," Type)* ")"
Type        := ("int" | "bool" | "string" | "(" Type ("," Type)* ")" | "*" Type
             | ("ArrayList" | "Set" | "Stack" | "Queue" | "LinkedList") "<" Type ">"
             | "Map" "<" Type "," Type ">") ("[" "]")?
Return      := "return" Expression ("," Expression)* ";"
ForStmt     := "for" IDENTIFIER "in" Expression "{" Statement* "}"
             | "for" Expression "{" Statement* "}"
DoWhile     := "do" "{" Statement* "}" "while" "(" Expression ")" ";"

Expression  := Ternary

Ternary     := LogicalOr ("?" Expression ":" Expression)?

LogicalOr   := LogicalAnd ("||" LogicalAnd)*

LogicalAnd  := Equality ("&&" Equality)*

Equality    := Comparison (("==" | "!=") Comparison)*

Comparison  := Addition ((">" | "<" | ">=" | "<=") Addition)*

Addition    := Multiplication (("+" | "-") Multiplication)*

Multiplication := Exponent (("*" | "/" | "%") Exponent)*

Exponent    := Unary ("**" Unary)*

Unary       := ("!" | "-") Unary | Postfix

Postfix     := Primary ("(" (Expression ("," Expression)*)? ")" | "." IDENTIFIER Args?)*

Primary     := NUMBER | STRING | BOOLEAN | "null" | IDENTIFIER
             | "(" Expression ")"
             | "[" (Expression ("," Expression)*)? "]"
             | "(" (Expression ("," Expression)*)? ")"
             | IfExpr | MatchExpr | ForExpr | ArrowFunc

IfExpr      := "if" Expression "{" Expression "}" "else" "{" Expression "}"

MatchExpr   := "match" Expression "{" (Pattern "=>" Expression ("," Pattern "=>" Expression)*)? "}"

Pattern     := BasePattern ("if" Expression)?
BasePattern := Literal | IDENTIFIER | "_" | INT ".." INT
             | "[" (Pattern ("," Pattern)*)? "]" | "(" Pattern ("," Pattern)+ ")"

ArrowFunc   := IDENTIFIER "=>" Expression | "(" IDENTIFIER ("," IDENTIFIER)* ")" "=>" Expression
```

This grammar summarizes the parser in `src/parser.rs`. Class declarations, data
structure literals and pointer operators are omitted.
