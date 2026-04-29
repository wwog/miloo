// Demonstrates: Map as frequency table, string keys, multiple eval calls
use miloo::Engine;
use miloo::value::Value;

fn main() {
    let mut engine = Engine::new();

    // word_count returns a Map of word -> count
    let result = engine.eval(r#"
        import map
        import vec

        fn word_count(words) {
            counts = {}
            i = 0
            while i < vec.len(words) {
                w = words[i]
                cur = map.get(counts, w)
                if cur == null {
                    map.set(counts, w, 1)
                } else {
                    map.set(counts, w, cur + 1)
                }
                i = i + 1
            }
            counts
        }

        words = ["the", "quick", "brown", "fox", "the", "fox", "jumped", "over", "the", "lazy", "dog", "the"]
        word_count(words)
    "#).unwrap();

    // Read the map back in Rust
    if let Value::Map(m) = result {
        let mut pairs: Vec<(String, i64)> = m
            .borrow()
            .iter()
            .filter_map(|(k, v)| {
                if let Value::Int(n) = v { Some((k.clone(), *n)) } else { None }
            })
            .collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        println!("word frequencies (sorted):");
        for (word, count) in pairs {
            println!("  {:10} {}", word, count);
        }
    }

    // Second eval — engine state is fresh (modules not polluted)
    let total = engine.eval(r#"
        import map
        import vec

        fn sum_values(m) {
            ks = map.keys(m)
            total = 0
            i = 0
            while i < vec.len(ks) {
                total = total + map.get(m, ks[i])
                i = i + 1
            }
            total
        }

        data = {"a": 10, "b": 20, "c": 30}
        sum_values(data)
    "#).unwrap();

    println!("sum: {}", total);
}
