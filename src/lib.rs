pub mod api;
pub mod ast;
pub mod bytecode;
pub mod compiler;
pub mod lexer;
pub mod parser;
pub mod runtime;
pub mod value;
pub mod vm;

pub use api::{Engine, MilooError};
pub use value::Value;

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::new()
    }

    fn eval(src: &str) -> value::Value {
        engine().eval(src).unwrap()
    }

    fn eval_err(src: &str) -> String {
        match engine().eval(src) {
            Err(e) => format!("{}", e),
            Ok(v) => panic!("expected error, got: {}", v),
        }
    }

    // ── literals ──────────────────────────────────────────────────────────────

    #[test]
    fn int_literal() {
        assert!(matches!(eval("42"), value::Value::Int(42)));
    }

    #[test]
    fn float_literal() {
        assert!(matches!(eval("3.14"), value::Value::Float(f) if (f - 3.14).abs() < 1e-9));
    }

    #[test]
    fn bool_literals() {
        assert!(matches!(eval("true"), value::Value::Bool(true)));
        assert!(matches!(eval("false"), value::Value::Bool(false)));
    }

    #[test]
    fn null_literal() {
        assert!(matches!(eval("null"), value::Value::Null));
    }

    #[test]
    fn string_literal() {
        if let value::Value::Str(s) = eval(r#""hello""#) {
            assert_eq!(*s, "hello");
        } else {
            panic!();
        }
    }

    // ── arithmetic ────────────────────────────────────────────────────────────

    #[test]
    fn arithmetic_int() {
        assert!(matches!(eval("2 + 3"), value::Value::Int(5)));
        assert!(matches!(eval("10 - 4"), value::Value::Int(6)));
        assert!(matches!(eval("3 * 4"), value::Value::Int(12)));
        assert!(matches!(eval("10 / 3"), value::Value::Int(3)));
    }

    #[test]
    fn arithmetic_float_promotion() {
        assert!(matches!(eval("1 + 1.5"), value::Value::Float(f) if (f - 2.5).abs() < 1e-9));
        assert!(matches!(eval("1.5 + 1"), value::Value::Float(f) if (f - 2.5).abs() < 1e-9));
    }

    #[test]
    fn string_concat() {
        if let value::Value::Str(s) = eval(r#""hello" + " world""#) {
            assert_eq!(*s, "hello world");
        } else {
            panic!();
        }
    }

    #[test]
    fn neg_unary() {
        assert!(matches!(eval("-5"), value::Value::Int(-5)));
    }

    #[test]
    fn division_by_zero() {
        let e = eval_err("1 / 0");
        assert!(e.contains("division by zero"), "got: {}", e);
    }

    // ── comparison + logical ──────────────────────────────────────────────────

    #[test]
    fn comparison() {
        assert!(matches!(eval("1 < 2"), value::Value::Bool(true)));
        assert!(matches!(eval("2 <= 2"), value::Value::Bool(true)));
        assert!(matches!(eval("3 > 2"), value::Value::Bool(true)));
        assert!(matches!(eval("3 >= 4"), value::Value::Bool(false)));
        assert!(matches!(eval("1 == 1"), value::Value::Bool(true)));
        assert!(matches!(eval("1 != 2"), value::Value::Bool(true)));
    }

    #[test]
    fn logical_and_short_circuit() {
        // right side never evaluated if left is false
        assert!(matches!(eval("false && true"), value::Value::Bool(false)));
        assert!(matches!(eval("true && true"), value::Value::Bool(true)));
    }

    #[test]
    fn logical_or_short_circuit() {
        assert!(matches!(eval("true || false"), value::Value::Bool(true)));
        assert!(matches!(eval("false || false"), value::Value::Bool(false)));
    }

    #[test]
    fn logical_not() {
        assert!(matches!(eval("!true"), value::Value::Bool(false)));
        assert!(matches!(eval("!false"), value::Value::Bool(true)));
        assert!(matches!(eval("!null"), value::Value::Bool(true)));
        assert!(matches!(eval("!0"), value::Value::Bool(true)));
    }

    // ── global variables (D2: outside fn → global) ───────────────────────────

    #[test]
    fn global_assign_read() {
        assert!(matches!(eval("x = 10\nx"), value::Value::Int(10)));
    }

    // ── functions ─────────────────────────────────────────────────────────────

    #[test]
    fn named_fn_and_call() {
        let v = eval("fn add(a, b) { a + b }\nadd(3, 4)");
        assert!(matches!(v, value::Value::Int(7)));
    }

    #[test]
    fn implicit_return_last_expr() {
        let v = eval("fn f() { 42 }\nf()");
        assert!(matches!(v, value::Value::Int(42)));
    }

    #[test]
    fn explicit_return() {
        let v = eval("fn f(x) { return x * 2 }\nf(5)");
        assert!(matches!(v, value::Value::Int(10)));
    }

    #[test]
    fn arity_mismatch_error() {
        let e = eval_err("fn f(a, b) { a + b }\nf(1)");
        assert!(e.contains("2") && e.contains("1"), "got: {}", e);
    }

    #[test]
    fn anonymous_fn() {
        let v = eval("double = fn(x) { x * 2 }\ndouble(6)");
        assert!(matches!(v, value::Value::Int(12)));
    }

    #[test]
    fn recursive_fn() {
        let v = eval(
            r#"
            fn fact(n) {
                if n <= 1 { return 1 }
                n * fact(n - 1)
            }
            fact(5)
        "#,
        );
        assert!(matches!(v, value::Value::Int(120)));
    }

    // ── D1: no upvalue ────────────────────────────────────────────────────────

    #[test]
    fn fn_cannot_capture_outer_local() {
        // outer is a global here, inner fn can read it
        let v = eval(
            r#"
            outer = 99
            fn f() { outer }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Int(99)));
    }

    // ── D2: function-level scope ──────────────────────────────────────────────

    #[test]
    fn if_block_no_new_scope() {
        // x declared inside if is visible after
        let v = eval(
            r#"
            fn f() {
                if true {
                    x = 1
                }
                x
            }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Int(1)));
    }

    #[test]
    fn var_hoisting_reads_null_before_assign() {
        // design doc: pre-scan means x is Null before assignment
        let v = eval(
            r#"
            fn f() {
                a = x
                x = 42
                a
            }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Null));
    }

    // ── if / else ─────────────────────────────────────────────────────────────

    #[test]
    fn if_else_as_stmt() {
        let v = eval(
            r#"
            fn f(n) {
                if n > 0 { return 1 }
                else { return -1 }
            }
            f(5)
        "#,
        );
        assert!(matches!(v, value::Value::Int(1)));
    }

    #[test]
    fn if_without_else_returns_null() {
        let v = eval(
            r#"
            fn f() {
                if false { 1 }
            }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Null));
    }

    #[test]
    fn else_if_chain() {
        let v = eval(
            r#"
            fn grade(n) {
                if n >= 90 { return "A" }
                else if n >= 80 { return "B" }
                else { return "C" }
            }
            grade(85)
        "#,
        );
        if let value::Value::Str(s) = v {
            assert_eq!(*s, "B");
        } else {
            panic!();
        }
    }

    // ── while / break / continue ──────────────────────────────────────────────

    #[test]
    fn while_loop_sum() {
        let v = eval(
            r#"
            fn sum(n) {
                i = 0
                s = 0
                while i < n {
                    s = s + i
                    i = i + 1
                }
                s
            }
            sum(100)
        "#,
        );
        assert!(matches!(v, value::Value::Int(4950)));
    }

    #[test]
    fn while_break() {
        let v = eval(
            r#"
            fn f() {
                i = 0
                while true {
                    if i == 3 { break }
                    i = i + 1
                }
                i
            }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Int(3)));
    }

    #[test]
    fn while_continue() {
        let v = eval(
            r#"
            fn f() {
                i = 0
                s = 0
                while i < 10 {
                    i = i + 1
                    if i == 5 { continue }
                    s = s + 1
                }
                s
            }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Int(9)));
    }

    // ── Vec (D3: reference semantics) ─────────────────────────────────────────

    #[test]
    fn vec_literal_and_index() {
        let v = eval("[1, 2, 3][1]");
        assert!(matches!(v, value::Value::Int(2)));
    }

    #[test]
    fn vec_index_assign() {
        let v = eval(
            r#"
            v = [1, 2, 3]
            v[0] = 99
            v[0]
        "#,
        );
        assert!(matches!(v, value::Value::Int(99)));
    }

    #[test]
    fn vec_reference_semantics() {
        // assigning vec shares the reference (D3)
        let v = eval(
            r#"
            a = [1, 2, 3]
            b = a
            b[0] = 99
            a[0]
        "#,
        );
        assert!(matches!(v, value::Value::Int(99)));
    }

    // ── Map (D3: reference semantics) ─────────────────────────────────────────

    #[test]
    fn map_literal_and_field() {
        let v = eval(r#"{"x": 10, "y": 20}.x"#);
        assert!(matches!(v, value::Value::Int(10)));
    }

    #[test]
    fn map_field_assign() {
        let v = eval(
            r#"
            m = {"a": 1}
            m.a = 42
            m.a
        "#,
        );
        assert!(matches!(v, value::Value::Int(42)));
    }

    #[test]
    fn map_reference_semantics() {
        let v = eval(
            r#"
            a = {"x": 1}
            b = a
            b.x = 99
            a.x
        "#,
        );
        assert!(matches!(v, value::Value::Int(99)));
    }

    // ── D4: ? operator ────────────────────────────────────────────────────────

    #[test]
    fn try_unwraps_ok() {
        // non-Result values pass through ? unchanged
        let v = eval(
            r#"
            fn f() { 42? }
            f()
        "#,
        );
        assert!(matches!(v, value::Value::Int(42)));
    }

    #[test]
    fn try_outside_fn_is_compile_error() {
        let e = eval_err("x? ");
        assert!(e.contains("function"), "got: {}", e);
    }

    // ── D5: import ────────────────────────────────────────────────────────────

    #[test]
    fn import_sys_print() {
        // Just verify it doesn't error; output goes to stdout
        engine()
            .eval(
                r#"
            import sys
            sys.print("test")
        "#,
            )
            .unwrap();
    }

    #[test]
    fn import_vec_operations() {
        let v = eval(
            r#"
            import vec
            v = [1, 2, 3]
            vec.push(v, 4)
            vec.len(v)
        "#,
        );
        assert!(matches!(v, value::Value::Int(4)));
    }

    #[test]
    fn import_vec_pop() {
        let v = eval(
            r#"
            import vec
            v = [1, 2, 3]
            vec.pop(v)
        "#,
        );
        assert!(matches!(v, value::Value::Int(3)));
    }

    #[test]
    fn import_map_operations() {
        let v = eval(
            r#"
            import map
            m = {"a": 1}
            map.set(m, "b", 2)
            map.get(m, "b")
        "#,
        );
        assert!(matches!(v, value::Value::Int(2)));
    }

    #[test]
    fn import_map_keys() {
        let v = eval(
            r#"
            import map
            import vec
            m = {"x": 1, "y": 2}
            ks = map.keys(m)
            vec.len(ks)
        "#,
        );
        assert!(matches!(v, value::Value::Int(2)));
    }

    #[test]
    fn import_unknown_module_gives_null() {
        let v = eval("import no_such_module");
        assert!(matches!(v, value::Value::Null));
    }

    #[test]
    fn register_global_native_fn_direct_call() {
        let mut engine = engine();
        engine.register("double", |args| {
            if let Some(value::Value::Int(n)) = args.first() {
                return value::Value::Int(n * 2);
            }
            value::Value::Null
        });
        let v = engine.eval("double(21)").unwrap();
        assert!(matches!(v, value::Value::Int(42)));
    }

    // ── error handling ────────────────────────────────────────────────────────

    #[test]
    fn undefined_variable_runtime_error() {
        let e = eval_err("no_such_var");
        assert!(e.contains("undefined"), "got: {}", e);
    }

    #[test]
    fn type_error_add() {
        let e = eval_err("1 + true");
        assert!(
            e.contains("type error") || e.contains("cannot"),
            "got: {}",
            e
        );
    }

    #[test]
    fn break_outside_loop_compile_error() {
        let e = eval_err("fn f() { break }\nf()");
        assert!(e.contains("break"), "got: {}", e);
    }

    #[test]
    fn continue_outside_loop_compile_error() {
        let e = eval_err("fn f() { continue }\nf()");
        assert!(e.contains("continue"), "got: {}", e);
    }

    // ── operator precedence ───────────────────────────────────────────────────

    #[test]
    fn precedence_mul_over_add() {
        assert!(matches!(eval("2 + 3 * 4"), value::Value::Int(14)));
    }

    #[test]
    fn precedence_parens() {
        assert!(matches!(eval("(2 + 3) * 4"), value::Value::Int(20)));
    }

    #[test]
    fn precedence_unary_neg() {
        assert!(matches!(eval("-2 * 3"), value::Value::Int(-6)));
    }

    #[test]
    fn chained_calls() {
        let v = eval(
            r#"
            fn inc(x) { x + 1 }
            inc(inc(inc(0)))
        "#,
        );
        assert!(matches!(v, value::Value::Int(3)));
    }

    // ── multiline scripts ─────────────────────────────────────────────────────

    #[test]
    fn design_doc_example() {
        // Exact example from design.md section 9
        let mut e = Engine::new();
        e.eval(
            r#"
            import sys

            fn sum(n) {
                i = 0
                s = 0
                while i < n {
                    s = s + i
                    i = i + 1
                }
                s
            }

            sys.print(sum(100))
        "#,
        )
        .unwrap();
    }

    // ── prototype method calls ────────────────────────────────────────────────

    #[test]
    fn vec_method_push_and_len() {
        let v = eval(
            r#"
            v = [1, 2, 3]
            v.push(4)
            v.len()
        "#,
        );
        assert!(matches!(v, value::Value::Int(4)));
    }

    #[test]
    fn vec_method_pop() {
        let v = eval(
            r#"
            v = [1, 2, 3]
            v.pop()
        "#,
        );
        assert!(matches!(v, value::Value::Int(3)));
    }

    #[test]
    fn vec_method_compatible_with_old_syntax() {
        let v = eval(
            r#"
            import vec
            v = [1, 2, 3]
            v.push(4)
            vec.push(v, 5)
            v.len()
        "#,
        );
        assert!(matches!(v, value::Value::Int(5)));
    }

    #[test]
    fn map_method_set_and_get() {
        let v = eval(
            r#"
            m = {"a": 1}
            m.set("b", 2)
            m.get("b")
        "#,
        );
        assert!(matches!(v, value::Value::Int(2)));
    }

    #[test]
    fn map_method_keys() {
        let v = eval(
            r#"
            m = {"x": 1, "y": 2}
            ks = m.keys()
            ks.len()
        "#,
        );
        assert!(matches!(v, value::Value::Int(2)));
    }
}
