use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::rc::Rc;
use crate::ast::{Statement, Expr, BOp, CompoundOp, ClassName, ClassMember, MatchCase, Pattern, Type};
use crate::value::{Value, Environment, Env, ClassDef, LinkedListNode, ObjectFields, Ref, Slot};
use crate::error::{CarbonError, Result};

pub struct Context {
    /// The current scope. Function calls, method calls and match arms run in a
    /// child scope and restore this afterwards.
    pub env: Env,
    pub classes: HashMap<ClassName, ClassDef>,
}

impl Context {
    pub fn new() -> Self {
        let mut context = Self {
            env: Env::new(),
            classes: HashMap::new(),
        };

        // Initialize with built-in higher order functions
        context.init_global_functions();
        context
    }

    /// Helper method to register multiple builtin functions at once
    fn register_builtin_functions(&mut self, functions: &[&str]) {
        for &func_name in functions {
            self.env.insert(func_name.to_string(), Value::BuiltinFunction(func_name.to_string()));
        }
    }

    fn init_global_functions(&mut self) {
        // Core higher-order functions
        self.register_builtin_functions(&[
            "map", "filter", "fold", "reduce", "forEach", "find", "any", "some", "all", "every",
            "compose", "zip"
        ]);

        // Advanced higher-order functions
        self.register_builtin_functions(&[
            "flatMap", "partition", "groupBy", "take", "drop", "reverse", "sort", "unique",
            "zipWith", "scan", "concatMap", "chunk", "window", "intercalate", "transpose",
            "max", "min", "count", "sum", "product", "head", "tail", "init", "last",
            "repeat", "range", "intersperse", "sortBy", "nub"
        ]);

        // Math functions
        self.register_builtin_functions(&[
            "abs", "floor", "ceil", "round", "sqrt", "pow", "sin", "cos", "tan",
            "log", "log10", "exp"
        ]);

        // String functions
        self.register_builtin_functions(&[
            "length", "toUpperCase", "toLowerCase", "trim", "split", "join", "substring",
            "indexOf", "replace", "startsWith", "endsWith"
        ]);

        // Array utility functions
        self.register_builtin_functions(&[
            "empty", "concat", "flatten", "includes", "slice"
        ]);

        // Type checking functions
        self.register_builtin_functions(&[
            "isNumber", "isString", "isBool", "isArray", "isFunction", "isNull", "isObject"
        ]);

        // Random functions
        self.register_builtin_functions(&[
            "random", "randomInt"
        ]);

        // Conversion functions
        self.register_builtin_functions(&[

            "toInt", "toFloat", "toBool"
        ]);

        // Initialize mathematical constants
        self.init_mathematical_constants();
    }

    /// Helper method to register mathematical constants
    fn init_mathematical_constants(&mut self) {
        self.env.insert("PI".to_string(), Value::Real(std::f64::consts::PI));
        self.env.insert("E".to_string(), Value::Real(std::f64::consts::E));
        self.env.insert("PHI".to_string(), Value::Real(1.618033988749894)); // Golden ratio
        self.env.insert("AVOGADRO".to_string(), Value::Real(6.02214076e23));
        self.env.insert("nullptr".to_string(), Value::NullPointer);
    }
}

pub struct Evaluator;

impl Evaluator {
    pub fn new() -> Self {
        Self
    }

    pub fn eval_statement(&mut self, context: &mut Context, stmt: Statement) -> Result<Option<Value>> {
        match stmt {
            Statement::ExprStmt(expr) => {
                // An assignment statement, like `let`, produces no value to echo
                let is_assignment = matches!(expr, Expr::AssignExpr(..));
                let value = self.eval_expr(context, expr)?;
                Ok(Some(if is_assignment { Value::Null } else { value }))
            }
            Statement::LetStmt(var, expr) | Statement::VarStmt(var, expr) => {
                Self::check_not_const(context, &var)?;
                let value = self.eval_expr(context, expr)?;
                context.env.insert(var, value);
                Ok(Some(Value::Null))
            }
            Statement::ConstStmt(var, expr) => {
                Self::check_not_const(context, &var)?;
                let value = self.eval_expr(context, expr)?;
                context.env.insert_const(var, value);
                Ok(Some(Value::Null))
            }
            Statement::TypedVarStmt(ty, var, expr) | Statement::TypedLetStmt(ty, var, expr) => {
                Self::check_not_const(context, &var)?;
                let value = self.eval_expr(context, expr)?;
                // An error value (from err(...)) may stand in for any type; check it with isErr.
                if !value.is_error() && !value_matches_type(&value, &ty) {
                    return Err(CarbonError::type_error(&format!(
                        "variable '{}' is declared as {} but was given {}",
                        var, ty, describe_value_type(&value)
                    )));
                }
                context.env.insert(var, value);
                Ok(Some(Value::Null))
            }
            Statement::FnDeclStmt(name, params, return_type, statements, return_expr) => {
                Self::check_not_const(context, &name)?;
                let func = Value::TypedFunction {
                    env: context.env.clone(),
                    params,
                    return_type,
                    statements,
                    return_expr: Box::new(return_expr),
                };
                context.env.insert(name, func);
                Ok(Some(Value::Null))
            }
            Statement::ClassStmt(class_name, parent_class, members) => {
                let mut fields = Vec::new();
                let mut methods = Vec::new();
                let mut method_scopes = HashMap::new();

                // Inherit from parent class if specified
                if let Some(parent_name) = &parent_class {
                    if let Some(parent_def) = context.classes.get(parent_name) {
                        fields.extend(parent_def.fields.clone());
                        methods.extend(parent_def.methods.clone());
                        method_scopes.extend(parent_def.method_scopes.clone());
                    } else {
                        return Err(CarbonError::runtime_error(&format!("Parent class '{}' not found", parent_name)));
                    }
                }

                for member in members {
                    match member {
                        ClassMember::FieldDecl(field_name) => {
                            fields.push(field_name);
                        }
                        ClassMember::MethodDecl(method_name, param, expr) => {
                            method_scopes.insert(method_name.clone(), context.env.clone());
                            // Override parent methods if they exist
                            if let Some(pos) = methods.iter().position(|(name, _, _)| name == &method_name) {
                                methods[pos] = (method_name, param, expr);
                            } else {
                                methods.push((method_name, param, expr));
                            }
                        }
                    }
                }

                // Generate automatic getters, setters, and init method
                self.generate_automatic_methods(&fields, &mut methods);

                // Generated methods only use `this` and their parameter; give any
                // method without a scope yet this class's declaring scope
                for (method_name, _, _) in &methods {
                    method_scopes.entry(method_name.clone()).or_insert_with(|| context.env.clone());
                }

                let class_def = ClassDef { fields, methods, method_scopes };
                context.classes.insert(class_name, class_def);
                Ok(Some(Value::Null))
            }
            Statement::ForInStmt(var, array_expr, statements) => {
                Self::check_not_const(context, &var)?;
                let array_value = self.eval_expr(context, array_expr)?;
                match array_value {
                    Value::Array(values) => {
                        let mut last_value = Value::Null;
                        for value in values {
                            let iteration_env = context.env.child();
                            iteration_env.insert(var.clone(), value);
                            self.eval_loop_body(context, iteration_env, &statements, &mut last_value)?;
                        }
                        Ok(Some(last_value))
                    }
                    _ => Err(CarbonError::type_error(
                        "for-in loop requires an array",
                    )),
                }
            }
            Statement::WhileStmt(condition, statements) => {
                let mut last_value = Value::Null;
                loop {
                    let cond_val = self.eval_expr(context, condition.clone())?;
                    if !cond_val.is_truthy() {
                        break;
                    }
                    let iteration_env = context.env.child();
                    self.eval_loop_body(context, iteration_env, &statements, &mut last_value)?;
                }
                Ok(Some(last_value))
            }
            Statement::DoWhileStmt(statements, condition) => {
                let mut last_value = Value::Null;
                loop {
                    // Execute the body first (at least once)
                    let iteration_env = context.env.child();
                    self.eval_loop_body(context, iteration_env, &statements, &mut last_value)?;
                    // Then check the condition
                    let cond_val = self.eval_expr(context, condition.clone())?;
                    if !cond_val.is_truthy() {
                        break;
                    }
                }
                Ok(Some(last_value))
            }
            Statement::CompoundAssignStmt(var, op, expr) => {
                let current = context.env.get(&var)
                    .ok_or_else(|| CarbonError::undefined_variable(&var))?;
                Self::check_not_const(context, &var)?;
                let right = self.eval_expr(context, expr)?;
                let result = self.eval_compound_assignment(op, current, right)?;
                context.env.assign(&var, result.clone());
                Ok(Some(result))
            }
            Statement::IncrementStmt(var) => {
                let current = context.env.get(&var)
                    .ok_or_else(|| CarbonError::undefined_variable(&var))?;
                Self::check_not_const(context, &var)?;
                let result = self.eval_increment(current)?;
                context.env.assign(&var, result.clone());
                Ok(Some(result))
            }
            Statement::DecrementStmt(var) => {
                let current = context.env.get(&var)
                    .ok_or_else(|| CarbonError::undefined_variable(&var))?;
                Self::check_not_const(context, &var)?;
                let result = self.eval_decrement(current)?;
                context.env.assign(&var, result.clone());
                Ok(Some(result))
            }
            Statement::PointerAssignStmt(ptr_expr, value_expr) => {
                let ptr_value = self.eval_expr(context, ptr_expr)?;
                let new_value = self.eval_expr(context, value_expr)?;
                self.eval_pointer_assignment(ptr_value, new_value)?;
                Ok(Some(Value::Null))
            }
            Statement::MultipleAssignStmt(vars, expr) => {
                let value = self.eval_expr(context, expr)?;
                match value {
                    Value::Tuple(values) => {
                        if vars.len() != values.len() {
                            return Err(CarbonError::runtime_error(&format!(
                                "Cannot assign {} values to {} variables",
                                values.len(), vars.len()
                            )));
                        }
                        for var in &vars {
                            Self::check_not_const(context, var)?;
                        }
                        for (var, val) in vars.iter().zip(values.iter()) {
                            context.env.insert(var.clone(), val.clone());
                        }
                        Ok(Some(Value::Tuple(values)))
                    }
                    _ => Err(CarbonError::type_error("Multiple assignment requires a tuple or multiple return values")),
                }
            }
            Statement::ReturnStmt(expr) => {
                let value = self.eval_expr(context, expr)?;
                // Unwinds through enclosing blocks and loops to the nearest
                // function or method call (see `catch_return`).
                Err(CarbonError::ReturnSignal(Box::new(value)))
            }
        }
    }

    /// Runs one loop iteration's statements in `iteration_env`, a fresh child
    /// scope, so `let`s stay inside the iteration and closures made in the body
    /// keep that iteration's bindings. The enclosing scope is restored even if
    /// a statement fails. Print values are printed immediately; any other
    /// statement value becomes `last_value`.
    fn eval_loop_body(
        &mut self,
        context: &mut Context,
        iteration_env: Env,
        statements: &[Statement],
        last_value: &mut Value,
    ) -> Result<()> {
        let outer_env = std::mem::replace(&mut context.env, iteration_env);
        let mut outcome = Ok(());
        for stmt in statements {
            match self.eval_statement(context, stmt.clone()) {
                Ok(Some(Value::Print(output))) => println!("{}", output),
                Ok(Some(val)) => *last_value = val,
                Ok(None) => {}
                Err(e) => {
                    outcome = Err(e);
                    break;
                }
            }
        }
        context.env = outer_env;
        outcome
    }

    /// Run a `{ ... }` block in a new child scope. Its value is that of its
    /// last statement if it is an expression statement, else null. Names the
    /// block declares stay local to it; updates to outer variables persist
    /// (they resolve to the outer cells through the scope chain).
    fn exec_block(&mut self, context: &mut Context, statements: &[Statement]) -> Result<Value> {
        let block_env = context.env.child();
        let outer_env = std::mem::replace(&mut context.env, block_env);
        let mut result = Ok(Value::Null);
        for (i, stmt) in statements.iter().enumerate() {
            match self.eval_statement(context, stmt.clone()) {
                Ok(value) => {
                    if i + 1 == statements.len() && matches!(stmt, Statement::ExprStmt(_)) {
                        result = Ok(value.unwrap_or(Value::Null));
                    }
                }
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        context.env = outer_env;
        result
    }

    /// Bind call arguments to parameter names: several arguments arrive as a
    /// tuple, none as null.
    fn bind_args(env: &Env, params: &[String], arg: Value) -> Result<()> {
        match (params.len(), arg) {
            (0, Value::Null) => Ok(()),
            (1, arg) => {
                env.insert(params[0].clone(), arg);
                Ok(())
            }
            (n, Value::Tuple(args)) if n > 1 => {
                if args.len() != n {
                    return Err(CarbonError::arity_mismatch(n, args.len()));
                }
                for (name, value) in params.iter().zip(args) {
                    env.insert(name.clone(), value);
                }
                Ok(())
            }
            (n, Value::Null) => Err(CarbonError::arity_mismatch(n, 0)),
            (n, _) => Err(CarbonError::arity_mismatch(n, 1)),
        }
    }

    /// `collection[index]` for arrays, array lists, tuples, strings and maps.
    fn eval_index(&self, collection: Value, index: Value) -> Result<Value> {
        fn position(index: &Value, length: usize) -> Result<usize> {
            let i = match index {
                Value::Int(i) => *i,
                other => {
                    return Err(CarbonError::type_error(&format!(
                        "Index must be an int, got {}", other.type_name()
                    )))
                }
            };
            if i < 0 || i as usize >= length {
                return Err(CarbonError::runtime_error(&format!(
                    "Index {} out of bounds for length {}", i, length
                )));
            }
            Ok(i as usize)
        }
        match collection {
            Value::Array(items) | Value::ArrayList(items) | Value::Tuple(items) => {
                let i = position(&index, items.len())?;
                Ok(items[i].clone())
            }
            Value::String(s) => {
                let chars: Vec<char> = s.chars().collect();
                let i = position(&index, chars.len())?;
                Ok(Value::String(chars[i].to_string()))
            }
            Value::Map(_) => Ok(collection.map_get(&index)?.unwrap_or(Value::Null)),
            other => Err(CarbonError::type_error(&format!("Cannot index into {}", other.type_name()))),
        }
    }

    /// Turn a `return` signal raised inside a function or method body into
    /// that call's value.
    fn catch_return(result: Result<Value>) -> Result<Value> {
        match result {
            Err(CarbonError::ReturnSignal(value)) => Ok(*value),
            other => other,
        }
    }

    /// Helper method to handle builtin implementation functions
    /// Uses a macro-based approach to eliminate repetition
    fn try_builtin_implementation(&mut self, name: &str, context: &mut Context) -> Result<Option<Value>> {
        macro_rules! builtin_dispatch {
            ($($builtin_name:literal => $method_name:ident),* $(,)?) => {
                match name {
                    $(
                        $builtin_name => Some(self.$method_name(context)?),
                    )*
                    _ => None,
                }
            };
        }

        let result = builtin_dispatch! {
            // Core higher-order functions
            "__builtin_map_implementation" => builtin_map_implementation,
            "__builtin_filter_implementation" => builtin_filter_implementation,
            "__builtin_fold_implementation" => builtin_fold_implementation,
            "__builtin_foreach_implementation" => builtin_foreach_implementation,
            "__builtin_find_implementation" => builtin_find_implementation,
            "__builtin_any_implementation" => builtin_any_implementation,
            "__builtin_all_implementation" => builtin_all_implementation,
            "__builtin_compose_implementation" => builtin_compose_implementation,
            "__builtin_zip_implementation" => builtin_zip_implementation,


            // Advanced higher-order functions
            "__builtin_flatmap_implementation" => builtin_flatmap_implementation,
            "__builtin_partition_implementation" => builtin_partition_implementation,
            "__builtin_groupby_implementation" => builtin_groupby_implementation,
            "__builtin_take_implementation" => builtin_take_implementation,
            "__builtin_drop_implementation" => builtin_drop_implementation,
            "__builtin_reverse_implementation" => builtin_reverse_implementation,
            "__builtin_sort_implementation" => builtin_sort_implementation,
            "__builtin_unique_implementation" => builtin_unique_implementation,
            "__builtin_zipwith_implementation" => builtin_zipwith_implementation,
            "__builtin_scan_implementation" => builtin_scan_implementation,
            "__builtin_concatmap_implementation" => builtin_concatmap_implementation,
            "__builtin_chunk_implementation" => builtin_chunk_implementation,
            "__builtin_window_implementation" => builtin_window_implementation,
            "__builtin_intercalate_implementation" => builtin_intercalate_implementation,
            "__builtin_transpose_implementation" => builtin_transpose_implementation,
            "__builtin_max_implementation" => builtin_max_implementation,
            "__builtin_min_implementation" => builtin_min_implementation,
            "__builtin_count_implementation" => builtin_count_implementation,
            "__builtin_sum_implementation" => builtin_sum_implementation,
            "__builtin_product_implementation" => builtin_product_implementation,
            "__builtin_head_implementation" => builtin_head_implementation,
            "__builtin_tail_implementation" => builtin_tail_implementation,
            "__builtin_init_implementation" => builtin_init_implementation,
            "__builtin_last_implementation" => builtin_last_implementation,
            "__builtin_repeat_implementation" => builtin_repeat_implementation,
            "__builtin_range_implementation" => builtin_range_implementation,
            "__builtin_intersperse_implementation" => builtin_intersperse_implementation,
            "__builtin_sortby_implementation" => builtin_sortby_implementation,
            "__builtin_nub_implementation" => builtin_nub_implementation,

            // Math and utility functions
            "__builtin_pow_implementation" => builtin_pow_implementation,
            "__builtin_split_implementation" => builtin_split_implementation,
            "__builtin_join_implementation" => builtin_join_implementation,
            "__builtin_substring_implementation" => builtin_substring_implementation,
            "__builtin_indexof_implementation" => builtin_indexof_implementation,
            "__builtin_replace_implementation" => builtin_replace_implementation,
            "__builtin_startswith_implementation" => builtin_startswith_implementation,
            "__builtin_endswith_implementation" => builtin_endswith_implementation,
            "__builtin_concat_implementation" => builtin_concat_implementation,
            "__builtin_includes_implementation" => builtin_includes_implementation,
            "__builtin_slice_implementation" => builtin_slice_implementation,
            "__builtin_randomint_implementation" => builtin_randomint_implementation,
        };

        Ok(result)
    }

    /// Helper method to evaluate a collection of expressions
    fn eval_expr_collection(&mut self, context: &mut Context, exprs: Vec<Expr>) -> Result<Vec<Value>> {
        exprs.into_iter()
            .map(|expr| self.eval_expr(context, expr))
            .collect()
    }

    /// Helper method for unary operations that evaluate an expression then apply a function
    fn eval_unary_op<F>(&mut self, context: &mut Context, expr: Expr, op: F) -> Result<Value>
    where
        F: FnOnce(Value) -> Result<Value>,
    {
        let value = self.eval_expr(context, expr)?;
        op(value)
    }

    /// Helper method for conditional expressions (if/ternary)
    fn eval_conditional(&mut self, context: &mut Context, condition: Expr, then_expr: Expr, else_expr: Expr) -> Result<Value> {
        let cond_val = self.eval_expr(context, condition)?;
        if cond_val.is_truthy() {
            self.eval_expr(context, then_expr)
        } else {
            self.eval_expr(context, else_expr)
        }
    }

    pub fn eval_expr(&mut self, context: &mut Context, expr: Expr) -> Result<Value> {
        match expr {
            Expr::IntExpr(i) => Ok(Value::Int(i)),
            Expr::RealExpr(r) => Ok(Value::Real(r)),
            Expr::BoolExpr(b) => Ok(Value::Bool(b)),
            Expr::StringExpr(s) => Ok(Value::String(s)),
            Expr::NullExpr => Ok(Value::Null),

            // Mathematical constants
            Expr::EExpr => Ok(Value::e()),
            Expr::PiExpr => Ok(Value::pi()),
            Expr::PhiExpr => Ok(Value::phi()),
            Expr::AvogadroExpr => Ok(Value::avogadro()),

            // Variables
            Expr::VarExpr(name) => {
                // Handle built-in higher order function implementations
                if let Some(result) = self.try_builtin_implementation(&name, context)? {
                    Ok(result)
                } else {
                    context.env.get(&name)
                        .ok_or_else(|| CarbonError::undefined_variable(&name))
                }
            }

            // Unary operations
            Expr::NegExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_negate(value)
            }
            Expr::NotExpr(expr) => self.eval_unary_op(context, *expr, |v| Ok(Value::Bool(!v.is_truthy()))),
            Expr::BitNotExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_bitwise_not(value)
            }
            Expr::SqrtExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_sqrt(value)
            }
            Expr::ToBinaryExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_to_binary(value)
            }
            Expr::ToHexExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_to_hex(value)
            }
            Expr::ToDecimalExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_to_decimal(value)
            }
            Expr::SumExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_sum(value)
            }
            Expr::DerefExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_dereference(value)
            }
            Expr::AddressOfExpr(expr) => {
                let slot = self.eval_place(context, *expr)?;
                Ok(Value::Pointer(Ref(slot)))
            }
            Expr::AssignExpr(target, value_expr) => {
                if let Expr::VarExpr(name) = target.as_ref() {
                    Self::check_not_const(context, name)?;
                }
                let slot = self.eval_place(context, *target)?;
                let value = self.eval_expr(context, *value_expr)?;
                *slot.borrow_mut() = value.clone();
                Ok(value)
            }
            Expr::PtrArithExpr(ptr_expr, _) | Expr::PtrIncrementExpr(ptr_expr) | Expr::PtrDecrementExpr(ptr_expr) => {
                let ptr_value = self.eval_expr(context, *ptr_expr)?;
                self.eval_pointer_arithmetic(ptr_value)
            }
            Expr::MultipleReturnExpr(exprs) => {
                let values = self.eval_expr_collection(context, exprs)?;
                Ok(Value::Tuple(values))
            }

            // Binary operations
            Expr::BOpExpr(op, left, right) => {
                let left_val = self.eval_expr(context, *left)?;
                let right_val = self.eval_expr(context, *right)?;
                self.eval_binary_op(op, left_val, right_val)
            }

            Expr::BlockExpr(statements) => self.exec_block(context, &statements),

            // Control flow
            Expr::IfExpr(condition, then_expr, else_expr) => {
                self.eval_conditional(context, *condition, *then_expr, *else_expr)
            }
            Expr::TernaryExpr(condition, then_expr, else_expr) => {
                self.eval_conditional(context, *condition, *then_expr, *else_expr)
            }

            // Arrays
            Expr::ArrayExpr(exprs) => {
                let values = self.eval_expr_collection(context, exprs)?;
                Ok(Value::Array(values))
            }
            Expr::ArrayLenExpr(expr) => {
                let value = self.eval_expr(context, *expr)?;
                match value {
                    Value::Array(ref arr) => Ok(Value::Int(arr.len() as i64)),
                    Value::ArrayList(ref list) => Ok(Value::Int(list.len() as i64)),
                    Value::String(ref s) => Ok(Value::Int(s.chars().count() as i64)),
                    _ => Err(CarbonError::type_error("'.len' can only be used on arrays, arraylists, and strings")),
                }
            }

            // Functions (both FuncExpr and FunctionExpr create the same Value::Function)
            Expr::FuncExpr(param, body) | Expr::FunctionExpr(param, body) => Ok(Value::Function {
                env: context.env.clone(),
                param,
                body,
            }),
            Expr::ApplyExpr(func_expr, arg_exprs) => {
                let func = self.eval_expr(context, *func_expr)?;
                let args = self.eval_expr_collection(context, arg_exprs)?;
                self.call_function(context, func, args)
            }

            // Built-in functions
            Expr::PrintExpr(expr) => {
                // Printing is a side effect that happens when `print` runs.
                let value = self.eval_expr(context, *expr)?;
                println!("{}", value.to_string());
                Ok(Value::Null)
            }
            Expr::IndexExpr(collection_expr, index_expr) => {
                let collection = self.eval_expr(context, *collection_expr)?;
                let index = self.eval_expr(context, *index_expr)?;
                self.eval_index(collection, index)
            }
            Expr::ToStringExpr(expr) => self.eval_unary_op(context, *expr, |v| Ok(Value::String(v.to_string()))),
            Expr::TypeOfExpr(expr) => self.eval_unary_op(context, *expr, |v| Ok(Value::String(v.type_name().to_string()))),

            // Pattern matching
            Expr::MatchExpr(expr, cases) => {
                let value = self.eval_expr(context, *expr)?;
                self.eval_match(context, value, cases)
            }

            // Error handling
            Expr::ErrorExpr(msg) => Ok(Value::Error(msg)),
            Expr::IsErrorExpr(expr) => self.eval_unary_op(context, *expr, |v| Ok(Value::Bool(v.is_error()))),

            // Tuples
            Expr::TupleExpr(exprs) => {
                let values = self.eval_expr_collection(context, exprs)?;
                Ok(Value::Tuple(values))
            }
            Expr::TupleAccessExpr(tuple_expr, index) => {
                let tuple_value = self.eval_expr(context, *tuple_expr)?;
                match tuple_value {
                    Value::Tuple(values) => {
                        if index < values.len() {
                            Ok(values[index].clone())
                        } else {
                            Err(CarbonError::runtime_error(&format!(
                                "Tuple index {} out of bounds for tuple of length {}",
                                index, values.len()
                            )))
                        }
                    }
                    _ => Err(CarbonError::type_error("Tuple access requires a tuple")),
                }
            }

            // New data structures
            Expr::ArrayListExpr(exprs) => {
                let values = self.eval_expr_collection(context, exprs)?;
                Ok(Value::ArrayList(values))
            }
            Expr::SetExpr(exprs) => {
                let mut set = HashSet::new();
                for expr in exprs {
                    let value = self.eval_expr(context, expr)?;
                    set.insert(value.to_string());
                }
                Ok(Value::Set(set))
            }
            Expr::MapExpr(pairs) => {
                let mut map = HashMap::new();
                for (key_expr, value_expr) in pairs {
                    let key = self.eval_expr(context, key_expr)?;
                    let value = self.eval_expr(context, value_expr)?;
                    map.insert(key.to_string(), value);
                }
                Ok(Value::Map(map))
            }
            Expr::StackExpr(exprs) => {
                let values = self.eval_expr_collection(context, exprs)?;
                Ok(Value::Stack(values))
            }
            Expr::QueueExpr(exprs) => {
                let mut queue = VecDeque::new();
                for expr in exprs {
                    let value = self.eval_expr(context, expr)?;
                    queue.push_back(value);
                }
                Ok(Value::Queue(queue))
            }
            Expr::LinkedListExpr(exprs) => {
                let mut list = None;
                // Build the linked list in reverse order
                for expr in exprs.into_iter().rev() {
                    let value = self.eval_expr(context, expr)?;
                    let new_node = LinkedListNode {
                        value: Box::new(value),
                        next: list.take(),
                    };
                    list = Some(Box::new(new_node));
                }
                Ok(Value::LinkedList(list))
            }
            Expr::DataStructureMethodCall(obj_expr, method_name, args) => {
                // When the receiver is a variable, field or *pointer, mutating
                // methods (push, pop, put, ...) write the result back to it.
                let place = if matches!(*obj_expr, Expr::VarExpr(_) | Expr::FieldAccessExpr(..) | Expr::DerefExpr(_)) {
                    Some(self.eval_place(context, *obj_expr.clone())?)
                } else {
                    None
                };
                let mut obj = match &place {
                    Some(slot) => slot.borrow().clone(),
                    None => self.eval_expr(context, *obj_expr)?,
                };
                let evaluated_args = self.eval_expr_collection(context, args)?;
                // A data structure is a value: re-read it now, so changes the
                // arguments made to it (`l.push(l.pop())`) are not overwritten by a
                // stale copy. An object is a reference, captured before the
                // arguments like any method call's receiver (`a.add(a = b)`).
                if let Some(slot) = &place {
                    if !matches!(obj, Value::Object { .. }) {
                        obj = slot.borrow().clone();
                    }
                }

                // A class's own method may share a name with a built-in one (e.g. `add`)
                if let Value::Object { .. } = obj {
                    let arg = match evaluated_args.len() {
                        0 => Value::Null,
                        1 => evaluated_args.into_iter().next().unwrap(),
                        _ => Value::Tuple(evaluated_args),
                    };
                    return self.call_method(context, obj, &method_name, arg);
                }

                let result = match method_name.as_str() {
                    // ArrayList methods
                    "push" if evaluated_args.len() == 1 => {
                        obj.arraylist_push(evaluated_args[0].clone())?;
                        Ok(Value::Null)
                    }
                    "pop" if evaluated_args.is_empty() => {
                        obj.arraylist_pop()
                    }
                    "get" if evaluated_args.len() == 1 => {
                        let index = evaluated_args[0].to_int()?;
                        obj.arraylist_get(index)
                    }
                    "set" if evaluated_args.len() == 2 => {
                        let index = evaluated_args[0].to_int()?;
                        obj.arraylist_set(index, evaluated_args[1].clone())?;
                        Ok(Value::Null)
                    }

                    // Set methods
                    "add" if evaluated_args.len() == 1 => {
                        let added = obj.set_add(evaluated_args[0].clone())?;
                        Ok(Value::Bool(added))
                    }
                    "contains" if evaluated_args.len() == 1 => {
                        let contains = obj.set_contains(&evaluated_args[0])?;
                        Ok(Value::Bool(contains))
                    }
                    "remove" if evaluated_args.len() == 1 => {
                        let removed = obj.set_remove(&evaluated_args[0])?;
                        Ok(Value::Bool(removed))
                    }

                    // Map methods
                    "put" if evaluated_args.len() == 2 => {
                        let old_value = obj.map_put(evaluated_args[0].clone(), evaluated_args[1].clone())?;
                        Ok(old_value.unwrap_or(Value::Null))
                    }
                    "get" if evaluated_args.len() == 1 => {
                        let value = obj.map_get(&evaluated_args[0])?;
                        Ok(value.unwrap_or(Value::Null))
                    }
                    "containsKey" if evaluated_args.len() == 1 => {
                        let contains = obj.map_contains_key(&evaluated_args[0])?;
                        Ok(Value::Bool(contains))
                    }

                    // Stack methods
                    "push" if evaluated_args.len() == 1 => {
                        obj.stack_push(evaluated_args[0].clone())?;
                        Ok(Value::Null)
                    }
                    "pop" if evaluated_args.is_empty() => {
                        obj.stack_pop()
                    }
                    "peek" if evaluated_args.is_empty() => {
                        obj.stack_peek()
                    }

                    // Queue methods
                    "enqueue" if evaluated_args.len() == 1 => {
                        obj.queue_enqueue(evaluated_args[0].clone())?;
                        Ok(Value::Null)
                    }
                    "dequeue" if evaluated_args.is_empty() => {
                        obj.queue_dequeue()
                    }
                    "front" if evaluated_args.is_empty() => {
                        obj.queue_front()
                    }

                    // LinkedList methods
                    "prepend" if evaluated_args.len() == 1 => {
                        obj.linkedlist_prepend(evaluated_args[0].clone())?;
                        Ok(Value::Null)
                    }
                    "head" if evaluated_args.is_empty() => {
                        let head = obj.linkedlist_head()?;
                        Ok(head.unwrap_or(Value::Null))
                    }

                    // Common methods
                    "size" if evaluated_args.is_empty() => {
                        let size = obj.size()?;
                        Ok(Value::Int(size))
                    }
                    "isEmpty" if evaluated_args.is_empty() => {
                        let empty = obj.is_empty()?;
                        Ok(Value::Bool(empty))
                    }

                    _ => Err(CarbonError::runtime_error(&format!(
                        "Unknown method '{}' or wrong number of arguments", method_name)))
                };

                if let (Some(slot), Ok(_)) = (&place, &result) {
                    if matches!(method_name.as_str(),
                        "push" | "pop" | "set" | "add" | "remove" | "put" | "enqueue" | "dequeue" | "prepend")
                    {
                        *slot.borrow_mut() = obj;
                    }
                }
                result
            }

            // Object-oriented features
            Expr::NewExpr(class_name, _args) => {
                let class_def = context.classes.get(&class_name)
                    .ok_or_else(|| CarbonError::undefined_class(&class_name))?
                    .clone();

                let mut method_map = HashMap::new();

                // Store methods
                for (method_name, param, expr) in &class_def.methods {
                    method_map.insert(method_name.clone(), (param.clone(), expr.clone()));
                }

                // Every field starts as null in its own storage cell
                Ok(Value::Object {
                    class_name,
                    fields: ObjectFields::new(class_def.fields.iter().cloned()),
                    methods: Rc::new(method_map),
                    method_scopes: Rc::new(class_def.method_scopes.clone()),
                })
            }
            Expr::FieldAccessExpr(object_expr, field_name) => {
                let object = self.eval_expr(context, *object_expr)?;
                match object {
                    Value::Object { fields, .. } => {
                        fields.get(&field_name)
                            .ok_or_else(|| CarbonError::runtime_error(&format!("Field '{}' not found", field_name)))
                    }
                    _ => Err(CarbonError::type_error("Field access requires an object")),
                }
            }
            Expr::MethodCallExpr(object_expr, method_name, arg_expr) => {
                let object = self.eval_expr(context, *object_expr)?;
                let arg = self.eval_expr(context, *arg_expr)?;
                self.call_method(context, object, &method_name, arg)
            }
            Expr::ThisExpr => {
                context.env.get("this")
                    .ok_or_else(|| CarbonError::runtime_error("'this' is not available in this context"))
            }

            // Loop expressions
            Expr::ForInExpr(var, array_expr, body_expr) => {
                Self::check_not_const(context, &var)?;
                let array_value = self.eval_expr(context, *array_expr)?;
                match array_value {
                    Value::Array(values) => {
                        let mut last_value = Value::Null;
                        for value in values {
                            let iteration_env = context.env.child();
                            iteration_env.insert(var.clone(), value);
                            let outer_env = std::mem::replace(&mut context.env, iteration_env);
                            let result = self.eval_expr(context, *body_expr.clone());
                            context.env = outer_env;
                            last_value = result?;
                        }
                        Ok(last_value)
                    }
                    _ => Err(CarbonError::type_error("for-in expression requires an array")),
                }
            }
            Expr::WhileExpr(condition_expr, body_expr) => {
                let mut last_value = Value::Null;
                while {
                    let condition = self.eval_expr(context, *condition_expr.clone())?;
                    condition.is_truthy()
                } {
                    last_value = self.eval_expr(context, *body_expr.clone())?;
                }
                Ok(last_value)
            }
        }
    }

    /// Calls `method_name` on `object`. The method body runs in a scope where
    /// the object's fields are visible by name and share the object's storage,
    /// so `result = result + v` and `this.result = v` both update the object.
    fn call_method(&mut self, context: &mut Context, object: Value, method_name: &str, arg: Value) -> Result<Value> {
        let (param, body, fields_scope) = match &object {
            Value::Object { fields, methods, method_scopes, .. } => {
                let (param, body) = methods.get(method_name).cloned().ok_or_else(|| {
                    CarbonError::runtime_error(&format!("Method '{}' not found", method_name))
                })?;
                // Parent on the method's declaring scope, not the caller's: a method
                // must not see (or overwrite) the locals or fields of whoever called it
                let declaring_scope = method_scopes.get(method_name).ok_or_else(|| {
                    CarbonError::runtime_error(&format!("Method '{}' has no scope", method_name))
                })?;
                let fields_scope = declaring_scope.child();
                for (name, slot) in fields.iter() {
                    fields_scope.bind_slot(name.clone(), slot.clone());
                }
                (param, body, fields_scope)
            }
            _ => return Err(CarbonError::type_error("Method call requires an object")),
        };

        let method_env = fields_scope.child();
        method_env.insert("this".to_string(), object);
        // `param` holds the parameter names joined with ',' ("" for none).
        let params: Vec<String> = if param.is_empty() {
            Vec::new()
        } else {
            param.split(',').map(str::to_string).collect()
        };
        Self::bind_args(&method_env, &params, arg)?;

        let old_env = std::mem::replace(&mut context.env, method_env);
        let result = self.eval_expr(context, body);
        context.env = old_env;
        Self::catch_return(result)
    }

    fn eval_binary_op(&self, op: BOp, left: Value, right: Value) -> Result<Value> {
        match op {
            BOp::PlusOp => {
                // Check if this is pointer arithmetic
                match (&left, &right) {
                    (Value::Pointer(_) | Value::NullPointer, Value::Int(_)) => {
                        self.eval_pointer_arithmetic(left)
                    }
                    (Value::Int(_), Value::Pointer(_) | Value::NullPointer) => {
                        self.eval_pointer_arithmetic(right)
                    }
                    _ => self.eval_add(left, right)
                }
            }
            BOp::MinusOp => {
                // Check if this is pointer arithmetic
                match (&left, &right) {
                    (Value::Pointer(_) | Value::NullPointer, Value::Int(_)) => {
                        self.eval_pointer_arithmetic(left)
                    }
                    _ => self.eval_subtract(left, right)
                }
            }
            BOp::MultOp => self.eval_multiply(left, right),
            BOp::DivOp => self.eval_divide(left, right),
            BOp::ModOp => self.eval_modulo(left, right),
            BOp::ExpOp => self.eval_exponent(left, right),
            BOp::EqOp => {
                // Check if this is pointer comparison
                match (&left, &right) {
                    (Value::Pointer(_), Value::Pointer(_)) |
                    (Value::NullPointer, Value::NullPointer) |
                    (Value::Pointer(_), Value::NullPointer) |
                    (Value::NullPointer, Value::Pointer(_)) => {
                        self.eval_pointer_equality(left, right)
                    }
                    _ => Ok(Value::Bool(self.values_equal(&left, &right)))
                }
            }
            BOp::NeqOp => {
                // Check if this is pointer comparison
                match (&left, &right) {
                    (Value::Pointer(_), Value::Pointer(_)) |
                    (Value::NullPointer, Value::NullPointer) |
                    (Value::Pointer(_), Value::NullPointer) |
                    (Value::NullPointer, Value::Pointer(_)) => {
                        let eq_result = self.eval_pointer_equality(left, right)?;
                        match eq_result {
                            Value::Bool(b) => Ok(Value::Bool(!b)),
                            _ => Err(CarbonError::type_error("Pointer comparison must return boolean")),
                        }
                    }
                    _ => Ok(Value::Bool(!self.values_equal(&left, &right)))
                }
            }
            BOp::GtOp => self.eval_greater_than(left, right),
            BOp::LtOp => self.eval_less_than(left, right),
            BOp::GeqOp => self.eval_greater_equal(left, right),
            BOp::LeqOp => self.eval_less_equal(left, right),
            BOp::AndOp => Ok(Value::Bool(left.is_truthy() && right.is_truthy())),
            BOp::OrOp => Ok(Value::Bool(left.is_truthy() || right.is_truthy())),
            // Bitwise operations
            BOp::BitAndOp => self.eval_bitwise_and(left, right),
            BOp::BitOrOp => self.eval_bitwise_or(left, right),
            BOp::BitXorOp => self.eval_bitwise_xor(left, right),
            BOp::BitLeftOp => self.eval_bitwise_left_shift(left, right),
            BOp::BitRightOp => self.eval_bitwise_right_shift(left, right),
            BOp::PtrEqOp => self.eval_pointer_equality(left, right),
            BOp::PtrNeqOp => {
                let eq_result = self.eval_pointer_equality(left, right)?;
                match eq_result {
                    Value::Bool(b) => Ok(Value::Bool(!b)),
                    _ => Err(CarbonError::type_error("Pointer comparison must return boolean")),
                }
            }
        }
    }

    fn eval_add(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a + b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real(a as f64 + b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a + b as f64)),
            (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
            _ => Err(CarbonError::type_error("Invalid operands for addition")),
        }
    }

    fn eval_subtract(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a - b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a - b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real(a as f64 - b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a - b as f64)),
            _ => Err(CarbonError::type_error("Invalid operands for subtraction")),
        }
    }

    fn eval_multiply(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a * b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a * b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real(a as f64 * b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a * b as f64)),
            _ => Err(CarbonError::type_error("Invalid operands for multiplication")),
        }
    }

    fn eval_divide(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => {
                if b == 0 {
                    Err(CarbonError::DivisionByZero)
                } else {
                    Ok(Value::Int(a / b))
                }
            }
            (Value::Real(a), Value::Real(b)) => {
                if b == 0.0 {
                    Err(CarbonError::DivisionByZero)
                } else {
                    Ok(Value::Real(a / b))
                }
            }
            (Value::Int(a), Value::Real(b)) => {
                if b == 0.0 {
                    Err(CarbonError::DivisionByZero)
                } else {
                    Ok(Value::Real(a as f64 / b))
                }
            }
            (Value::Real(a), Value::Int(b)) => {
                if b == 0 {
                    Err(CarbonError::DivisionByZero)
                } else {
                    Ok(Value::Real(a / b as f64))
                }
            }
            _ => Err(CarbonError::type_error("Invalid operands for division")),
        }
    }

    fn eval_modulo(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => {
                if b == 0 {
                    Err(CarbonError::DivisionByZero)
                } else {
                    Ok(Value::Int(a % b))
                }
            }
            _ => Err(CarbonError::type_error("Modulo operation requires integers")),
        }
    }

    fn eval_exponent(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => {
                if b < 0 {
                    Ok(Value::Real((a as f64).powf(b as f64)))
                } else {
                    Ok(Value::Int(a.pow(b as u32)))
                }
            }
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a.powf(b))),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real((a as f64).powf(b))),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a.powf(b as f64))),
            _ => Err(CarbonError::type_error("Invalid operands for exponentiation")),
        }
    }

    fn eval_greater_than(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a > b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Bool(a > b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Bool(a as f64 > b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Bool(a > b as f64)),
            _ => Err(CarbonError::type_error("Invalid operands for comparison")),
        }
    }

    fn eval_less_than(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a < b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Bool(a < b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Bool((a as f64) < b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Bool(a < b as f64)),
            _ => Err(CarbonError::type_error("Invalid operands for comparison")),
        }
    }

    fn eval_greater_equal(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a >= b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Bool(a >= b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Bool(a as f64 >= b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Bool(a >= b as f64)),
            _ => Err(CarbonError::type_error("Invalid operands for comparison")),
        }
    }

    fn eval_less_equal(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a <= b)),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Bool(a <= b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Bool(a as f64 <= b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Bool(a <= b as f64)),
            _ => Err(CarbonError::type_error("Invalid operands for comparison")),
        }
    }

    fn values_equal(&self, left: &Value, right: &Value) -> bool {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Real(a), Value::Real(b)) => (a - b).abs() < f64::EPSILON,
            (Value::Int(a), Value::Real(b)) => (*a as f64 - b).abs() < f64::EPSILON,
            (Value::Real(a), Value::Int(b)) => (a - *b as f64).abs() < f64::EPSILON,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Null, Value::Null) => true,
            (Value::Pointer(a), Value::Pointer(b)) => a == b,
            (Value::Object { fields: a, .. }, Value::Object { fields: b, .. }) => a == b,
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| self.values_equal(x, y))
            }
            _ => false,
        }
    }

    fn eval_negate(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::Int(-i)),
            Value::Real(r) => Ok(Value::Real(-r)),
            _ => Err(CarbonError::type_error("Cannot negate non-numeric value")),
        }
    }

    fn eval_sqrt(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::Real((i as f64).sqrt())),
            Value::Real(r) => Ok(Value::Real(r.sqrt())),
            _ => Err(CarbonError::type_error("sqrt requires a number")),
        }
    }

    fn eval_compound_assignment(&self, op: CompoundOp, left: Value, right: Value) -> Result<Value> {
        match op {
            CompoundOp::PlusEq => self.eval_add(left, right),
            CompoundOp::MinusEq => self.eval_subtract(left, right),
            CompoundOp::MultEq => self.eval_multiply(left, right),
            CompoundOp::DivEq => self.eval_divide(left, right),
            CompoundOp::ModEq => self.eval_modulo(left, right),
        }
    }

    fn eval_increment(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::Int(i + 1)),
            Value::Real(r) => Ok(Value::Real(r + 1.0)),
            _ => Err(CarbonError::type_error("Cannot increment non-numeric value")),
        }
    }

    fn eval_decrement(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::Int(i - 1)),
            Value::Real(r) => Ok(Value::Real(r - 1.0)),
            _ => Err(CarbonError::type_error("Cannot decrement non-numeric value")),
        }
    }

    /// Calls `func` with an argument list, as written at a call site `f(a, b)`.
    /// Typed functions bind the arguments to their parameters (checking count
    /// and declared types); lambdas and builtins are curried, so they take the
    /// arguments one at a time.
    pub fn call_function(&mut self, context: &mut Context, func: Value, args: Vec<Value>) -> Result<Value> {
        match func {
            Value::TypedFunction { .. } => self.call_typed_function(context, func, args),
            other => {
                if args.is_empty() {
                    return self.apply_function(context, other, Value::Null);
                }
                let mut result = other;
                for arg in args {
                    result = self.apply_function(context, result, arg)?;
                }
                Ok(result)
            }
        }
    }

    fn call_typed_function(&mut self, context: &mut Context, func: Value, args: Vec<Value>) -> Result<Value> {
        let (env, params, return_type, statements, return_expr) = match func {
            Value::TypedFunction { env, params, return_type, statements, return_expr } =>
                (env, params, return_type, statements, return_expr),
            _ => return Err(CarbonError::type_error("Cannot apply non-function value")),
        };
        if params.len() != args.len() {
            return Err(CarbonError::arity_mismatch(params.len(), args.len()));
        }

        let func_env = env.child();
        for ((param_type, param_name), arg) in params.iter().zip(args) {
            if !value_matches_type(&arg, param_type) {
                return Err(CarbonError::type_error(&format!(
                    "parameter '{}' expects {} but got {}",
                    param_name, param_type, describe_value_type(&arg)
                )));
            }
            func_env.insert(param_name.clone(), arg);
        }

        // Parameters live in a child of the defining scope, so they shadow
        // outer constants of the same name
        let old_env = std::mem::replace(&mut context.env, func_env);
        let result = Self::catch_return(self.run_function_body(context, &statements, *return_expr));
        // Restore the caller's state on every path, errors included.
        context.env = old_env;

        let value = result?;
        if let Some(types) = &return_type {
            check_return_type(&value, types)?;
        }
        Ok(value)
    }

    /// Run `statements` then evaluate `tail` (the function's value). A
    /// `return` anywhere inside raises a ReturnSignal; the caller catches it.
    fn run_function_body(&mut self, context: &mut Context, statements: &[Statement], tail: Expr) -> Result<Value> {
        for stmt in statements {
            self.eval_statement(context, stmt.clone())?;
        }
        self.eval_expr(context, tail)
    }

    fn check_not_const(context: &Context, var: &str) -> Result<()> {
        if context.env.is_const(var) {
            return Err(CarbonError::runtime_error(&format!(
                "cannot assign to constant '{}'", var
            )));
        }
        Ok(())
    }

    /// Applies `func` to a single value. Builtins such as map and fold use this
    /// to call user functions; a tuple value is spread over a typed function's
    /// parameters when it takes more than one, so `map` can pass pairs.
    pub fn apply_function(&mut self, context: &mut Context, func: Value, arg: Value) -> Result<Value> {
        match func {
            Value::TypedFunction { ref params, .. } => {
                let args = match arg {
                    Value::Null if params.is_empty() => vec![],
                    Value::Tuple(values) if params.len() != 1 => values,
                    single => vec![single],
                };
                self.call_typed_function(context, func, args)
            }
            Value::Function { env, param, body } => {
                let func_env = env.child();
                func_env.insert(param, arg);

                let old_env = std::mem::replace(&mut context.env, func_env);
                let result = self.eval_expr(context, *body);
                context.env = old_env;

                Self::catch_return(result)
            }
            Value::BuiltinFunction(name) => {
                // Handle built-in higher order functions
                self.apply_builtin_function(context, &name, arg)
            }
            _ => Err(CarbonError::type_error("Cannot apply non-function value")),
        }
    }

    fn apply_builtin_function(&mut self, context: &mut Context, name: &str, arg: Value) -> Result<Value> {
        match name {
            "map" => {
                // map(fn) returns a function that takes an array
                let captured_fn = arg;

                // Create a closure that captures the function
                let env = context.env.child();
                env.insert("__captured_fn".to_string(), captured_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_map_implementation".to_string())),
                })
            }
            "filter" => {
                // filter(predicate) returns a function that takes an array
                let captured_predicate = arg;

                let env = context.env.child();
                env.insert("__captured_predicate".to_string(), captured_predicate);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_filter_implementation".to_string())),
                })
            }
            "fold" | "reduce" => {
                // fold(fn) returns a function that takes initial value, then array
                let captured_fn = arg;

                let env = context.env.child();
                env.insert("__captured_fold_fn".to_string(), captured_fn);

                Ok(Value::Function {
                    env,
                    param: "initial".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "array".to_string(),
                        Box::new(Expr::VarExpr("__builtin_fold_implementation".to_string()))
                    )),
                })
            }
            "forEach" => {
                // forEach(fn) returns a function that takes an array
                let captured_fn = arg;

                let env = context.env.child();
                env.insert("__captured_foreach_fn".to_string(), captured_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_foreach_implementation".to_string())),
                })
            }
            "find" => {
                // find(predicate) returns a function that takes an array
                let captured_predicate = arg;

                let env = context.env.child();
                env.insert("__captured_find_predicate".to_string(), captured_predicate);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_find_implementation".to_string())),
                })
            }
            "any" | "some" => {
                // any(predicate) returns a function that takes an array
                let captured_predicate = arg;

                let env = context.env.child();
                env.insert("__captured_any_predicate".to_string(), captured_predicate);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_any_implementation".to_string())),
                })
            }
            "all" | "every" => {
                // all(predicate) returns a function that takes an array
                let captured_predicate = arg;

                let env = context.env.child();
                env.insert("__captured_all_predicate".to_string(), captured_predicate);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_all_implementation".to_string())),
                })
            }
            "compose" => {
                // compose(f) returns a function that takes g, then x
                let captured_f = arg;

                let env = context.env.child();
                env.insert("__captured_compose_f".to_string(), captured_f);

                Ok(Value::Function {
                    env,
                    param: "g".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "x".to_string(),
                        Box::new(Expr::VarExpr("__builtin_compose_implementation".to_string()))
                    )),
                })
            }
            "zip" => {
                // zip(array1) returns a function that takes array2
                let captured_array1 = arg;

                let env = context.env.child();
                env.insert("__captured_zip_array1".to_string(), captured_array1);

                Ok(Value::Function {
                    env,
                    param: "array2".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_zip_implementation".to_string())),
                })
            }
            "flatMap" => {
                // flatMap(fn) returns a function that takes an array
                let captured_fn = arg;

                let env = context.env.child();
                env.insert("__captured_flatmap_fn".to_string(), captured_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_flatmap_implementation".to_string())),
                })
            }
            "partition" => {
                // partition(predicate) returns a function that takes an array
                let captured_predicate = arg;

                let env = context.env.child();
                env.insert("__captured_partition_predicate".to_string(), captured_predicate);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_partition_implementation".to_string())),
                })
            }
            "groupBy" => {
                // groupBy(keyFn) returns a function that takes an array
                let captured_key_fn = arg;

                let env = context.env.child();
                env.insert("__captured_groupby_key_fn".to_string(), captured_key_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_groupby_implementation".to_string())),
                })
            }
            "take" => {
                // take(n) returns a function that takes an array
                let captured_n = arg;

                let env = context.env.child();
                env.insert("__captured_take_n".to_string(), captured_n);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_take_implementation".to_string())),
                })
            }
            "drop" => {
                // drop(n) returns a function that takes an array
                let captured_n = arg;

                let env = context.env.child();
                env.insert("__captured_drop_n".to_string(), captured_n);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_drop_implementation".to_string())),
                })
            }
            "reverse" => {
                // reverse() takes an array directly (no currying needed)
                match arg {
                    Value::Array(mut arr) => {
                        arr.reverse();
                        Ok(Value::Array(arr))
                    }
                    _ => Err(CarbonError::type_error("reverse requires an array"))
                }
            }
            "sort" => {
                // sort(compareFn) returns a function that takes an array
                let captured_compare_fn = arg;

                let env = context.env.child();
                env.insert("__captured_sort_compare_fn".to_string(), captured_compare_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_sort_implementation".to_string())),
                })
            }
            "unique" => {
                // unique() takes an array directly (no currying needed)
                match arg {
                    Value::Array(arr) => {
                        let mut unique_values = Vec::new();
                        let mut seen = std::collections::HashSet::new();

                        for value in arr {
                            let key = value.to_string();
                            if !seen.contains(&key) {
                                seen.insert(key);
                                unique_values.push(value);
                            }
                        }

                        Ok(Value::Array(unique_values))
                    }
                    _ => Err(CarbonError::type_error("unique requires an array"))
                }
            }
            "zipWith" => {
                // zipWith(combineFn) returns a function that takes array1, then array2
                let captured_combine_fn = arg;

                let env = context.env.child();
                env.insert("__captured_zipwith_combine_fn".to_string(), captured_combine_fn);

                Ok(Value::Function {
                    env,
                    param: "array1".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "array2".to_string(),
                        Box::new(Expr::VarExpr("__builtin_zipwith_implementation".to_string()))
                    )),
                })
            }
            "scan" => {
                // scan(fn) returns a function that takes initial value, then array
                let captured_fn = arg;

                let env = context.env.child();
                env.insert("__captured_scan_fn".to_string(), captured_fn);

                Ok(Value::Function {
                    env,
                    param: "initial".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "array".to_string(),
                        Box::new(Expr::VarExpr("__builtin_scan_implementation".to_string()))
                    )),
                })
            }
            // New higher order functions
            "concatMap" => {
                // concatMap is an alias for flatMap
                let captured_fn = arg;

                let env = context.env.child();
                env.insert("__captured_flatmap_fn".to_string(), captured_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_concatmap_implementation".to_string())),
                })
            }
            "chunk" => {
                // chunk(size) returns a function that takes an array
                let captured_size = arg;

                let env = context.env.child();
                env.insert("__captured_chunk_size".to_string(), captured_size);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_chunk_implementation".to_string())),
                })
            }
            "window" => {
                // window(size) returns a function that takes an array
                let captured_size = arg;

                let env = context.env.child();
                env.insert("__captured_window_size".to_string(), captured_size);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_window_implementation".to_string())),
                })
            }
            "intercalate" => {
                // intercalate(separator) returns a function that takes an array
                let captured_separator = arg;

                let env = context.env.child();
                env.insert("__captured_intercalate_separator".to_string(), captured_separator);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_intercalate_implementation".to_string())),
                })
            }
            "transpose" => {
                // transpose() takes a 2D array directly (no currying needed)
                match arg {
                    Value::Array(arrays) => {
                        // Call implementation directly
                        let env = context.env.child();
                        env.insert("arrays".to_string(), Value::Array(arrays));
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_transpose_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("transpose requires an array"))
                }
            }
            "max" => {
                // max() takes an array directly (no currying needed), or optionally a comparator
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_max_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => {
                        // If arg is a function, it's a comparator - return curried function
                        let captured_comparator = arg;
                        let env = context.env.child();
                        env.insert("__captured_max_comparator".to_string(), captured_comparator);

                        Ok(Value::Function {
                            env,
                            param: "array".to_string(),
                            body: Box::new(Expr::VarExpr("__builtin_max_implementation".to_string())),
                        })
                    }
                }
            }
            "min" => {
                // min() takes an array directly (no currying needed), or optionally a comparator
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_min_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => {
                        // If arg is a function, it's a comparator - return curried function
                        let captured_comparator = arg;
                        let env = context.env.child();
                        env.insert("__captured_min_comparator".to_string(), captured_comparator);

                        Ok(Value::Function {
                            env,
                            param: "array".to_string(),
                            body: Box::new(Expr::VarExpr("__builtin_min_implementation".to_string())),
                        })
                    }
                }
            }
            "count" => {
                // count(predicate) returns a function that takes an array
                let captured_predicate = arg;

                let env = context.env.child();
                env.insert("__captured_count_predicate".to_string(), captured_predicate);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_count_implementation".to_string())),
                })
            }
            "sum" => {
                // sum() takes an array, arraylist, set, stack, or queue directly (no currying needed)
                match arg {
                    Value::Array(_) | Value::ArrayList(_) | Value::Set(_) | Value::Stack(_) | Value::Queue(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_sum_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("sum requires an array, arraylist, set, stack, or queue"))
                }
            }
            "product" => {
                // product() takes an array directly (no currying needed)
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_product_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("product requires an array"))
                }
            }
            "head" => {
                // head() takes an array directly (no currying needed)
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_head_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("head requires an array"))
                }
            }
            "tail" => {
                // tail() takes an array directly (no currying needed)
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_tail_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("tail requires an array"))
                }
            }
            "init" => {
                // init() takes an array directly (no currying needed)
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_init_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("init requires an array"))
                }
            }
            "last" => {
                // last() takes an array directly (no currying needed)
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_last_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("last requires an array"))
                }
            }
            "repeat" => {
                // repeat(element) returns a function that takes count
                let captured_element = arg;

                let env = context.env.child();
                env.insert("__captured_repeat_element".to_string(), captured_element);

                Ok(Value::Function {
                    env,
                    param: "count".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_repeat_implementation".to_string())),
                })
            }
            "range" => {
                // range(start) returns a function that takes end
                let captured_start = arg;

                let env = context.env.child();
                env.insert("__captured_range_start".to_string(), captured_start);

                Ok(Value::Function {
                    env,
                    param: "end".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_range_implementation".to_string())),
                })
            }
            "intersperse" => {
                // intersperse(element) returns a function that takes an array
                let captured_element = arg;

                let env = context.env.child();
                env.insert("__captured_intersperse_element".to_string(), captured_element);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_intersperse_implementation".to_string())),
                })
            }
            "sortBy" => {
                // sortBy(keyFn) returns a function that takes an array
                let captured_key_fn = arg;

                let env = context.env.child();
                env.insert("__captured_sortby_key_fn".to_string(), captured_key_fn);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_sortby_implementation".to_string())),
                })
            }
            "nub" => {
                // nub is an alias for unique
                match arg {
                    Value::Array(_) => {
                        let env = context.env.child();
                        env.insert("array".to_string(), arg);
                        let old_env = std::mem::replace(&mut context.env, env);
                        let result = self.builtin_nub_implementation(context);
                        context.env = old_env;
                        result
                    }
                    _ => Err(CarbonError::type_error("nub requires an array"))
                }
            }

            // Math functions
            "abs" => match arg {
                Value::Int(i) => Ok(Value::Int(i.abs())),
                Value::Real(f) => Ok(Value::Real(f.abs())),
                _ => Err(CarbonError::type_error("abs requires a number"))
            },
            "floor" => match arg {
                Value::Real(f) => Ok(Value::Real(f.floor())),
                Value::Int(i) => Ok(Value::Real(i as f64)),
                _ => Err(CarbonError::type_error("floor requires a number"))
            },
            "ceil" => match arg {
                Value::Real(f) => Ok(Value::Real(f.ceil())),
                Value::Int(i) => Ok(Value::Real(i as f64)),
                _ => Err(CarbonError::type_error("ceil requires a number"))
            },
            "round" => match arg {
                Value::Real(f) => Ok(Value::Real(f.round())),
                Value::Int(i) => Ok(Value::Real(i as f64)),
                _ => Err(CarbonError::type_error("round requires a number"))
            },
            "sqrt" => match arg {
                Value::Real(f) => Ok(Value::Real(f.sqrt())),
                Value::Int(i) => Ok(Value::Real((i as f64).sqrt())),
                _ => Err(CarbonError::type_error("sqrt requires a number"))
            },
            "sin" => match arg {
                Value::Real(f) => Ok(Value::Real(f.sin())),
                Value::Int(i) => Ok(Value::Real((i as f64).sin())),
                _ => Err(CarbonError::type_error("sin requires a number"))
            },
            "cos" => match arg {
                Value::Real(f) => Ok(Value::Real(f.cos())),
                Value::Int(i) => Ok(Value::Real((i as f64).cos())),
                _ => Err(CarbonError::type_error("cos requires a number"))
            },
            "tan" => match arg {
                Value::Real(f) => Ok(Value::Real(f.tan())),
                Value::Int(i) => Ok(Value::Real((i as f64).tan())),
                _ => Err(CarbonError::type_error("tan requires a number"))
            },
            "log" => match arg {
                Value::Real(f) => Ok(Value::Real(f.ln())),
                Value::Int(i) => Ok(Value::Real((i as f64).ln())),
                _ => Err(CarbonError::type_error("log requires a number"))
            },
            "log10" => match arg {
                Value::Real(f) => Ok(Value::Real(f.log10())),
                Value::Int(i) => Ok(Value::Real((i as f64).log10())),
                _ => Err(CarbonError::type_error("log10 requires a number"))
            },
            "exp" => match arg {
                Value::Real(f) => Ok(Value::Real(f.exp())),
                Value::Int(i) => Ok(Value::Real((i as f64).exp())),
                _ => Err(CarbonError::type_error("exp requires a number"))
            },
            "pow" => {
                // pow(base) returns a function that takes exponent
                let captured_base = arg;

                let env = context.env.child();
                env.insert("__captured_pow_base".to_string(), captured_base);

                Ok(Value::Function {
                    env,
                    param: "exponent".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_pow_implementation".to_string())),
                })
            },

            // String functions
            "toUpperCase" => match arg {
                Value::String(s) => Ok(Value::String(s.to_uppercase())),
                _ => Err(CarbonError::type_error("toUpperCase requires a string"))
            },
            "toLowerCase" => match arg {
                Value::String(s) => Ok(Value::String(s.to_lowercase())),
                _ => Err(CarbonError::type_error("toLowerCase requires a string"))
            },
            "trim" => match arg {
                Value::String(s) => Ok(Value::String(s.trim().to_string())),
                _ => Err(CarbonError::type_error("trim requires a string"))
            },
            "split" => {
                // split(string) returns a function that takes delimiter
                let captured_string = arg;

                let env = context.env.child();
                env.insert("__captured_split_string".to_string(), captured_string);

                Ok(Value::Function {
                    env,
                    param: "delimiter".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_split_implementation".to_string())),
                })
            },
            "join" => {
                // join(delimiter) returns a function that takes array
                let captured_delimiter = arg;

                let env = context.env.child();
                env.insert("__captured_join_delimiter".to_string(), captured_delimiter);

                Ok(Value::Function {
                    env,
                    param: "array".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_join_implementation".to_string())),
                })
            },
            "substring" => {
                // substring(string) returns a function that takes start, then end
                let captured_string = arg;

                let env = context.env.child();
                env.insert("__captured_substring_string".to_string(), captured_string);

                Ok(Value::Function {
                    env,
                    param: "start".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "end".to_string(),
                        Box::new(Expr::VarExpr("__builtin_substring_implementation".to_string()))
                    )),
                })
            },
            "indexOf" => {
                // indexOf(string) returns a function that takes substring
                let captured_string = arg;

                let env = context.env.child();
                env.insert("__captured_indexof_string".to_string(), captured_string);

                Ok(Value::Function {
                    env,
                    param: "substring".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_indexof_implementation".to_string())),
                })
            },
            "replace" => {
                // replace(string) returns a function that takes old, then new
                let captured_string = arg;

                let env = context.env.child();
                env.insert("__captured_replace_string".to_string(), captured_string);

                Ok(Value::Function {
                    env,
                    param: "old".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "new".to_string(),
                        Box::new(Expr::VarExpr("__builtin_replace_implementation".to_string()))
                    )),
                })
            },
            "startsWith" => {
                // startsWith(string) returns a function that takes prefix
                let captured_string = arg;

                let env = context.env.child();
                env.insert("__captured_startswith_string".to_string(), captured_string);

                Ok(Value::Function {
                    env,
                    param: "prefix".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_startswith_implementation".to_string())),
                })
            },
            "endsWith" => {
                // endsWith(string) returns a function that takes suffix
                let captured_string = arg;

                let env = context.env.child();
                env.insert("__captured_endswith_string".to_string(), captured_string);

                Ok(Value::Function {
                    env,
                    param: "suffix".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_endswith_implementation".to_string())),
                })
            },

            // Array utility functions
            "empty" => match arg {
                Value::Array(arr) => Ok(Value::Bool(arr.is_empty())),
                Value::ArrayList(list) => Ok(Value::Bool(list.is_empty())),
                Value::String(s) => Ok(Value::Bool(s.is_empty())),
                _ => Err(CarbonError::type_error("empty requires an array or string"))
            },
            "flatten" => match arg {
                Value::Array(arr) => {
                    let mut result = Vec::new();
                    for item in arr {
                        match item {
                            Value::Array(inner) => result.extend(inner),
                            other => result.push(other),
                        }
                    }
                    Ok(Value::Array(result))
                },
                _ => Err(CarbonError::type_error("flatten requires an array"))
            },
            "concat" => {
                // concat(array1) returns a function that takes array2
                let captured_array1 = arg;

                let env = context.env.child();
                env.insert("__captured_concat_array1".to_string(), captured_array1);

                Ok(Value::Function {
                    env,
                    param: "array2".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_concat_implementation".to_string())),
                })
            },
            "includes" => {
                // includes(array) returns a function that takes element
                let captured_array = arg;

                let env = context.env.child();
                env.insert("__captured_includes_array".to_string(), captured_array);

                Ok(Value::Function {
                    env,
                    param: "element".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_includes_implementation".to_string())),
                })
            },
            "slice" => {
                // slice(array) returns a function that takes start, then end
                let captured_array = arg;

                let env = context.env.child();
                env.insert("__captured_slice_array".to_string(), captured_array);

                Ok(Value::Function {
                    env,
                    param: "start".to_string(),
                    body: Box::new(Expr::FuncExpr(
                        "end".to_string(),
                        Box::new(Expr::VarExpr("__builtin_slice_implementation".to_string()))
                    )),
                })
            },

            // Type checking functions
            "isNumber" => Ok(Value::Bool(matches!(arg, Value::Int(_) | Value::Real(_)))),
            "isString" => Ok(Value::Bool(matches!(arg, Value::String(_)))),
            "isBool" => Ok(Value::Bool(matches!(arg, Value::Bool(_)))),
            "isArray" => Ok(Value::Bool(matches!(arg, Value::Array(_) | Value::ArrayList(_)))),
            "isFunction" => Ok(Value::Bool(matches!(arg, Value::Function { .. } | Value::TypedFunction { .. } | Value::BuiltinFunction(_)))),
            "isNull" => Ok(Value::Bool(matches!(arg, Value::Null))),
            "isObject" => Ok(Value::Bool(matches!(arg, Value::Object { .. }))),

                        // Random functions
            "random" => {
                // Ignore the argument and return a random float between 0 and 1
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                use std::time::{SystemTime, UNIX_EPOCH};

                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
                let mut hasher = DefaultHasher::new();
                now.hash(&mut hasher);
                let hash = hasher.finish();
                let random_value = (hash as f64) / (u64::MAX as f64);
                Ok(Value::Real(random_value))
            },
            "randomInt" => {
                // randomInt(max) returns a random integer from 0 to max-1
                let captured_max = arg;

                let env = context.env.child();
                env.insert("__captured_randomint_max".to_string(), captured_max);

                Ok(Value::Function {
                    env,
                    param: "_".to_string(),
                    body: Box::new(Expr::VarExpr("__builtin_randomint_implementation".to_string())),
                })
            },
            "length" => match arg {
                Value::String(s) => Ok(Value::Int(s.chars().count() as i64)),
                Value::Array(arr) => Ok(Value::Int(arr.len() as i64)),
                Value::ArrayList(list) => Ok(Value::Int(list.len() as i64)),
                _ => Err(CarbonError::type_error("length requires a string or array"))
            },

            // Conversion functions
            "toInt" => match arg {
                Value::Int(i) => Ok(Value::Int(i)),
                Value::Real(f) => Ok(Value::Int(f as i64)),
                Value::String(s) => match s.parse::<i64>() {
                    Ok(i) => Ok(Value::Int(i)),
                    Err(_) => Err(CarbonError::type_error("Cannot convert string to integer"))
                },
                Value::Bool(true) => Ok(Value::Int(1)),
                Value::Bool(false) => Ok(Value::Int(0)),
                _ => Err(CarbonError::type_error("Cannot convert to integer"))
            },
            "toFloat" => match arg {
                Value::Int(i) => Ok(Value::Real(i as f64)),
                Value::Real(f) => Ok(Value::Real(f)),
                Value::String(s) => match s.parse::<f64>() {
                    Ok(f) => Ok(Value::Real(f)),
                    Err(_) => Err(CarbonError::type_error("Cannot convert string to float"))
                },
                Value::Bool(true) => Ok(Value::Real(1.0)),
                Value::Bool(false) => Ok(Value::Real(0.0)),
                _ => Err(CarbonError::type_error("Cannot convert to float"))
            },
            "toBool" => match arg {
                Value::Bool(b) => Ok(Value::Bool(b)),
                Value::Int(i) => Ok(Value::Bool(i != 0)),
                Value::Real(f) => Ok(Value::Bool(f != 0.0)),
                Value::String(s) => Ok(Value::Bool(!s.is_empty())),
                Value::Null => Ok(Value::Bool(false)),
                Value::Array(arr) => Ok(Value::Bool(!arr.is_empty())),
                _ => Ok(Value::Bool(true))
            },

            _ => Err(CarbonError::runtime_error(&format!("Unknown built-in function: {}", name))),
        }
    }

    fn eval_match(&mut self, context: &mut Context, value: Value, cases: Vec<MatchCase>) -> Result<Value> {
        for (pattern, expr) in cases {
            let mut bindings = HashMap::new();
            if self.matches_pattern_with_guards(&value, &pattern, &mut bindings, context)? {
                // Evaluate the arm in a child scope holding the pattern bindings
                let arm_env = context.env.child();
                for (var, val) in bindings {
                    arm_env.insert(var, val);
                }

                let old_env = std::mem::replace(&mut context.env, arm_env);
                let result = self.eval_expr(context, expr);
                context.env = old_env;
                return result;
            }
        }

        Err(CarbonError::PatternMatchFailed)
    }

    /// Enhanced pattern matching that supports guard patterns
    fn matches_pattern_with_guards(
        &mut self,
        value: &Value,
        pattern: &Pattern,
        bindings: &mut Environment,
        context: &mut Context,
    ) -> Result<bool> {
        match pattern {
            Pattern::GuardPat(inner_pattern, guard_expr) => {
                // First check if the inner pattern matches
                if value.matches_pattern(inner_pattern, bindings) {
                    // Create temporary environment with bindings for guard evaluation
                    let guard_env = context.env.child();
                    for (var, val) in bindings.iter() {
                        guard_env.insert(var.clone(), val.clone());
                    }

                    // Evaluate the guard expression
                    let old_env = std::mem::replace(&mut context.env, guard_env);
                    let guard_result = self.eval_expr(context, *guard_expr.clone());
                    context.env = old_env;

                    match guard_result {
                        Ok(guard_value) => Ok(guard_value.is_truthy()),
                        Err(signal @ CarbonError::ReturnSignal(_)) => Err(signal),
                        Err(_) => Ok(false), // Guard evaluation failed, pattern doesn't match
                    }
                } else {
                    Ok(false)
                }
            }
            _ => {
                // For non-guard patterns, use the existing logic
                Ok(value.matches_pattern(pattern, bindings))
            }
        }
    }

    // Built-in higher order function implementations

    fn builtin_map_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_fn = context.env.get("__captured_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured function for map"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for map"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut result = Vec::new();
                for value in values {
                    let mapped_value = self.apply_function(context, captured_fn.clone(), value)?;
                    result.push(mapped_value);
                }
                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("map requires an array")),
        }
    }

    fn builtin_filter_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_predicate = context.env.get("__captured_predicate")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured predicate for filter"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for filter"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut result = Vec::new();
                for value in values {
                    let predicate_result = self.apply_function(context, captured_predicate.clone(), value.clone())?;
                    if predicate_result.is_truthy() {
                        result.push(value);
                    }
                }
                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("filter requires an array")),
        }
    }

    fn builtin_fold_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_fn = context.env.get("__captured_fold_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured function for fold"))?
            .clone();

        let initial = context.env.get("initial")
            .ok_or_else(|| CarbonError::runtime_error("Missing initial parameter for fold"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for fold"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut accumulator = initial;
                for value in values {
                    // Apply the function with accumulator and current value
                    let fold_fn_applied = self.apply_function(context, captured_fn.clone(), accumulator)?;
                    accumulator = self.apply_function(context, fold_fn_applied, value)?;
                }
                Ok(accumulator)
            }
            _ => Err(CarbonError::type_error("fold requires an array")),
        }
    }

    fn builtin_foreach_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_fn = context.env.get("__captured_foreach_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured function for forEach"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for forEach"))?
            .clone();

        match array {
            Value::Array(values) => {
                for value in values {
                    self.apply_function(context, captured_fn.clone(), value)?;
                }
                Ok(Value::Null)
            }
            _ => Err(CarbonError::type_error("forEach requires an array")),
        }
    }

    fn builtin_find_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_predicate = context.env.get("__captured_find_predicate")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured predicate for find"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for find"))?
            .clone();

        match array {
            Value::Array(values) => {
                for value in values {
                    let predicate_result = self.apply_function(context, captured_predicate.clone(), value.clone())?;
                    if predicate_result.is_truthy() {
                        return Ok(value);
                    }
                }
                Ok(Value::Null)
            }
            _ => Err(CarbonError::type_error("find requires an array")),
        }
    }

    fn builtin_any_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_predicate = context.env.get("__captured_any_predicate")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured predicate for any"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for any"))?
            .clone();

        match array {
            Value::Array(values) => {
                for value in values {
                    let predicate_result = self.apply_function(context, captured_predicate.clone(), value)?;
                    if predicate_result.is_truthy() {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            _ => Err(CarbonError::type_error("any requires an array")),
        }
    }

    fn builtin_all_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_predicate = context.env.get("__captured_all_predicate")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured predicate for all"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for all"))?
            .clone();

        match array {
            Value::Array(values) => {
                for value in values {
                    let predicate_result = self.apply_function(context, captured_predicate.clone(), value)?;
                    if !predicate_result.is_truthy() {
                        return Ok(Value::Bool(false));
                    }
                }
                Ok(Value::Bool(true))
            }
            _ => Err(CarbonError::type_error("all requires an array")),
        }
    }

    fn builtin_compose_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_f = context.env.get("__captured_compose_f")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured function f for compose"))?
            .clone();

        let g = context.env.get("g")
            .ok_or_else(|| CarbonError::runtime_error("Missing function g for compose"))?
            .clone();

        let x = context.env.get("x")
            .ok_or_else(|| CarbonError::runtime_error("Missing parameter x for compose"))?
            .clone();

        // Apply g to x first, then f to the result: f(g(x))
        let g_result = self.apply_function(context, g, x)?;
        self.apply_function(context, captured_f, g_result)
    }

    fn builtin_zip_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_array1 = context.env.get("__captured_zip_array1")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured array1 for zip"))?
            .clone();

        let array2 = context.env.get("array2")
            .ok_or_else(|| CarbonError::runtime_error("Missing array2 parameter for zip"))?
            .clone();

        match (captured_array1, array2) {
            (Value::Array(values1), Value::Array(values2)) => {
                let mut result = Vec::new();
                let min_length = values1.len().min(values2.len());

                for i in 0..min_length {
                    let tuple = Value::Tuple(vec![values1[i].clone(), values2[i].clone()]);
                    result.push(tuple);
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("zip requires two arrays")),
        }
    }

    // Additional higher order function implementations

    fn builtin_flatmap_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_fn = context.env.get("__captured_flatmap_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured function for flatMap"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for flatMap"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut result = Vec::new();
                for value in values {
                    let mapped_value = self.apply_function(context, captured_fn.clone(), value)?;
                    match mapped_value {
                        Value::Array(inner_values) => {
                            result.extend(inner_values);
                        }
                        _ => return Err(CarbonError::type_error("flatMap function must return arrays")),
                    }
                }
                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("flatMap requires an array")),
        }
    }

    fn builtin_partition_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_predicate = context.env.get("__captured_partition_predicate")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured predicate for partition"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for partition"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut true_values = Vec::new();
                let mut false_values = Vec::new();

                for value in values {
                    let predicate_result = self.apply_function(context, captured_predicate.clone(), value.clone())?;
                    if predicate_result.is_truthy() {
                        true_values.push(value);
                    } else {
                        false_values.push(value);
                    }
                }

                Ok(Value::Tuple(vec![Value::Array(true_values), Value::Array(false_values)]))
            }
            _ => Err(CarbonError::type_error("partition requires an array")),
        }
    }

    fn builtin_groupby_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_key_fn = context.env.get("__captured_groupby_key_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured key function for groupBy"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for groupBy"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut groups: std::collections::HashMap<String, Vec<Value>> = std::collections::HashMap::new();

                for value in values {
                    let key_result = self.apply_function(context, captured_key_fn.clone(), value.clone())?;
                    let key = key_result.to_string();
                    groups.entry(key).or_insert_with(Vec::new).push(value);
                }

                // Convert to array of tuples (key, values)
                let mut result = Vec::new();
                for (key, group_values) in groups {
                    result.push(Value::Tuple(vec![Value::String(key), Value::Array(group_values)]));
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("groupBy requires an array")),
        }
    }

    fn builtin_take_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_n = context.env.get("__captured_take_n")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured n for take"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for take"))?
            .clone();

        match (captured_n, array) {
            (Value::Int(n), Value::Array(values)) => {
                let take_count = (n as usize).min(values.len());
                Ok(Value::Array(values.into_iter().take(take_count).collect()))
            }
            _ => Err(CarbonError::type_error("take requires an integer and an array")),
        }
    }

    fn builtin_drop_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_n = context.env.get("__captured_drop_n")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured n for drop"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for drop"))?
            .clone();

        match (captured_n, array) {
            (Value::Int(n), Value::Array(values)) => {
                let drop_count = (n as usize).min(values.len());
                Ok(Value::Array(values.into_iter().skip(drop_count).collect()))
            }
            _ => Err(CarbonError::type_error("drop requires an integer and an array")),
        }
    }

    fn builtin_reverse_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for reverse"))?
            .clone();

        match array {
            Value::Array(mut values) => {
                values.reverse();
                Ok(Value::Array(values))
            }
            _ => Err(CarbonError::type_error("reverse requires an array")),
        }
    }

    fn builtin_sort_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_compare_fn = context.env.get("__captured_sort_compare_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured compare function for sort"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for sort"))?
            .clone();

        match array {
            Value::Array(mut values) => {
                // Simple bubble sort using the comparison function
                let len = values.len();
                for i in 0..len {
                    for j in 0..len - 1 - i {
                        let compare_fn_applied = self.apply_function(context, captured_compare_fn.clone(), values[j].clone())?;
                        let comparison_result = self.apply_function(context, compare_fn_applied, values[j + 1].clone())?;

                        // If comparison returns positive (> 0), swap elements
                        if let Value::Int(cmp) = comparison_result {
                            if cmp > 0 {
                                values.swap(j, j + 1);
                            }
                        }
                    }
                }
                Ok(Value::Array(values))
            }
            _ => Err(CarbonError::type_error("sort requires an array")),
        }
    }

    fn builtin_unique_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for unique"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut unique_values = Vec::new();
                let mut seen = std::collections::HashSet::new();

                for value in values {
                    let key = value.to_string();
                    if !seen.contains(&key) {
                        seen.insert(key);
                        unique_values.push(value);
                    }
                }

                Ok(Value::Array(unique_values))
            }
            _ => Err(CarbonError::type_error("unique requires an array")),
        }
    }

    fn builtin_zipwith_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_combine_fn = context.env.get("__captured_zipwith_combine_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured combine function for zipWith"))?
            .clone();

        let array1 = context.env.get("array1")
            .ok_or_else(|| CarbonError::runtime_error("Missing array1 parameter for zipWith"))?
            .clone();

        let array2 = context.env.get("array2")
            .ok_or_else(|| CarbonError::runtime_error("Missing array2 parameter for zipWith"))?
            .clone();

        match (array1, array2) {
            (Value::Array(values1), Value::Array(values2)) => {
                let mut result = Vec::new();
                let min_length = values1.len().min(values2.len());

                for i in 0..min_length {
                    let combine_fn_applied = self.apply_function(context, captured_combine_fn.clone(), values1[i].clone())?;
                    let combined_value = self.apply_function(context, combine_fn_applied, values2[i].clone())?;
                    result.push(combined_value);
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("zipWith requires two arrays")),
        }
    }

    fn builtin_scan_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_fn = context.env.get("__captured_scan_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured function for scan"))?
            .clone();

        let initial = context.env.get("initial")
            .ok_or_else(|| CarbonError::runtime_error("Missing initial parameter for scan"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for scan"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut result = vec![initial.clone()];
                let mut accumulator = initial;

                for value in values {
                    let scan_fn_applied = self.apply_function(context, captured_fn.clone(), accumulator)?;
                    accumulator = self.apply_function(context, scan_fn_applied, value)?;
                    result.push(accumulator.clone());
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("scan requires an array")),
        }
    }

    // New higher order function implementations

    fn builtin_concatmap_implementation(&mut self, context: &mut Context) -> Result<Value> {
        // concatMap is an alias for flatMap, so we reuse the flatMap implementation
        self.builtin_flatmap_implementation(context)
    }

    fn builtin_chunk_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_size = context.env.get("__captured_chunk_size")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured size for chunk"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for chunk"))?
            .clone();

        match (captured_size, array) {
            (Value::Int(size), Value::Array(values)) => {
                if size <= 0 {
                    return Err(CarbonError::runtime_error("Chunk size must be positive"));
                }

                let mut result = Vec::new();
                let chunk_size = size as usize;

                for chunk in values.chunks(chunk_size) {
                    result.push(Value::Array(chunk.to_vec()));
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("chunk requires an integer size and an array")),
        }
    }

    fn builtin_window_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_size = context.env.get("__captured_window_size")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured size for window"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for window"))?
            .clone();

        match (captured_size, array) {
            (Value::Int(size), Value::Array(values)) => {
                if size <= 0 {
                    return Err(CarbonError::runtime_error("Window size must be positive"));
                }

                let mut result = Vec::new();
                let window_size = size as usize;

                if values.len() >= window_size {
                    for i in 0..=(values.len() - window_size) {
                        let window = values[i..i + window_size].to_vec();
                        result.push(Value::Array(window));
                    }
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("window requires an integer size and an array")),
        }
    }

    fn builtin_intercalate_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_separator = context.env.get("__captured_intercalate_separator")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured separator for intercalate"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for intercalate"))?
            .clone();

        match array {
            Value::Array(arrays) => {
                let mut result = Vec::new();

                for (i, array_value) in arrays.iter().enumerate() {
                    if let Value::Array(inner_array) = array_value {
                        if i > 0 {
                            result.push(captured_separator.clone());
                        }
                        result.extend(inner_array.clone());
                    } else {
                        return Err(CarbonError::type_error("intercalate requires an array of arrays"));
                    }
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("intercalate requires an array")),
        }
    }

    fn builtin_transpose_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let arrays = context.env.get("arrays")
            .ok_or_else(|| CarbonError::runtime_error("Missing arrays parameter for transpose"))?
            .clone();

        match arrays {
            Value::Array(outer_arrays) => {
                if outer_arrays.is_empty() {
                    return Ok(Value::Array(Vec::new()));
                }

                // Check that all elements are arrays and find the maximum length
                let mut max_len = 0;
                let mut inner_arrays = Vec::new();

                for array_value in outer_arrays {
                    if let Value::Array(inner_array) = array_value {
                        max_len = max_len.max(inner_array.len());
                        inner_arrays.push(inner_array);
                    } else {
                        return Err(CarbonError::type_error("transpose requires an array of arrays"));
                    }
                }

                // Transpose the arrays
                let mut result = Vec::new();
                for i in 0..max_len {
                    let mut column = Vec::new();
                    for inner_array in &inner_arrays {
                        if i < inner_array.len() {
                            column.push(inner_array[i].clone());
                        }
                    }
                    result.push(Value::Array(column));
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("transpose requires an array")),
        }
    }

    fn builtin_max_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for max"))?
            .clone();

        let comparator = context.env.get("__captured_max_comparator");

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    return Ok(Value::Null);
                }

                let mut max_value = values[0].clone();

                if let Some(cmp_fn) = comparator {
                    // Use custom comparator
                    for value in values.iter().skip(1) {
                        let cmp_result = self.apply_function(context, cmp_fn.clone(), max_value.clone())?;
                        let final_cmp = self.apply_function(context, cmp_result, value.clone())?;

                        if let Value::Int(cmp) = final_cmp {
                            if cmp < 0 {
                                max_value = value.clone();
                            }
                        }
                    }
                } else {
                    // Use default comparison for numeric values
                    for value in values.iter().skip(1) {
                        match (&max_value, value) {
                            (Value::Int(max), Value::Int(val)) if val > max => max_value = value.clone(),
                            (Value::Real(max), Value::Real(val)) if val > max => max_value = value.clone(),
                            (Value::Int(max), Value::Real(val)) if val > &(*max as f64) => max_value = value.clone(),
                            (Value::Real(max), Value::Int(val)) if (*val as f64) > *max => max_value = value.clone(),
                            _ => {}
                        }
                    }
                }

                Ok(max_value)
            }
            _ => Err(CarbonError::type_error("max requires an array")),
        }
    }

    fn builtin_min_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for min"))?
            .clone();

        let comparator = context.env.get("__captured_min_comparator");

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    return Ok(Value::Null);
                }

                let mut min_value = values[0].clone();

                if let Some(cmp_fn) = comparator {
                    // Use custom comparator
                    for value in values.iter().skip(1) {
                        let cmp_result = self.apply_function(context, cmp_fn.clone(), min_value.clone())?;
                        let final_cmp = self.apply_function(context, cmp_result, value.clone())?;

                        if let Value::Int(cmp) = final_cmp {
                            if cmp > 0 {
                                min_value = value.clone();
                            }
                        }
                    }
                } else {
                    // Use default comparison for numeric values
                    for value in values.iter().skip(1) {
                        match (&min_value, value) {
                            (Value::Int(min), Value::Int(val)) if val < min => min_value = value.clone(),
                            (Value::Real(min), Value::Real(val)) if val < min => min_value = value.clone(),
                            (Value::Int(min), Value::Real(val)) if val < &(*min as f64) => min_value = value.clone(),
                            (Value::Real(min), Value::Int(val)) if (*val as f64) < *min => min_value = value.clone(),
                            _ => {}
                        }
                    }
                }

                Ok(min_value)
            }
            _ => Err(CarbonError::type_error("min requires an array")),
        }
    }

    fn builtin_count_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_predicate = context.env.get("__captured_count_predicate")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured predicate for count"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for count"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut count = 0;
                for value in values {
                    let predicate_result = self.apply_function(context, captured_predicate.clone(), value)?;
                    if predicate_result.is_truthy() {
                        count += 1;
                    }
                }
                Ok(Value::Int(count))
            }
            _ => Err(CarbonError::type_error("count requires an array")),
        }
    }

    fn builtin_sum_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for sum"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut sum = 0.0;
                let mut is_int = true;

                for value in values {
                    match value {
                        Value::Int(i) => sum += i as f64,
                        Value::Real(r) => {
                            sum += r;
                            is_int = false;
                        }
                        _ => return Err(CarbonError::type_error("sum requires an array of numbers")),
                    }
                }

                if is_int {
                    Ok(Value::Int(sum as i64))
                } else {
                    Ok(Value::Real(sum))
                }
            }
            Value::ArrayList(values) => {
                let mut sum = 0.0;
                let mut is_int = true;

                for value in values {
                    match value {
                        Value::Int(i) => sum += i as f64,
                        Value::Real(r) => {
                            sum += r;
                            is_int = false;
                        }
                        _ => return Err(CarbonError::type_error("sum requires an arraylist of numbers")),
                    }
                }

                if is_int {
                    Ok(Value::Int(sum as i64))
                } else {
                    Ok(Value::Real(sum))
                }
            }
            Value::Set(set) => {
                let mut sum = 0.0;
                let mut is_int = true;

                for str_val in set {
                    if let Ok(i) = str_val.parse::<i64>() {
                        sum += i as f64;
                    } else if let Ok(f) = str_val.parse::<f64>() {
                        sum += f;
                        is_int = false;
                    } else {
                        return Err(CarbonError::type_error("sum requires a set of numbers"));
                    }
                }

                if is_int {
                    Ok(Value::Int(sum as i64))
                } else {
                    Ok(Value::Real(sum))
                }
            }
            Value::Stack(values) => {
                let mut sum = 0.0;
                let mut is_int = true;

                for value in values {
                    match value {
                        Value::Int(i) => sum += i as f64,
                        Value::Real(r) => {
                            sum += r;
                            is_int = false;
                        }
                        _ => return Err(CarbonError::type_error("sum requires a stack of numbers")),
                    }
                }

                if is_int {
                    Ok(Value::Int(sum as i64))
                } else {
                    Ok(Value::Real(sum))
                }
            }
            Value::Queue(values) => {
                let mut sum = 0.0;
                let mut is_int = true;

                for value in values {
                    match value {
                        Value::Int(i) => sum += i as f64,
                        Value::Real(r) => {
                            sum += r;
                            is_int = false;
                        }
                        _ => return Err(CarbonError::type_error("sum requires a queue of numbers")),
                    }
                }

                if is_int {
                    Ok(Value::Int(sum as i64))
                } else {
                    Ok(Value::Real(sum))
                }
            }
            _ => Err(CarbonError::type_error("sum requires an array, arraylist, set, stack, or queue")),
        }
    }

    fn builtin_product_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for product"))?
            .clone();

        match array {
            Value::Array(values) => {
                let mut product = 1.0;
                let mut is_int = true;

                for value in values {
                    match value {
                        Value::Int(i) => product *= i as f64,
                        Value::Real(r) => {
                            product *= r;
                            is_int = false;
                        }
                        _ => return Err(CarbonError::type_error("product requires an array of numbers")),
                    }
                }

                if is_int {
                    Ok(Value::Int(product as i64))
                } else {
                    Ok(Value::Real(product))
                }
            }
            _ => Err(CarbonError::type_error("product requires an array")),
        }
    }

    fn builtin_head_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for head"))?
            .clone();

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    Ok(Value::Null)
                } else {
                    Ok(values[0].clone())
                }
            }
            _ => Err(CarbonError::type_error("head requires an array")),
        }
    }

    fn builtin_tail_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for tail"))?
            .clone();

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    Ok(Value::Array(Vec::new()))
                } else {
                    Ok(Value::Array(values[1..].to_vec()))
                }
            }
            _ => Err(CarbonError::type_error("tail requires an array")),
        }
    }

    fn builtin_init_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for init"))?
            .clone();

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    Ok(Value::Array(Vec::new()))
                } else {
                    Ok(Value::Array(values[..values.len() - 1].to_vec()))
                }
            }
            _ => Err(CarbonError::type_error("init requires an array")),
        }
    }

    fn builtin_last_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for last"))?
            .clone();

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    Ok(Value::Null)
                } else {
                    Ok(values[values.len() - 1].clone())
                }
            }
            _ => Err(CarbonError::type_error("last requires an array")),
        }
    }

    fn builtin_repeat_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_element = context.env.get("__captured_repeat_element")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured element for repeat"))?
            .clone();

        let count = context.env.get("count")
            .ok_or_else(|| CarbonError::runtime_error("Missing count parameter for repeat"))?
            .clone();

        match count {
            Value::Int(n) => {
                if n < 0 {
                    return Err(CarbonError::runtime_error("Repeat count must be non-negative"));
                }
                let result = vec![captured_element; n as usize];
                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("repeat requires an integer count")),
        }
    }

    fn builtin_range_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_start = context.env.get("__captured_range_start")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured start for range"))?
            .clone();

        let end = context.env.get("end")
            .ok_or_else(|| CarbonError::runtime_error("Missing end parameter for range"))?
            .clone();

        match (captured_start, end) {
            (Value::Int(start), Value::Int(end)) => {
                let mut result = Vec::new();
                if start <= end {
                    for i in start..end {
                        result.push(Value::Int(i));
                    }
                } else {
                    for i in (end..start).rev() {
                        result.push(Value::Int(i));
                    }
                }
                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("range requires two integers")),
        }
    }

    fn builtin_intersperse_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_element = context.env.get("__captured_intersperse_element")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured element for intersperse"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for intersperse"))?
            .clone();

        match array {
            Value::Array(values) => {
                if values.is_empty() {
                    return Ok(Value::Array(Vec::new()));
                }

                let mut result = Vec::new();
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        result.push(captured_element.clone());
                    }
                    result.push(value.clone());
                }

                Ok(Value::Array(result))
            }
            _ => Err(CarbonError::type_error("intersperse requires an array")),
        }
    }

    fn builtin_sortby_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let captured_key_fn = context.env.get("__captured_sortby_key_fn")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured key function for sortBy"))?
            .clone();

        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for sortBy"))?
            .clone();

        match array {
            Value::Array(values) => {
                // Create pairs of (key, value) for sorting
                let mut keyed_values = Vec::new();
                for value in values {
                    let key = self.apply_function(context, captured_key_fn.clone(), value.clone())?;
                    keyed_values.push((key, value));
                }

                // Sort by key
                keyed_values.sort_by(|(a, _), (b, _)| {
                    match (a, b) {
                        (Value::Int(a), Value::Int(b)) => a.cmp(b),
                        (Value::Real(a), Value::Real(b)) => a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal),
                        (Value::String(a), Value::String(b)) => a.cmp(b),
                        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
                        _ => std::cmp::Ordering::Equal,
                    }
                });

                // Extract sorted values
                let sorted_values: Vec<Value> = keyed_values.into_iter().map(|(_, v)| v).collect();
                Ok(Value::Array(sorted_values))
            }
            _ => Err(CarbonError::type_error("sortBy requires an array")),
        }
    }

    fn builtin_nub_implementation(&mut self, context: &mut Context) -> Result<Value> {
        // nub is an alias for unique, so we reuse the unique implementation
        self.builtin_unique_implementation(context)
    }

    fn builtin_pow_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let base = context.env.get("__captured_pow_base")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured base for pow"))?
            .clone();
        let exponent = context.env.get("exponent")
            .ok_or_else(|| CarbonError::runtime_error("Missing exponent parameter for pow"))?
            .clone();

        match (base, exponent) {
            (Value::Int(b), Value::Int(e)) => Ok(Value::Real((b as f64).powf(e as f64))),
            (Value::Real(b), Value::Int(e)) => Ok(Value::Real(b.powf(e as f64))),
            (Value::Int(b), Value::Real(e)) => Ok(Value::Real((b as f64).powf(e))),
            (Value::Real(b), Value::Real(e)) => Ok(Value::Real(b.powf(e))),
            _ => Err(CarbonError::type_error("pow requires numbers")),
        }
    }

    fn builtin_split_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let string = context.env.get("__captured_split_string")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured string for split"))?
            .clone();
        let delimiter = context.env.get("delimiter")
            .ok_or_else(|| CarbonError::runtime_error("Missing delimiter parameter for split"))?
            .clone();

        match (string, delimiter) {
            (Value::String(s), Value::String(d)) => {
                let parts: Vec<Value> = s.split(&d).map(|part| Value::String(part.to_string())).collect();
                Ok(Value::Array(parts))
            }
            _ => Err(CarbonError::type_error("split requires strings")),
        }
    }

    fn builtin_join_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let delimiter = context.env.get("__captured_join_delimiter")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured delimiter for join"))?
            .clone();
        let array = context.env.get("array")
            .ok_or_else(|| CarbonError::runtime_error("Missing array parameter for join"))?
            .clone();

        match (delimiter, array) {
            (Value::String(d), Value::Array(arr)) => {
                let strings: Vec<String> = arr.iter().map(|v| v.to_string()).collect();
                Ok(Value::String(strings.join(&d)))
            }
            _ => Err(CarbonError::type_error("join requires a string delimiter and array")),
        }
    }

    fn builtin_substring_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let string = context.env.get("__captured_substring_string")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured string for substring"))?
            .clone();
        let start = context.env.get("start")
            .ok_or_else(|| CarbonError::runtime_error("Missing start parameter for substring"))?
            .clone();
        let end = context.env.get("end")
            .ok_or_else(|| CarbonError::runtime_error("Missing end parameter for substring"))?
            .clone();

        match (string, start, end) {
            (Value::String(s), Value::Int(start_idx), Value::Int(end_idx)) => {
                // Character positions, matching length() and .len
                let start_idx = start_idx.max(0) as usize;
                let end_idx = end_idx.max(0) as usize;
                let taken = end_idx.saturating_sub(start_idx);
                Ok(Value::String(s.chars().skip(start_idx).take(taken).collect()))
            }
            _ => Err(CarbonError::type_error("substring requires a string and integer indices")),
        }
    }

    fn builtin_indexof_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let string = context.env.get("__captured_indexof_string")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured string for indexOf"))?
            .clone();
        let substring = context.env.get("substring")
            .ok_or_else(|| CarbonError::runtime_error("Missing substring parameter for indexOf"))?
            .clone();

        match (string, substring) {
            (Value::String(s), Value::String(sub)) => {
                // Character position, matching length() and substring
                match s.find(&sub) {
                    Some(byte_idx) => Ok(Value::Int(s[..byte_idx].chars().count() as i64)),
                    None => Ok(Value::Int(-1)),
                }
            }
            (Value::Array(arr), element) => {
                for (i, item) in arr.iter().enumerate() {
                    if self.values_equal(item, &element) {
                        return Ok(Value::Int(i as i64));
                    }
                }
                Ok(Value::Int(-1))
            }
            _ => Err(CarbonError::type_error("indexOf requires a string and substring, or array and element")),
        }
    }

    fn builtin_replace_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let string = context.env.get("__captured_replace_string")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured string for replace"))?
            .clone();
        let old = context.env.get("old")
            .ok_or_else(|| CarbonError::runtime_error("Missing old parameter for replace"))?
            .clone();
        let new = context.env.get("new")
            .ok_or_else(|| CarbonError::runtime_error("Missing new parameter for replace"))?
            .clone();

        match (string, old, new) {
            (Value::String(s), Value::String(old_str), Value::String(new_str)) => {
                Ok(Value::String(s.replace(&old_str, &new_str)))
            }
            _ => Err(CarbonError::type_error("replace requires strings")),
        }
    }

    fn builtin_startswith_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let string = context.env.get("__captured_startswith_string")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured string for startsWith"))?
            .clone();
        let prefix = context.env.get("prefix")
            .ok_or_else(|| CarbonError::runtime_error("Missing prefix parameter for startsWith"))?
            .clone();

        match (string, prefix) {
            (Value::String(s), Value::String(p)) => {
                Ok(Value::Bool(s.starts_with(&p)))
            }
            _ => Err(CarbonError::type_error("startsWith requires strings")),
        }
    }

    fn builtin_endswith_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let string = context.env.get("__captured_endswith_string")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured string for endsWith"))?
            .clone();
        let suffix = context.env.get("suffix")
            .ok_or_else(|| CarbonError::runtime_error("Missing suffix parameter for endsWith"))?
            .clone();

        match (string, suffix) {
            (Value::String(s), Value::String(suf)) => {
                Ok(Value::Bool(s.ends_with(&suf)))
            }
            _ => Err(CarbonError::type_error("endsWith requires strings")),
        }
    }

    fn builtin_concat_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array1 = context.env.get("__captured_concat_array1")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured array1 for concat"))?
            .clone();
        let array2 = context.env.get("array2")
            .ok_or_else(|| CarbonError::runtime_error("Missing array2 parameter for concat"))?
            .clone();

        match (array1, array2) {
            (Value::Array(mut arr1), Value::Array(arr2)) => {
                arr1.extend(arr2);
                Ok(Value::Array(arr1))
            }
            _ => Err(CarbonError::type_error("concat requires arrays")),
        }
    }

    fn builtin_includes_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("__captured_includes_array")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured array for includes"))?
            .clone();
        let element = context.env.get("element")
            .ok_or_else(|| CarbonError::runtime_error("Missing element parameter for includes"))?
            .clone();

        match array {
            Value::Array(arr) => {
                for item in arr {
                    if self.values_equal(&item, &element) {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            _ => Err(CarbonError::type_error("includes requires an array")),
        }
    }

    fn builtin_slice_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let array = context.env.get("__captured_slice_array")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured array for slice"))?
            .clone();
        let start = context.env.get("start")
            .ok_or_else(|| CarbonError::runtime_error("Missing start parameter for slice"))?
            .clone();
        let end = context.env.get("end")
            .ok_or_else(|| CarbonError::runtime_error("Missing end parameter for slice"))?
            .clone();

        match (array, start, end) {
            (Value::Array(arr), Value::Int(start_idx), Value::Int(end_idx)) => {
                let start_idx = start_idx.max(0) as usize;
                let end_idx = end_idx.max(0) as usize;
                let len = arr.len();

                if start_idx >= len {
                    Ok(Value::Array(vec![]))
                } else {
                    let end_idx = end_idx.min(len);
                    Ok(Value::Array(arr[start_idx..end_idx].to_vec()))
                }
            }
            _ => Err(CarbonError::type_error("slice requires an array and integer indices")),
        }
    }

    fn builtin_randomint_implementation(&mut self, context: &mut Context) -> Result<Value> {
        let max = context.env.get("__captured_randomint_max")
            .ok_or_else(|| CarbonError::runtime_error("Missing captured max for randomInt"))?
            .clone();

        match max {
            Value::Int(max_val) => {
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                use std::time::{SystemTime, UNIX_EPOCH};

                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
                let mut hasher = DefaultHasher::new();
                now.hash(&mut hasher);
                let hash = hasher.finish();
                let random_value = (hash % (max_val as u64)) as i64;
                Ok(Value::Int(random_value))
            }
            _ => Err(CarbonError::type_error("randomInt requires an integer")),
        }
    }

    /// Generate automatic getters, setters, and init method for a class
    /// This adds convenient boilerplate methods automatically when a class is defined
    fn generate_automatic_methods(&self, fields: &[String], methods: &mut Vec<(String, String, Expr)>) {
        for field in fields {
            let getter_name = format!("get{}", capitalize_first_letter(field));
            let setter_name = format!("set{}", capitalize_first_letter(field));

            // Check if getter already exists
            if !methods.iter().any(|(name, _, _)| name == &getter_name) {
                let getter_expr = Expr::FieldAccessExpr(
                    Box::new(Expr::ThisExpr),
                    field.clone(),
                );
                methods.push((getter_name, "".to_string(), getter_expr));
            }

            // Check if setter already exists
            if !methods.iter().any(|(name, _, _)| name == &setter_name) {
                // this.field = value  (evaluates to the value)
                let setter_expr = Expr::AssignExpr(
                    Box::new(Expr::FieldAccessExpr(
                        Box::new(Expr::ThisExpr),
                        field.clone(),
                    )),
                    Box::new(Expr::VarExpr("value".to_string())),
                );
                methods.push((setter_name, "value".to_string(), setter_expr));
            }
        }

        // Add init method if it doesn't exist
        if !methods.iter().any(|(name, _, _)| name == "init") {
            // init(value) returns the object itself
            let init_expr = Expr::ThisExpr;
            methods.push(("init".to_string(), "value".to_string(), init_expr));
        }
    }

    // Bitwise operations
    fn eval_bitwise_not(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::Int(!i)),
            _ => Err(CarbonError::type_error("Bitwise NOT requires an integer")),
        }
    }

    fn eval_bitwise_and(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(l), Value::Int(r)) => Ok(Value::Int(l & r)),
            _ => Err(CarbonError::type_error("Bitwise AND requires integers")),
        }
    }

    fn eval_bitwise_or(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(l), Value::Int(r)) => Ok(Value::Int(l | r)),
            _ => Err(CarbonError::type_error("Bitwise OR requires integers")),
        }
    }

    fn eval_bitwise_xor(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(l), Value::Int(r)) => Ok(Value::Int(l ^ r)),
            _ => Err(CarbonError::type_error("Bitwise XOR requires integers")),
        }
    }

    fn eval_bitwise_left_shift(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(l), Value::Int(r)) => {
                if r < 0 || r > 63 {
                    Err(CarbonError::runtime_error("Shift amount must be between 0 and 63"))
                } else {
                    Ok(Value::Int(l << r))
                }
            }
            _ => Err(CarbonError::type_error("Bitwise left shift requires integers")),
        }
    }

    fn eval_bitwise_right_shift(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Int(l), Value::Int(r)) => {
                if r < 0 || r > 63 {
                    Err(CarbonError::runtime_error("Shift amount must be between 0 and 63"))
                } else {
                    Ok(Value::Int(l >> r))
                }
            }
            _ => Err(CarbonError::type_error("Bitwise right shift requires integers")),
        }
    }

    // Number base conversion functions
    fn eval_to_binary(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::String(format!("{:b}", i))),
            Value::Real(f) => Ok(Value::String(format!("{:b}", f as i64))),
            _ => Err(CarbonError::type_error("toBinary requires a number")),
        }
    }

    fn eval_to_hex(&self, value: Value) -> Result<Value> {
        match value {
            Value::Int(i) => Ok(Value::String(format!("{:X}", i))),
            Value::Real(f) => Ok(Value::String(format!("{:X}", f as i64))),
            _ => Err(CarbonError::type_error("toHex requires a number")),
        }
    }

    fn eval_to_decimal(&self, value: Value) -> Result<Value> {
        match value {
            Value::String(s) => {
                // Try to parse as binary first (if it starts with 0b or contains only 0s and 1s)
                if s.starts_with("0b") {
                    match i64::from_str_radix(&s[2..], 2) {
                        Ok(i) => Ok(Value::Int(i)),
                        Err(_) => Err(CarbonError::runtime_error("Invalid binary string")),
                    }
                } else if s.starts_with("0x") || s.chars().all(|c| c.is_ascii_hexdigit()) {
                    // Try to parse as hexadecimal
                    let hex_str = if s.starts_with("0x") { &s[2..] } else { &s };
                    match i64::from_str_radix(hex_str, 16) {
                        Ok(i) => Ok(Value::Int(i)),
                        Err(_) => Err(CarbonError::runtime_error("Invalid hexadecimal string")),
                    }
                } else if s.chars().all(|c| c == '0' || c == '1') && s.len() <= 64 {
                    // Try to parse as binary (limit to 64 bits)
                    match i64::from_str_radix(&s, 2) {
                        Ok(i) => Ok(Value::Int(i)),
                        Err(_) => Err(CarbonError::runtime_error("Invalid binary string")),
                    }
                } else {
                    Err(CarbonError::runtime_error("String is not a valid binary or hexadecimal number"))
                }
            }
            _ => Err(CarbonError::type_error("toDecimal requires a string")),
        }
    }

    // Sum function for data structures
    fn eval_sum(&self, value: Value) -> Result<Value> {
        match value {
            Value::Array(arr) => {
                let mut sum = 0i64;
                let mut float_sum = 0.0f64;
                let mut is_float = false;

                for val in arr {
                    match val {
                        Value::Int(i) => {
                            if is_float {
                                float_sum += i as f64;
                            } else {
                                sum += i;
                            }
                        }
                        Value::Real(f) => {
                            if !is_float {
                                float_sum = sum as f64 + f;
                                is_float = true;
                            } else {
                                float_sum += f;
                            }
                        }
                        _ => return Err(CarbonError::type_error("sum() can only be applied to arrays of numbers")),
                    }
                }

                if is_float {
                    Ok(Value::Real(float_sum))
                } else {
                    Ok(Value::Int(sum))
                }
            }
            Value::ArrayList(list) => {
                let mut sum = 0i64;
                let mut float_sum = 0.0f64;
                let mut is_float = false;

                for val in list {
                    match val {
                        Value::Int(i) => {
                            if is_float {
                                float_sum += i as f64;
                            } else {
                                sum += i;
                            }
                        }
                        Value::Real(f) => {
                            if !is_float {
                                float_sum = sum as f64 + f;
                                is_float = true;
                            } else {
                                float_sum += f;
                            }
                        }
                        _ => return Err(CarbonError::type_error("sum() can only be applied to arrays of numbers")),
                    }
                }

                if is_float {
                    Ok(Value::Real(float_sum))
                } else {
                    Ok(Value::Int(sum))
                }
            }
            Value::Set(set) => {
                let mut sum = 0i64;
                let mut float_sum = 0.0f64;
                let mut is_float = false;

                for str_val in set {
                    // Try to parse the string as a number
                    if let Ok(i) = str_val.parse::<i64>() {
                        if is_float {
                            float_sum += i as f64;
                        } else {
                            sum += i;
                        }
                    } else if let Ok(f) = str_val.parse::<f64>() {
                        if !is_float {
                            float_sum = sum as f64 + f;
                            is_float = true;
                        } else {
                            float_sum += f;
                        }
                    } else {
                        return Err(CarbonError::type_error("sum() can only be applied to sets of numbers"));
                    }
                }

                if is_float {
                    Ok(Value::Real(float_sum))
                } else {
                    Ok(Value::Int(sum))
                }
            }
            Value::Stack(stack) => {
                let mut sum = 0i64;
                let mut float_sum = 0.0f64;
                let mut is_float = false;

                for val in stack {
                    match val {
                        Value::Int(i) => {
                            if is_float {
                                float_sum += i as f64;
                            } else {
                                sum += i;
                            }
                        }
                        Value::Real(f) => {
                            if !is_float {
                                float_sum = sum as f64 + f;
                                is_float = true;
                            } else {
                                float_sum += f;
                            }
                        }
                        _ => return Err(CarbonError::type_error("sum() can only be applied to stacks of numbers")),
                    }
                }

                if is_float {
                    Ok(Value::Real(float_sum))
                } else {
                    Ok(Value::Int(sum))
                }
            }
            Value::Queue(queue) => {
                let mut sum = 0i64;
                let mut float_sum = 0.0f64;
                let mut is_float = false;

                for val in queue {
                    match val {
                        Value::Int(i) => {
                            if is_float {
                                float_sum += i as f64;
                            } else {
                                sum += i;
                            }
                        }
                        Value::Real(f) => {
                            if !is_float {
                                float_sum = sum as f64 + f;
                                is_float = true;
                            } else {
                                float_sum += f;
                            }
                        }
                        _ => return Err(CarbonError::type_error("sum() can only be applied to queues of numbers")),
                    }
                }

                if is_float {
                    Ok(Value::Real(float_sum))
                } else {
                    Ok(Value::Int(sum))
                }
            }
            _ => Err(CarbonError::type_error("sum() can only be applied to arrays, arraylists, sets, stacks, or queues")),
        }
    }

    // Pointer operations

    /// Resolves an assignable expression ("place") to its storage cell:
    /// a variable, an object field, or the target of a pointer.
    fn eval_place(&mut self, context: &mut Context, expr: Expr) -> Result<Slot> {
        match expr {
            Expr::VarExpr(name) => context.env.slot(&name)
                .ok_or_else(|| CarbonError::undefined_variable(&name)),
            Expr::ThisExpr => context.env.slot("this")
                .ok_or_else(|| CarbonError::runtime_error("'this' is not available in this context")),
            Expr::FieldAccessExpr(object_expr, field_name) => {
                match self.eval_expr(context, *object_expr)? {
                    Value::Object { fields, .. } => fields.slot(&field_name)
                        .ok_or_else(|| CarbonError::runtime_error(&format!("Field '{}' not found", field_name))),
                    _ => Err(CarbonError::type_error("Field access requires an object")),
                }
            }
            Expr::DerefExpr(ptr_expr) => {
                match self.eval_expr(context, *ptr_expr)? {
                    Value::Pointer(ptr) => Ok(ptr.0),
                    Value::NullPointer | Value::Null => Err(CarbonError::runtime_error("Cannot dereference null pointer")),
                    _ => Err(CarbonError::type_error("Dereference operator (*) can only be applied to pointers")),
                }
            }
            _ => Err(CarbonError::runtime_error(
                "Cannot take the address of, or assign to, a temporary value: use a variable, a field or *pointer",
            )),
        }
    }

    fn eval_dereference(&self, value: Value) -> Result<Value> {
        match value {
            Value::Pointer(ptr) => Ok(ptr.get()),
            Value::NullPointer | Value::Null => Err(CarbonError::runtime_error("Cannot dereference null pointer")),
            _ => Err(CarbonError::type_error("Dereference operator (*) can only be applied to pointers")),
        }
    }

    fn eval_pointer_assignment(&self, ptr_value: Value, new_value: Value) -> Result<Value> {
        match ptr_value {
            Value::Pointer(ptr) => {
                ptr.set(new_value.clone());
                Ok(new_value)
            }
            Value::NullPointer | Value::Null => Err(CarbonError::runtime_error("Cannot dereference null pointer")),
            _ => Err(CarbonError::type_error("Assignment target must be a pointer")),
        }
    }

    /// Pointer arithmetic is deliberately unsupported: a pointer refers to a
    /// single variable or field, not to a block of memory, so there is no
    /// neighbouring element for `p + 1` to point at.
    fn eval_pointer_arithmetic(&self, ptr_value: Value) -> Result<Value> {
        match ptr_value {
            Value::Pointer(_) | Value::NullPointer => Err(CarbonError::runtime_error(
                "Pointer arithmetic is not supported: a pointer refers to a single variable or field, not to a block of memory",
            )),
            _ => Err(CarbonError::type_error("Pointer arithmetic requires a pointer")),
        }
    }

    /// Pointers are equal when they point at the same storage cell.
    fn eval_pointer_equality(&self, left: Value, right: Value) -> Result<Value> {
        match (left, right) {
            (Value::Pointer(ptr1), Value::Pointer(ptr2)) => Ok(Value::Bool(ptr1 == ptr2)),
            (Value::NullPointer, Value::NullPointer) => Ok(Value::Bool(true)),
            (Value::Pointer(_), Value::NullPointer) | (Value::NullPointer, Value::Pointer(_)) => {
                Ok(Value::Bool(false))
            }
            _ => Err(CarbonError::type_error("Pointer comparison requires two pointers")),
        }
    }
}

/// Helper function to capitalize the first letter of a string
fn capitalize_first_letter(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// Whether `value` fits the declared type `ty`. Collection element types are
/// checked where the elements are stored as values; Set elements and Map keys
/// are stored as strings, so only Map values are checked.
fn value_matches_type(value: &Value, ty: &Type) -> bool {
    fn all<'a>(mut items: impl Iterator<Item = &'a Value>, inner: &Type) -> bool {
        items.all(|v| value_matches_type(v, inner))
    }
    match (ty, value) {
        (Type::GenericType(_), _) => true,
        (Type::IntType, Value::Int(_)) => true,
        (Type::BoolType, Value::Bool(_)) => true,
        (Type::StringType, Value::String(_)) => true,
        (Type::ArrayType(inner), Value::Array(items)) => all(items.iter(), inner),
        (Type::ArrayListType(inner), Value::ArrayList(items)) => all(items.iter(), inner),
        (Type::StackType(inner), Value::Stack(items)) => all(items.iter(), inner),
        (Type::QueueType(inner), Value::Queue(items)) => all(items.iter(), inner),
        (Type::TupleType(types), Value::Tuple(items)) => {
            types.len() == items.len() && types.iter().zip(items).all(|(t, v)| value_matches_type(v, t))
        }
        (Type::SetType(_), Value::Set(_)) => true,
        (Type::MapType(_, val_ty), Value::Map(map)) => all(map.values(), val_ty),
        (Type::LinkedListType(inner), Value::LinkedList(head)) => {
            let mut node = head.as_deref();
            while let Some(n) = node {
                if !value_matches_type(&n.value, inner) {
                    return false;
                }
                node = n.next.as_deref();
            }
            true
        }
        (Type::PointerType(_), Value::Pointer(_) | Value::NullPointer) => true,
        _ => false,
    }
}

/// A value's type written the way Carbon type annotations spell it, for errors.
fn describe_value_type(value: &Value) -> String {
    match value {
        Value::Int(_) => "int".to_string(),
        Value::Real(_) => "float".to_string(),
        Value::Bool(_) => "bool".to_string(),
        Value::String(_) => "string".to_string(),
        Value::Tuple(items) => format!(
            "({})",
            items.iter().map(describe_value_type).collect::<Vec<_>>().join(", ")
        ),
        Value::Print(_) => "the result of print (no value)".to_string(),
        other => other.type_name().to_string(),
    }
}

fn check_return_type(value: &Value, types: &[Type]) -> Result<()> {
    // Go-style error handling: a function may return err(...) whatever its declared type.
    if value.is_error() {
        return Ok(());
    }
    let ok = match types {
        [] => true,
        [single] => value_matches_type(value, single),
        many => value_matches_type(value, &Type::TupleType(many.to_vec())),
    };
    if ok {
        return Ok(());
    }
    let declared = match types {
        [single] => single.to_string(),
        many => Type::TupleType(many.to_vec()).to_string(),
    };
    Err(CarbonError::type_error(&format!(
        "function declared to return {} but returned {}",
        declared, describe_value_type(value)
    )))
}
