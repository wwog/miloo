use miloo::{Engine, Value};

fn main() {
    let mut engine = Engine::new();

    engine.register("hello", |args| {
        println!("Hello, world!");
        Value::Null
    });

    engine.register_module(
        "math",
        vec![(
            "add",
            Box::new(|args| {
                if let (Some(Value::Int(a)), Some(Value::Int(b))) = (args.get(0), args.get(1)) {
                    Value::Int(a + b)
                } else {
                    Value::Null
                }
            }),
        )],
    );

    let result = engine.eval(
        r#"
        import sys
        hello()
        arr1= [1,2,3,]
        arr1.push(4)
        sys.print(arr1)
    "#,
    );

    match result {
        Ok(v) => println!("=> {}", v),
        Err(e) => eprintln!("Error: {}", e),
    }
}
