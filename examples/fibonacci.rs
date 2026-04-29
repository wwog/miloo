// Demonstrates: recursion, Vec as a memo table, D3 reference semantics
use miloo::Engine;

fn main() {
    let mut engine = Engine::new();

    // Fibonacci with memoization using a Vec (D3: Vec has reference semantics)
    engine.eval(r#"
        import sys
        import vec

        fn make_memo(size) {
            memo = []
            i = 0
            while i < size {
                vec.push(memo, -1)
                i = i + 1
            }
            memo
        }

        fn fib(memo, n) {
            if n <= 1 {
                return n
            }
            cached = memo[n]
            if cached != -1 {
                return cached
            }
            result = fib(memo, n - 1) + fib(memo, n - 2)
            memo[n] = result
            result
        }

        memo = make_memo(30)
        sys.print(fib(memo, 10))
        sys.print(fib(memo, 20))
    "#).unwrap();
}
