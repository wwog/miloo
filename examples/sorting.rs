// Demonstrates: Vec operations, sorting via bubble sort, D3 reference semantics
use miloo::Engine;

fn main() {
    let mut engine = Engine::new();

    engine.eval(r#"
        import sys
        import vec

        fn bubble_sort(arr) {
            n = vec.len(arr)
            i = 0
            while i < n {
                j = 0
                while j < n - i - 1 {
                    if arr[j] > arr[j + 1] {
                        tmp = arr[j]
                        arr[j] = arr[j + 1]
                        arr[j + 1] = tmp
                    }
                    j = j + 1
                }
                i = i + 1
            }
        }

        fn print_vec(arr) {
            n = vec.len(arr)
            i = 0
            while i < n {
                sys.print(arr[i])
                i = i + 1
            }
        }

        data = [64, 34, 25, 12, 22, 11, 90]
        bubble_sort(data)
        print_vec(data)
    "#).unwrap();
}
