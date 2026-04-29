// Demonstrates: Map as records/objects, D3 reference semantics, native module registration
use miloo::Engine;
use miloo::value::Value;

fn main() {
    let mut engine = Engine::new();

    // Register a math module with sqrt and pow
    engine.register_module("math", vec![
        ("sqrt", Box::new(|args: &[Value]| {
            match args.get(0) {
                Some(Value::Float(x)) => Value::Float(x.sqrt()),
                Some(Value::Int(x))   => Value::Float((*x as f64).sqrt()),
                _ => Value::Null,
            }
        })),
        ("pow", Box::new(|args: &[Value]| {
            match (args.get(0), args.get(1)) {
                (Some(Value::Float(base)), Some(Value::Int(exp))) => Value::Float(base.powi(*exp as i32)),
                (Some(Value::Int(base)),   Some(Value::Int(exp))) => Value::Int(base.pow(*exp as u32)),
                _ => Value::Null,
            }
        })),
    ]);

    engine.eval(r#"
        import sys
        import math

        fn make_point(x, y) {
            {"x": x, "y": y}
        }

        fn distance(p1, p2) {
            dx = p2.x - p1.x
            dy = p2.y - p1.y
            math.sqrt(math.pow(dx, 2) + math.pow(dy, 2))
        }

        a = make_point(0.0, 0.0)
        b = make_point(3.0, 4.0)
        sys.print(distance(a, b))

        // D3: reference semantics - both c and b point to the same map
        c = b
        c.x = 6.0
        sys.print(b.x)
    "#).unwrap();
}
