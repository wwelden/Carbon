# Carbon Language Documentation

Documentation for Carbon-Oxide, the Rust implementation of Carbon.

## 📚 Available Documentation

- **[Syntax Guide](SYNTAX_GUIDE.md)** - The syntax the parser accepts, with runnable samples
- **[Language Specification](CARBON_LANGUAGE_SPECIFICATION.md)** - Syntax, semantics and a grammar summary
- **[Data Structures](DATA_STRUCTURES.md)** - ArrayList, Set, Map, Stack, Queue, LinkedList
- **[Status Report](CARBON_STATUS_REPORT.md)** - What works, what is broken, what is missing

## 🚀 Quick Links

- **[Getting Started](../README.md#quick-start)** - Build and run Carbon
- **[Known Issues](../README.md#known-issues)** - Features that are currently broken
- **[Examples](../examples/)** - Sample Carbon programs (most don't run yet; see Known Issues)
- **[Implementation](../README.md#implementation)** - Rust architecture overview

## 🎯 Carbon Overview

Carbon combines syntax from multiple languages:
- **Go**: `for` loops without parentheses, `fn name(int a) int` signatures, multiple returns
- **JavaScript**: Dynamic typing, arrow functions, `let`/`const`
- **Rust**: `match` with guards and ranges
- **Haskell**: Destructuring patterns and curried functions
- **C/Java**: Familiar operators

**Implementation**: Written in Rust, with a hand-written lexer and a recursive descent parser.
