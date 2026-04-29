// Demonstrates: Engine::register with shared Rust state, calling back into Rust
use miloo::Engine;
use miloo::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let mut engine = Engine::new();

    // Shared log buffer accessible from both Rust and script
    let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![]));

    let log_write = Rc::clone(&log);
    engine.register("log", move |args: &[Value]| {
        let msg = match args.first() {
            Some(v) => format!("{}", v),
            None    => String::new(),
        };
        log_write.borrow_mut().push(msg);
        Value::Null
    });

    // Counter backed by Rust state
    let counter: Rc<RefCell<i64>> = Rc::new(RefCell::new(0));

    let counter_inc = Rc::clone(&counter);
    engine.register("counter_inc", move |_args: &[Value]| {
        *counter_inc.borrow_mut() += 1;
        Value::Null
    });

    let counter_get = Rc::clone(&counter);
    engine.register("counter_get", move |_args: &[Value]| {
        Value::Int(*counter_get.borrow())
    });

    engine.eval(r#"
        import sys

        fn process(items) {
            i = 0
            while i < 5 {
                counter_inc()
                log("processing item")
                i = i + 1
            }
        }

        process(null)
        log("done")
        sys.print(counter_get())
    "#).unwrap();

    // Read back the log from Rust
    println!("--- log buffer ---");
    for line in log.borrow().iter() {
        println!("{}", line);
    }
}
