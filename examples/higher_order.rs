// Demonstrates: first-class functions, anonymous functions, higher-order patterns
use miloo::Engine;

fn main() {
    let mut engine = Engine::new();

    engine.eval(r#"
        import sys
        import vec

        fn map_vec(arr, f) {
            result = []
            i = 0
            while i < vec.len(arr) {
                vec.push(result, f(arr[i]))
                i = i + 1
            }
            result
        }

        fn filter_vec(arr, pred) {
            result = []
            i = 0
            while i < vec.len(arr) {
                if pred(arr[i]) {
                    vec.push(result, arr[i])
                }
                i = i + 1
            }
            result
        }

        fn reduce_vec(arr, f, init) {
            acc = init
            i = 0
            while i < vec.len(arr) {
                acc = f(acc, arr[i])
                i = i + 1
            }
            acc
        }

        fn print_vec(arr) {
            i = 0
            while i < vec.len(arr) {
                sys.print(arr[i])
                i = i + 1
            }
        }

        nums = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]

        doubled = map_vec(nums, fn(x) { x * 2 })
        sys.print("doubled:")
        print_vec(doubled)

        evens = filter_vec(nums, fn(x) { x % 2 == 0 })
        sys.print("evens:")
        print_vec(evens)

        sum = reduce_vec(nums, fn(acc, x) { acc + x }, 0)
        sys.print("sum:")
        sys.print(sum)

        // compose: sum of squares of even numbers
        evens_sq = map_vec(filter_vec(nums, fn(x) { x % 2 == 0 }), fn(x) { x * x })
        result = reduce_vec(evens_sq, fn(acc, x) { acc + x }, 0)
        sys.print("sum of squares of evens:")
        sys.print(result)
    "#).unwrap();
}
