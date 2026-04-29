// Demonstrates: D1 (no upvalue), D2 (function-level scope), D4 (? operator)
use miloo::Engine;
use miloo::value::Value;

fn main() {
    let mut engine = Engine::new();

    // D5: register a "db" module that returns Ok/Err results
    engine.register_module("db", vec![
        ("query", Box::new(|args: &[Value]| {
            match args.get(0) {
                Some(Value::Int(id)) if *id > 0 => {
                    Value::Ok(Box::new(Value::Str(std::rc::Rc::new(
                        format!("user_{}", id)
                    ))))
                }
                _ => Value::Err(Box::new(Value::Str(std::rc::Rc::new(
                    "invalid id".to_string()
                )))),
            }
        })),
    ]);

    // D1: global 'prefix' is accessible from any function
    // D2: variable 'result' declared inside if is visible after (function-level scope)
    // D4: ? can only be used inside functions
    let result = engine.eval(r#"
        import sys
        import db

        prefix = "Hello, "

        fn greet(id) {
            name = db.query(id)?
            prefix + name
        }

        fn safe_greet(id) {
            result = greet(id)
            if result != null {
                sys.print(result)
            }
            result
        }

        safe_greet(42)
    "#).unwrap();

    println!("Rust received: {}", result);
}
