use miloo::Engine;

fn main() {
    let mut engine = Engine::new();

    engine.eval(r#"
        import sys

        fn fizzbuzz(n) {
            i = 1
            while i <= n {
                if i % 3 == 0 && i % 5 == 0 {
                    sys.print("FizzBuzz")
                } else if i % 3 == 0 {
                    sys.print("Fizz")
                } else if i % 5 == 0 {
                    sys.print("Buzz")
                } else {
                    sys.print(i)
                }
                i = i + 1
            }
        }

        fizzbuzz(20)
    "#).unwrap();
}
