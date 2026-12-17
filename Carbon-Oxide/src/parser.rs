use crate::ast::*;
use crate::error::{CarbonError, Result};
use crate::lexer::Token;

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    /// Start (line, column) of each token, from `Lexer::positions`. Empty when the
    /// parser was built with `new`, in which case errors report line 1, column 1.
    positions: Vec<(usize, usize)>,
}

/// The variable name a token stands for, if it can name a variable. Capitalized
/// names (lexed as class names) and the built-in constants (`E`, `PI`, ...) are
/// ordinary names; whether a capitalized name is a class depends on where it appears.
fn token_as_name(token: &Token) -> Option<String> {
    match token {
        Token::Identifier(name) | Token::ClassName(name) => Some(name.clone()),
        Token::E => Some("E".to_string()),
        Token::Pi => Some("PI".to_string()),
        Token::Phi => Some("PHI".to_string()),
        Token::Avogadro => Some("AVOGADRO".to_string()),
        _ => None,
    }
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self::with_positions(tokens, Vec::new())
    }

    /// A parser whose errors report the source position of the offending token.
    pub fn with_positions(tokens: Vec<Token>, positions: Vec<(usize, usize)>) -> Self {
        Self {
            tokens,
            current: 0,
            positions,
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Statement>> {
        let mut statements = Vec::new();

        while !self.is_at_end() {
            if self.check(&Token::Eof) {
                break;
            }
            statements.push(self.statement()?);
        }

        Ok(statements)
    }

    fn statement(&mut self) -> Result<Statement> {
        match &self.peek() {
            Token::Let => self.let_statement(),
            Token::Const => self.const_statement(),
            Token::Var => self.var_statement(),
            Token::IntType | Token::BoolType | Token::StringType => self.typed_var_statement(),
            Token::Fn => self.fn_declaration(),
            Token::Class => self.class_statement(),
            Token::For => self.for_statement(),
            Token::Do => self.do_while_statement(),
            Token::Return => self.return_statement(),
            Token::While => {
                // while condition { ... }
                self.advance();
                let condition = self.expression()?;
                self.consume(&Token::LeftBrace)?;
                let statements = self.statement_list()?;
                self.consume(&Token::RightBrace)?;
                Ok(Statement::WhileStmt(condition, statements))
            }
            Token::If => {
                // A statement-level `if` ends at its closing brace, so a next
                // line starting with `-`, `*`, `(` or `[` is a new statement.
                self.advance();
                let expr = self.if_expression()?;
                self.consume_semicolon()?;
                Ok(Statement::ExprStmt(expr))
            }
            token if token_as_name(token).is_some() => {
                let name = token_as_name(token).unwrap();
                self.advance();

                match &self.peek() {
                    Token::PlusAssign | Token::MinusAssign | Token::MultiplyAssign
                    | Token::DivideAssign | Token::ModuloAssign => {
                        let token = self.advance().clone();
                        let op = self.compound_op_from_token(&token)?;
                        let expr = self.expression()?;
                        self.consume_semicolon()?;
                        Ok(Statement::CompoundAssignStmt(name, op, expr))
                    }
                    Token::Increment => {
                        self.advance();
                        self.consume_semicolon()?;
                        Ok(Statement::IncrementStmt(name))
                    }
                    Token::Decrement => {
                        self.advance();
                        self.consume_semicolon()?;
                        Ok(Statement::DecrementStmt(name))
                    }
                    Token::Assign => {
                        self.advance();
                        let expr = self.expression()?;
                        self.consume_semicolon()?;
                        Ok(Statement::ExprStmt(Expr::AssignExpr(Box::new(Expr::VarExpr(name)), Box::new(expr))))
                    }
                    Token::Comma => {
                        // Check for multiple assignment: a, b, c := function_call()
                        let mut vars = vec![name];

                        // Consume comma-separated identifiers
                        while self.match_token(&Token::Comma) {
                            if let Some(var_name) = token_as_name(&self.advance().clone()) {
                                vars.push(var_name);
                            } else {
                                // Not a multiple assignment, backtrack
                                self.current -= 1;
                                let expr = self.expression()?;
                                self.consume_semicolon()?;
                                return Ok(Statement::ExprStmt(expr));
                            }
                        }

                        if self.match_token(&Token::MultipleAssign) {
                            // Multiple assignment confirmed
                            let expr = self.expression()?;
                            self.consume_semicolon()?;
                            Ok(Statement::MultipleAssignStmt(vars, expr))
                        } else {
                            // Not a multiple assignment, backtrack and parse as expression
                            self.current -= vars.len(); // backtrack to start
                            let expr = self.expression()?;
                            self.consume_semicolon()?;
                            Ok(Statement::ExprStmt(expr))
                        }
                    }
                    _ => {
                        // It's an expression statement, backtrack
                        self.current -= 1;
                        let expr = self.expression()?;
                        self.consume_semicolon()?;
                        Ok(Statement::ExprStmt(expr))
                    }
                }
            }
            Token::Multiply => {
                // Check for pointer assignment: *ptr = value
                let start = self.current;
                self.advance(); // consume '*'
                let ptr_expr = self.unary()?;
                if self.match_token(&Token::Assign) {
                    let value_expr = self.expression()?;
                    self.consume_semicolon()?;
                    Ok(Statement::PointerAssignStmt(ptr_expr, value_expr))
                } else {
                    // It's a dereference expression, backtrack
                    self.current = start;
                    let expr = self.expression()?;
                    self.consume_semicolon()?;
                    Ok(Statement::ExprStmt(expr))
                }
            }

            _ => {
                let expr = self.expression()?;
                self.consume_semicolon()?;
                Ok(Statement::ExprStmt(expr))
            }
        }
    }

    fn let_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::Let)?;

        // Check if this is a typed let statement: let int x = 42
        if matches!(self.peek(), Token::IntType | Token::BoolType | Token::StringType) {
            let var_type = self.parse_type()?;
            let name = self.consume_identifier()?;
            self.consume(&Token::Assign)?;
            let expr = self.expression()?;
            self.consume_semicolon()?;
            Ok(Statement::TypedLetStmt(var_type, name, expr))
        } else {
            // Check for multiple assignment: let a, b, c := expr
            let first_name = self.consume_identifier()?;

            if self.match_token(&Token::Comma) {
                // Multiple assignment
                let mut vars = vec![first_name];

                // Consume comma-separated identifiers
                loop {
                    let var_name = self.consume_identifier()?;
                    vars.push(var_name);
                    if !self.match_token(&Token::Comma) {
                        break;
                    }
                }

                self.consume(&Token::MultipleAssign)?;
                let expr = self.expression()?;
                self.consume_semicolon()?;
                Ok(Statement::MultipleAssignStmt(vars, expr))
            } else {
                // Regular let statement: let x = 42
                self.consume(&Token::Assign)?;
                let expr = self.expression()?;
                self.consume_semicolon()?;
                Ok(Statement::LetStmt(first_name, expr))
            }
        }
    }

    fn const_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::Const)?;
        let name = self.consume_identifier()?;
        self.consume(&Token::Assign)?;
        let expr = self.expression()?;
        self.consume_semicolon()?;
        Ok(Statement::ConstStmt(name, expr))
    }

    fn var_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::Var)?;
        let name = self.consume_identifier()?;
        self.consume(&Token::Assign)?;
        let expr = self.expression()?;
        self.consume_semicolon()?;
        Ok(Statement::VarStmt(name, expr))
    }

    fn typed_var_statement(&mut self) -> Result<Statement> {
        let var_type = self.parse_type()?;
        let name = self.consume_identifier()?;
        self.consume(&Token::Assign)?;
        let expr = self.expression()?;
        self.consume_semicolon()?;
        Ok(Statement::TypedVarStmt(var_type, name, expr))
    }

    fn fn_declaration(&mut self) -> Result<Statement> {
        self.consume(&Token::Fn)?;
        let name = self.consume_identifier()?;
        self.consume(&Token::LeftParen)?;
        let params = self.parameter_list()?;
        self.consume(&Token::RightParen)?;

        let return_type = self.optional_return_type()?;

        self.consume(&Token::LeftBrace)?;
        let mut statements = self.statement_list()?;

        // A trailing expression statement is the function's value. Move it out
        // of `statements` so it is evaluated once, not twice. A trailing
        // `return` stays in `statements` and exits via the return signal.
        let return_expr = match statements.last() {
            Some(Statement::ExprStmt(_)) => match statements.pop() {
                Some(Statement::ExprStmt(expr)) => expr,
                _ => unreachable!(),
            },
            _ => Expr::NullExpr,
        };

        self.consume(&Token::RightBrace)?;

        Ok(Statement::FnDeclStmt(name, params, return_type, statements, return_expr))
    }

    /// Optional return type annotation after a parameter list:
    /// `fn name(type param) returnType` or `fn name(type param) (type1, type2)`.
    fn optional_return_type(&mut self) -> Result<Option<Vec<Type>>> {
        let return_type = if self.match_token(&Token::LeftParen) {
            // Multiple return types: (int, string, bool)
            let mut types = Vec::new();
            if !self.check(&Token::RightParen) {
                loop {
                    types.push(self.parse_type()?);
                    if !self.match_token(&Token::Comma) {
                        break;
                    }
                }
            }
            self.consume(&Token::RightParen)?;
            Some(types)
        } else if matches!(self.peek(), Token::IntType | Token::BoolType | Token::StringType | Token::ArrayListType | Token::SetType | Token::MapType | Token::StackType | Token::QueueType | Token::LinkedListType | Token::Identifier(_)) {
            // Single return type: fn name() type
            Some(vec![self.parse_type()?])
        } else {
            None
        };
        Ok(return_type)
    }

    fn class_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::Class)?;
        let name = self.consume_class_name()?;

        // Check for inheritance (extends keyword)
        let parent = if self.match_identifier("extends") {
            Some(self.consume_class_name()?)
        } else {
            None
        };

        self.consume(&Token::LeftBrace)?;
        let members = self.class_members()?;
        self.consume(&Token::RightBrace)?;
        Ok(Statement::ClassStmt(name, parent, members))
    }

    fn for_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::For)?;

        // Check if this is a for-in loop or a while-like loop
        if self.peek_for_in() {
            // for var in expr { ... }
            let var = self.consume_identifier()?;
            self.consume(&Token::In)?;
            let expr = self.expression()?;
            self.consume(&Token::LeftBrace)?;
            let statements = self.statement_list()?;
            self.consume(&Token::RightBrace)?;
            Ok(Statement::ForInStmt(var, expr, statements))
        } else {
            // for condition { ... } (while-like loop)
            let condition = self.expression()?;
            self.consume(&Token::LeftBrace)?;
            let statements = self.statement_list()?;
            self.consume(&Token::RightBrace)?;
            Ok(Statement::WhileStmt(condition, statements))
        }
    }

    fn peek_for_in(&self) -> bool {
        // Look ahead to see if this is "identifier in" pattern
        if token_as_name(self.peek()).is_some() {
            if self.current + 1 < self.tokens.len() {
                matches!(self.tokens[self.current + 1], Token::In)
            } else {
                false
            }
        } else {
            false
        }
    }

    fn do_while_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::Do)?;
        self.consume(&Token::LeftBrace)?;
        let statements = self.statement_list()?;
        self.consume(&Token::RightBrace)?;
        self.consume(&Token::While)?;
        self.consume(&Token::LeftParen)?;
        let condition = self.expression()?;
        self.consume(&Token::RightParen)?;
        self.consume_semicolon()?;
        Ok(Statement::DoWhileStmt(statements, condition))
    }

    fn return_statement(&mut self) -> Result<Statement> {
        self.consume(&Token::Return)?;

        // Check for multiple return values: return a, b, c
        let first_expr = self.expression()?;

        if self.match_token(&Token::Comma) {
            // Multiple return values
            let mut exprs = vec![first_expr];
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
            self.consume_semicolon()?;
            Ok(Statement::ReturnStmt(Expr::MultipleReturnExpr(exprs)))
        } else {
            // Single return value
            self.consume_semicolon()?;
            Ok(Statement::ReturnStmt(first_expr))
        }
    }

    fn parameter_list(&mut self) -> Result<Vec<(Type, Var)>> {
        let mut params = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                let param_type = self.parse_type()?;
                let param_name = self.consume_identifier()?;
                params.push((param_type, param_name));

                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        Ok(params)
    }

    fn statement_list(&mut self) -> Result<Vec<Statement>> {
        let mut statements = Vec::new();

        while !self.check(&Token::RightBrace) && !self.is_at_end() {
            statements.push(self.statement()?);
        }

        Ok(statements)
    }

    fn class_members(&mut self) -> Result<Vec<ClassMember>> {
        let mut members = Vec::new();

        while !self.check(&Token::RightBrace) && !self.is_at_end() {
            // Methods: `fn name(int a, int b) [returnType] { stmts }` or the
            // older `name(a) { stmts }`. Fields: `name` with an optional `;`.
            let is_fn_method = self.match_token(&Token::Fn);
            let name = self.consume_identifier()?;

            if is_fn_method || self.check(&Token::LeftParen) {
                self.consume(&Token::LeftParen)?;
                let params = self.method_parameter_list()?;
                self.consume(&Token::RightParen)?;
                if is_fn_method {
                    // Return types are not checked at runtime.
                    self.optional_return_type()?;
                }
                let body = self.block()?;
                members.push(ClassMember::MethodDecl(name, params.join(","), body));
            } else {
                self.consume_semicolon()?;
                members.push(ClassMember::FieldDecl(name));
            }
        }

        Ok(members)
    }

    /// Method parameters, each either typed (`int a`) or bare (`a`).
    fn method_parameter_list(&mut self) -> Result<Vec<Var>> {
        let mut params = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                let bare = matches!(self.peek(), Token::Identifier(_))
                    && matches!(
                        self.tokens.get(self.current + 1),
                        Some(Token::Comma) | Some(Token::RightParen)
                    );
                if !bare {
                    self.parse_type()?;
                }
                params.push(self.consume_identifier()?);

                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        Ok(params)
    }

    /// `{ stmts }` as an expression whose value is its last expression statement.
    fn block(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBrace)?;
        let statements = self.statement_list()?;
        self.consume(&Token::RightBrace)?;
        Ok(Expr::BlockExpr(statements))
    }

    fn expression(&mut self) -> Result<Expr> {
        let expr = self.ternary()?;

        // Assignment to a variable, a field or a dereferenced pointer.
        // Right-associative: `a = b = 1` assigns 1 to both.
        if matches!(expr, Expr::VarExpr(_) | Expr::FieldAccessExpr(..) | Expr::DerefExpr(_))
            && self.match_token(&Token::Assign)
        {
            let value = self.expression()?;
            return Ok(Expr::AssignExpr(Box::new(expr), Box::new(value)));
        }

        Ok(expr)
    }

    fn ternary(&mut self) -> Result<Expr> {
        let expr = self.or()?;

        if self.match_token(&Token::Question) {
            let then_expr = self.expression()?;
            self.consume(&Token::Colon)?;
            let else_expr = self.expression()?;
            Ok(Expr::TernaryExpr(Box::new(expr), Box::new(then_expr), Box::new(else_expr)))
        } else {
            Ok(expr)
        }
    }

    fn or(&mut self) -> Result<Expr> {
        let mut expr = self.and()?;

        while self.match_token(&Token::Or) {
            let right = self.and()?;
            expr = Expr::BOpExpr(BOp::OrOp, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn and(&mut self) -> Result<Expr> {
        let mut expr = self.bitwise_or()?;

        while self.match_token(&Token::And) {
            let right = self.bitwise_or()?;
            expr = Expr::BOpExpr(BOp::AndOp, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn bitwise_or(&mut self) -> Result<Expr> {
        let mut expr = self.bitwise_xor()?;

        while self.match_token(&Token::BitOr) {
            let right = self.bitwise_xor()?;
            expr = Expr::BOpExpr(BOp::BitOrOp, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn bitwise_xor(&mut self) -> Result<Expr> {
        let mut expr = self.bitwise_and()?;

        while self.match_token(&Token::BitXor) {
            let right = self.bitwise_and()?;
            expr = Expr::BOpExpr(BOp::BitXorOp, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn bitwise_and(&mut self) -> Result<Expr> {
        let mut expr = self.equality()?;

        while self.match_token(&Token::BitAnd) {
            let right = self.equality()?;
            expr = Expr::BOpExpr(BOp::BitAndOp, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn equality(&mut self) -> Result<Expr> {
        let mut expr = self.comparison()?;

        while let Some(op) = self.match_equality_op() {
            let right = self.comparison()?;
            expr = Expr::BOpExpr(op, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn comparison(&mut self) -> Result<Expr> {
        let mut expr = self.bitwise_shift()?;

        while let Some(op) = self.match_comparison_op() {
            let right = self.bitwise_shift()?;
            expr = Expr::BOpExpr(op, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn bitwise_shift(&mut self) -> Result<Expr> {
        let mut expr = self.term()?;

        while let Some(op) = self.match_shift_op() {
            let right = self.term()?;
            expr = Expr::BOpExpr(op, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn term(&mut self) -> Result<Expr> {
        let mut expr = self.factor()?;

        while let Some(op) = self.match_term_op() {
            let right = self.factor()?;
            // Check if this is pointer arithmetic (pointer + integer)
            if matches!(op, BOp::PlusOp) {
                // We'll handle pointer arithmetic detection in the evaluator
                expr = Expr::BOpExpr(op, Box::new(expr), Box::new(right));
            } else {
                expr = Expr::BOpExpr(op, Box::new(expr), Box::new(right));
            }
        }

        Ok(expr)
    }

    fn factor(&mut self) -> Result<Expr> {
        let mut expr = self.exponent()?;

        while let Some(op) = self.match_factor_op() {
            let right = self.exponent()?;
            expr = Expr::BOpExpr(op, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn exponent(&mut self) -> Result<Expr> {
        let mut expr = self.unary()?;

        if self.match_token(&Token::Exponent) {
            let right = self.exponent()?; // Right associative
            expr = Expr::BOpExpr(BOp::ExpOp, Box::new(expr), Box::new(right));
        }

        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr> {
        if self.match_token(&Token::Not) {
            let expr = self.unary()?;
            Ok(Expr::NotExpr(Box::new(expr)))
        } else if self.match_token(&Token::Minus) {
            let expr = self.unary()?;
            Ok(Expr::NegExpr(Box::new(expr)))
        } else if self.match_token(&Token::BitNot) {
            let expr = self.unary()?;
            Ok(Expr::BitNotExpr(Box::new(expr)))
        } else if self.match_token(&Token::Multiply) {
            // Dereference operator
            let expr = self.unary()?;
            Ok(Expr::DerefExpr(Box::new(expr)))
        } else if self.match_token(&Token::BitAnd) {
            // Address-of operator
            let expr = self.unary()?;
            Ok(Expr::AddressOfExpr(Box::new(expr)))
        } else {
            self.call()
        }
    }

    fn call(&mut self) -> Result<Expr> {
        let mut expr = self.primary()?;

        loop {
            if self.match_token(&Token::LeftParen) {
                // Handle function calls with multiple arguments
                let mut args = Vec::new();

                if !self.check(&Token::RightParen) {
                    loop {
                        args.push(self.expression()?);
                        if !self.match_token(&Token::Comma) {
                            break;
                        }
                    }
                }

                self.consume(&Token::RightParen)?;

                // Keep the argument list as written, so f((1, 2)) passes one tuple
                // and f(1, 2) passes two arguments.
                expr = Expr::ApplyExpr(Box::new(expr), args);
            } else if self.match_token(&Token::LeftBracket) {
                // Postfix indexing: a[i]
                let index = self.expression()?;
                self.consume(&Token::RightBracket)?;
                expr = Expr::IndexExpr(Box::new(expr), Box::new(index));
            } else if self.match_token(&Token::Dot) {
                // Tuple access by position: t.0
                if let Token::Int(position) = *self.peek() {
                    self.advance();
                    let position = usize::try_from(position)
                        .map_err(|_| self.error("Tuple index must not be negative"))?;
                    expr = Expr::TupleAccessExpr(Box::new(expr), position);
                    continue;
                }
                let method_name = self.consume_identifier()?;
                if method_name == "len" {
                    expr = Expr::ArrayLenExpr(Box::new(expr));
                } else if method_name == "sum" {
                    expr = Expr::SumExpr(Box::new(expr));
                } else if self.match_token(&Token::LeftParen) {
                    // Handle method calls with multiple arguments
                    let mut args = Vec::new();

                    if !self.check(&Token::RightParen) {
                        loop {
                            args.push(self.expression()?);
                            if !self.match_token(&Token::Comma) {
                                break;
                            }
                        }
                    }

                    self.consume(&Token::RightParen)?;

                    // Check if this is a data structure method call or regular method call
                    if self.is_data_structure_method(&method_name) {
                        expr = Expr::DataStructureMethodCall(Box::new(expr), method_name, args);
                    } else if args.len() == 1 {
                        // Traditional single-argument method call
                        expr = Expr::MethodCallExpr(Box::new(expr), method_name, Box::new(args[0].clone()));
                    } else if args.is_empty() {
                        // Zero-argument method call - use NullExpr as placeholder argument
                        expr = Expr::MethodCallExpr(Box::new(expr), method_name, Box::new(Expr::NullExpr));
                    } else {
                        // Multiple arguments are passed as a tuple, like function calls
                        expr = Expr::MethodCallExpr(Box::new(expr), method_name, Box::new(Expr::TupleExpr(args)));
                    }
                } else {
                    expr = Expr::FieldAccessExpr(Box::new(expr), method_name);
                }
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn is_data_structure_method(&self, method_name: &str) -> bool {
        matches!(method_name,
            "push" | "pop" | "get" | "set" | "add" | "contains" | "remove" |
            "put" | "containsKey" | "enqueue" | "dequeue" | "front" | "peek" |
            "prepend" | "head" | "size" | "isEmpty"
        )
    }

    fn primary(&mut self) -> Result<Expr> {
        let token = self.advance().clone();

        match token {
            Token::Int(i) => Ok(Expr::IntExpr(i)),
            Token::Real(r) => Ok(Expr::RealExpr(r)),
            Token::Bool(b) => Ok(Expr::BoolExpr(b)),
            Token::String(s) => Ok(Expr::StringExpr(s)),
            Token::Null => Ok(Expr::NullExpr),
            Token::NullPtr => Ok(Expr::VarExpr("nullptr".to_string())),
            Token::Identifier(name) | Token::ClassName(name) => {
                if self.match_token(&Token::Arrow) {
                    // Arrow function
                    let body = self.expression()?;
                    Ok(Expr::FuncExpr(name, Box::new(body)))
                } else {
                    Ok(Expr::VarExpr(name))
                }
            }
            // Built-in constants are prelude variables, so a program can shadow them.
            Token::E | Token::Pi | Token::Phi | Token::Avogadro => {
                Ok(Expr::VarExpr(token_as_name(&token).unwrap()))
            }
            Token::This => Ok(Expr::ThisExpr),

            // Built-in functions
            Token::Print => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::PrintExpr(Box::new(expr)))
            }
            Token::ToString => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::ToStringExpr(Box::new(expr)))
            }
            Token::TypeOf => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::TypeOfExpr(Box::new(expr)))
            }
            Token::MathSqrt => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::SqrtExpr(Box::new(expr)))
            }
            Token::ToBinary => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::ToBinaryExpr(Box::new(expr)))
            }
            Token::ToHex => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::ToHexExpr(Box::new(expr)))
            }
            Token::ToDecimal => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::ToDecimalExpr(Box::new(expr)))
            }

            Token::Err => {
                self.consume(&Token::LeftParen)?;
                let msg = match self.advance().clone() {
                    Token::String(s) => s,
                    _ => return Err(self.error_prev("Expected string literal after 'err'")),
                };
                self.consume(&Token::RightParen)?;
                Ok(Expr::ErrorExpr(msg))
            }
            Token::IsErr => {
                self.consume(&Token::LeftParen)?;
                let expr = self.expression()?;
                self.consume(&Token::RightParen)?;
                Ok(Expr::IsErrorExpr(Box::new(expr)))
            }

            // Control structures
            Token::If => self.if_expression(),
            Token::Match => self.match_expression(),
            Token::For => self.for_expression_or_while(),
            Token::Function => self.function_expression(),
            Token::New => self.new_expression(),

            // Grouping and arrays
            Token::LeftParen => {
                if self.is_lambda() {
                    // Multi-parameter lambda: (x, y) => x + y
                    self.multi_param_lambda()
                } else if self.is_tuple() {
                    self.tuple_expression()
                } else {
                    let expr = self.expression()?;
                    self.consume(&Token::RightParen)?;
                    Ok(expr)
                }
            }
            Token::LeftBracket => self.array_expression(),

            // Data structure constructors
            Token::ArrayListType => self.arraylist_expression(),
            Token::SetType => self.set_expression(),
            Token::MapType => self.map_expression(),
            Token::StackType => self.stack_expression(),
            Token::QueueType => self.queue_expression(),
            Token::LinkedListType => self.linkedlist_expression(),

            _ => Err(self.error_prev(&format!("Unexpected token: {:?}", token))),
        }
    }

    fn if_expression(&mut self) -> Result<Expr> {
        let condition = self.expression()?;
        let then_expr = self.block()?;
        // `else` is optional (a missing branch yields null); `else if` chains.
        let else_expr = if self.match_token(&Token::Else) {
            if self.match_token(&Token::If) {
                self.if_expression()?
            } else {
                self.block()?
            }
        } else {
            Expr::NullExpr
        };

        Ok(Expr::IfExpr(
            Box::new(condition),
            Box::new(then_expr),
            Box::new(else_expr),
        ))
    }

    fn match_expression(&mut self) -> Result<Expr> {
        let expr = self.expression()?;
        self.consume(&Token::LeftBrace)?;
        let cases = self.match_cases()?;
        self.consume(&Token::RightBrace)?;

        Ok(Expr::MatchExpr(Box::new(expr), cases))
    }

    fn match_cases(&mut self) -> Result<Vec<MatchCase>> {
        let mut cases = Vec::new();

        while !self.check(&Token::RightBrace) && !self.is_at_end() {
            let pattern = self.pattern()?;
            self.consume(&Token::Arrow)?;
            let expr = self.expression()?;
            cases.push((pattern, expr));

            // Optional comma - continue parsing regardless
            self.match_token(&Token::Comma);
        }

        Ok(cases)
    }

    fn pattern(&mut self) -> Result<Pattern> {
        let base_pattern = self.base_pattern()?;

        // Check for guard pattern: pattern if condition
        if self.match_token(&Token::If) {
            let guard_condition = self.expression()?;
            Ok(Pattern::GuardPat(Box::new(base_pattern), Box::new(guard_condition)))
        } else {
            Ok(base_pattern)
        }
    }

    fn base_pattern(&mut self) -> Result<Pattern> {
        let token = self.advance().clone();

        match token {
            Token::Int(i) => {
                // Check if this is a range pattern
                if self.match_token(&Token::Dot) && self.match_token(&Token::Dot) {
                    if let Token::Int(end) = self.advance().clone() {
                        Ok(Pattern::RangePat(i, end))
                    } else {
                        Err(self.error_prev("Expected integer after '..' in range pattern"))
                    }
                } else {
                    Ok(Pattern::LitPat(Literal::IntLit(i)))
                }
            }
            Token::Real(r) => Ok(Pattern::LitPat(Literal::RealLit(r))),
            Token::Bool(b) => Ok(Pattern::LitPat(Literal::BoolLit(b))),
            Token::String(s) => Ok(Pattern::LitPat(Literal::StringLit(s))),
            Token::Null => Ok(Pattern::LitPat(Literal::NullLit)),
            Token::Identifier(name) => Ok(Pattern::VarPat(name)),
            Token::ClassName(name) => Ok(Pattern::VarPat(name)),
            Token::Wildcard => Ok(Pattern::WildcardPat),
            Token::LeftBracket => {
                let mut patterns = Vec::new();

                if !self.check(&Token::RightBracket) {
                    loop {
                        patterns.push(self.base_pattern()?);
                        if !self.match_token(&Token::Comma) {
                            break;
                        }
                    }
                }

                self.consume(&Token::RightBracket)?;
                Ok(Pattern::ArrayPat(patterns))
            }
            Token::LeftParen => {
                // Try to parse as tuple pattern first
                let first_pattern = self.base_pattern()?;

                if self.match_token(&Token::Comma) {
                    // This is a tuple pattern
                    let mut patterns = vec![first_pattern];
                    loop {
                        patterns.push(self.base_pattern()?);
                        if !self.match_token(&Token::Comma) {
                            break;
                        }
                    }
                    self.consume(&Token::RightParen)?;
                    Ok(Pattern::TuplePat(patterns))
                } else {
                    // This is a grouped pattern
                    self.consume(&Token::RightParen)?;
                    Ok(first_pattern)
                }
            }
            _ => Err(self.error_prev(&format!("Invalid pattern: {:?}", token))),
        }
    }

    fn is_tuple_pattern(&self) -> bool {
        // Look ahead to see if this is a tuple pattern (has comma before closing paren)
        let mut lookahead = self.current;
        let mut paren_count = 1;

        while lookahead < self.tokens.len() && paren_count > 0 {
            match &self.tokens[lookahead] {
                Token::LeftParen => paren_count += 1,
                Token::RightParen => {
                    paren_count -= 1;
                    if paren_count == 0 {
                        // Reached the end without finding a comma at the top level
                        return false;
                    }
                }
                Token::Comma if paren_count == 1 => return true,
                _ => {}
            }
            lookahead += 1;
        }

        false
    }

    fn for_expression_or_while(&mut self) -> Result<Expr> {
        // Check if this is a for-in expression or a while-like expression
        if self.peek_for_in() {
            // for var in expr { ... }
            let var = self.consume_identifier()?;
            self.consume(&Token::In)?;
            let array_expr = self.expression()?;
            self.consume(&Token::LeftBrace)?;
            let body_expr = self.expression()?;
            self.consume(&Token::RightBrace)?;

            Ok(Expr::ForInExpr(var, Box::new(array_expr), Box::new(body_expr)))
        } else {
            // for condition { ... } (while-like expression)
            let condition = self.expression()?;
            self.consume(&Token::LeftBrace)?;
            let body = self.expression()?;
            self.consume(&Token::RightBrace)?;

            Ok(Expr::WhileExpr(Box::new(condition), Box::new(body)))
        }
    }

    fn function_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftParen)?;
        let param = self.consume_identifier()?;
        self.consume(&Token::RightParen)?;
        self.consume(&Token::LeftBrace)?;
        self.consume(&Token::Return)?;
        let body = self.expression()?;
        self.consume(&Token::RightBrace)?;

        Ok(Expr::FunctionExpr(param, Box::new(body)))
    }

    fn new_expression(&mut self) -> Result<Expr> {
        let class_name = self.consume_class_name()?;
        self.consume(&Token::LeftParen)?;
        let args = self.expression_list()?;
        self.consume(&Token::RightParen)?;

        Ok(Expr::NewExpr(class_name, args))
    }

    fn array_expression(&mut self) -> Result<Expr> {
        let elements = self.expression_list()?;
        self.consume(&Token::RightBracket)?;
        Ok(Expr::ArrayExpr(elements))
    }

    fn tuple_expression(&mut self) -> Result<Expr> {
        let mut exprs = Vec::new();
        exprs.push(self.expression()?);

        self.consume(&Token::Comma)?;
        loop {
            exprs.push(self.expression()?);
            if !self.match_token(&Token::Comma) {
                break;
            }
        }

        self.consume(&Token::RightParen)?;
        Ok(Expr::TupleExpr(exprs))
    }

    fn expression_list(&mut self) -> Result<Vec<Expr>> {
        let mut exprs = Vec::new();

        if !self.check(&Token::RightParen) && !self.check(&Token::RightBracket) {
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        Ok(exprs)
    }

    fn parse_type(&mut self) -> Result<Type> {
        let token = self.advance().clone();

        let base_type = match token {
            Token::IntType => Type::IntType,
            Token::BoolType => Type::BoolType,
            Token::StringType => Type::StringType,
            Token::Identifier(name) => {
                // Generic type parameter (e.g., T, U, V)
                if name.chars().next().unwrap().is_uppercase() && name.len() == 1 {
                    Type::GenericType(name)
                } else {
                    return Err(self.error_prev(&format!("Unknown type: {}", name)));
                }
            }
            Token::LeftParen => {
                // Tuple type: (int, string)
                let mut types = Vec::new();
                if !self.check(&Token::RightParen) {
                    loop {
                        types.push(self.parse_type()?);
                        if !self.match_token(&Token::Comma) {
                            break;
                        }
                    }
                }
                self.consume(&Token::RightParen)?;
                Type::TupleType(types)
            }
            Token::Multiply => {
                // Pointer type (*T)
                let inner_type = self.parse_type()?;
                return Ok(Type::PointerType(Box::new(inner_type)));
            }
            Token::ArrayListType => {
                self.consume(&Token::Less)?;
                let inner_type = self.parse_type()?;
                self.consume(&Token::Greater)?;
                return Ok(Type::ArrayListType(Box::new(inner_type)));
            }
            Token::SetType => {
                self.consume(&Token::Less)?;
                let inner_type = self.parse_type()?;
                self.consume(&Token::Greater)?;
                return Ok(Type::SetType(Box::new(inner_type)));
            }
            Token::MapType => {
                self.consume(&Token::Less)?;
                let key_type = self.parse_type()?;
                self.consume(&Token::Comma)?;
                let value_type = self.parse_type()?;
                self.consume(&Token::Greater)?;
                return Ok(Type::MapType(Box::new(key_type), Box::new(value_type)));
            }
            Token::StackType => {
                self.consume(&Token::Less)?;
                let inner_type = self.parse_type()?;
                self.consume(&Token::Greater)?;
                return Ok(Type::StackType(Box::new(inner_type)));
            }
            Token::QueueType => {
                self.consume(&Token::Less)?;
                let inner_type = self.parse_type()?;
                self.consume(&Token::Greater)?;
                return Ok(Type::QueueType(Box::new(inner_type)));
            }
            Token::LinkedListType => {
                self.consume(&Token::Less)?;
                let inner_type = self.parse_type()?;
                self.consume(&Token::Greater)?;
                return Ok(Type::LinkedListType(Box::new(inner_type)));
            }
            _ => return Err(self.error_prev("Expected type")),
        };

        if self.match_token(&Token::LeftBracket) {
            self.consume(&Token::RightBracket)?;
            Ok(Type::ArrayType(Box::new(base_type)))
        } else {
            Ok(base_type)
        }
    }

    // Helper methods
    fn match_equality_op(&mut self) -> Option<BOp> {
        match self.peek() {
            Token::Equal => { self.advance(); Some(BOp::EqOp) }
            Token::NotEqual => { self.advance(); Some(BOp::NeqOp) }
            _ => None,
        }
    }

    fn match_comparison_op(&mut self) -> Option<BOp> {
        match self.peek() {
            Token::Greater => { self.advance(); Some(BOp::GtOp) }
            Token::GreaterEqual => { self.advance(); Some(BOp::GeqOp) }
            Token::Less => { self.advance(); Some(BOp::LtOp) }
            Token::LessEqual => { self.advance(); Some(BOp::LeqOp) }
            _ => None,
        }
    }

    fn match_shift_op(&mut self) -> Option<BOp> {
        match self.peek() {
            Token::BitLeft => { self.advance(); Some(BOp::BitLeftOp) }
            Token::BitRight => { self.advance(); Some(BOp::BitRightOp) }
            _ => None,
        }
    }

    fn match_term_op(&mut self) -> Option<BOp> {
        match self.peek() {
            Token::Plus => { self.advance(); Some(BOp::PlusOp) }
            Token::Minus => { self.advance(); Some(BOp::MinusOp) }
            _ => None,
        }
    }

    fn match_factor_op(&mut self) -> Option<BOp> {
        match self.peek() {
            Token::Multiply => { self.advance(); Some(BOp::MultOp) }
            Token::Divide => { self.advance(); Some(BOp::DivOp) }
            Token::Modulo => { self.advance(); Some(BOp::ModOp) }
            _ => None,
        }
    }

    fn compound_op_from_token(&self, token: &Token) -> Result<CompoundOp> {
        match token {
            Token::PlusAssign => Ok(CompoundOp::PlusEq),
            Token::MinusAssign => Ok(CompoundOp::MinusEq),
            Token::MultiplyAssign => Ok(CompoundOp::MultEq),
            Token::DivideAssign => Ok(CompoundOp::DivEq),
            Token::ModuloAssign => Ok(CompoundOp::ModEq),
            _ => Err(self.error_prev("Invalid compound assignment operator")),
        }
    }

    fn is_lambda(&self) -> bool {
        // Look ahead to see if this is a lambda: (params...) =>
        let mut lookahead = self.current;
        let mut paren_count = 1;

        while lookahead < self.tokens.len() && paren_count > 0 {
            match &self.tokens[lookahead] {
                Token::LeftParen => paren_count += 1,
                Token::RightParen => {
                    paren_count -= 1;
                    if paren_count == 0 {
                        // Check if next token is arrow
                        return lookahead + 1 < self.tokens.len() &&
                               matches!(self.tokens[lookahead + 1], Token::Arrow);
                    }
                }
                _ => {}
            }
            lookahead += 1;
        }

        false
    }

    fn is_tuple(&self) -> bool {
        // Look ahead to see if this is a tuple (has comma before closing paren)
        let mut lookahead = self.current;
        let mut paren_count = 1;

        while lookahead < self.tokens.len() && paren_count > 0 {
            match &self.tokens[lookahead] {
                Token::LeftParen => paren_count += 1,
                Token::RightParen => paren_count -= 1,
                Token::Comma if paren_count == 1 => return true,
                _ => {}
            }
            lookahead += 1;
        }

        false
    }

    fn multi_param_lambda(&mut self) -> Result<Expr> {
        // Parse (param1, param2, ...) => body
        let mut params = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                let param = self.consume_identifier()?;
                params.push(param);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightParen)?;
        self.consume(&Token::Arrow)?;

        let body = self.expression()?;

        // For now, create nested single-parameter functions for multi-param lambdas
        // (x, y) => x + y becomes x => y => x + y
        let mut result = body;
        for param in params.into_iter().rev() {
            result = Expr::FuncExpr(param, Box::new(result));
        }

        Ok(result)
    }

    fn consume_semicolon(&mut self) -> Result<()> {
        if self.check(&Token::Semicolon) {
            self.advance();
            Ok(())
        } else {
            Ok(()) // Semicolons are optional in many contexts
        }
    }

    fn consume_identifier(&mut self) -> Result<String> {
        let token = self.advance().clone();
        match token_as_name(&token) {
            Some(name) => Ok(name),
            None => Err(self.error_prev(&format!("Expected identifier, got {:?}", token))),
        }
    }

    fn consume_class_name(&mut self) -> Result<String> {
        match self.advance().clone() {
            Token::ClassName(name) => Ok(name),
            Token::Identifier(name) => Ok(name), // Allow lowercase for now
            token => Err(self.error_prev(&format!("Expected class name, got {:?}", token))),
        }
    }

    fn match_token(&mut self, expected: &Token) -> bool {
        if self.check(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn match_identifier(&mut self, expected: &str) -> bool {
        if let Token::Identifier(name) = self.peek() {
            if name == expected {
                self.advance();
                return true;
            }
        }
        false
    }

    fn check(&self, token: &Token) -> bool {
        if self.is_at_end() {
            false
        } else {
            std::mem::discriminant(self.peek()) == std::mem::discriminant(token) ||
            self.peek() == token
        }
    }

    fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.tokens.len() || matches!(self.peek(), Token::Eof)
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.current).unwrap_or(&Token::Eof)
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.current - 1]
    }

    fn consume(&mut self, expected: &Token) -> Result<()> {
        if self.check(expected) {
            self.advance();
            Ok(())
        } else {
            Err(self.error(&format!("Expected {:?}, got {:?}", expected, self.peek())))
        }
    }

    /// An error at the token about to be read.
    fn error(&self, message: &str) -> CarbonError {
        self.error_at(self.current, message)
    }

    /// An error at the token just consumed.
    fn error_prev(&self, message: &str) -> CarbonError {
        self.error_at(self.current.saturating_sub(1), message)
    }

    fn error_at(&self, index: usize, message: &str) -> CarbonError {
        let (line, column) = self.positions.get(index)
            .or_else(|| self.positions.last())
            .copied()
            .unwrap_or((1, 1));
        CarbonError::parser_error(message, line, column)
    }

    // Data structure parsing methods
    fn arraylist_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBracket)?;
        let mut exprs = Vec::new();

        if !self.check(&Token::RightBracket) {
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightBracket)?;
        Ok(Expr::ArrayListExpr(exprs))
    }

    fn set_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBrace)?;
        let mut exprs = Vec::new();

        if !self.check(&Token::RightBrace) {
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightBrace)?;
        Ok(Expr::SetExpr(exprs))
    }

    fn map_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBrace)?;
        let mut pairs = Vec::new();

        if !self.check(&Token::RightBrace) {
            loop {
                let key = self.expression()?;
                self.consume(&Token::Colon)?;
                let value = self.expression()?;
                pairs.push((key, value));

                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightBrace)?;
        Ok(Expr::MapExpr(pairs))
    }

    fn stack_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBracket)?;
        let mut exprs = Vec::new();

        if !self.check(&Token::RightBracket) {
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightBracket)?;
        Ok(Expr::StackExpr(exprs))
    }

    fn queue_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBracket)?;
        let mut exprs = Vec::new();

        if !self.check(&Token::RightBracket) {
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightBracket)?;
        Ok(Expr::QueueExpr(exprs))
    }

    fn linkedlist_expression(&mut self) -> Result<Expr> {
        self.consume(&Token::LeftBracket)?;
        let mut exprs = Vec::new();

        if !self.check(&Token::RightBracket) {
            loop {
                exprs.push(self.expression()?);
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }

        self.consume(&Token::RightBracket)?;
        Ok(Expr::LinkedListExpr(exprs))
    }
}
