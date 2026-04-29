// Demonstrates: Map as records/structs, methods via functions, linked-list via maps
use miloo::Engine;

fn main() {
    let mut engine = Engine::new();

    engine.eval(r#"
        import sys
        import map
        import vec

        // ── Stack implemented with a Map ─────────────────────────────────────

        fn stack_new() {
            {"items": [], "size": 0}
        }

        fn stack_push(s, val) {
            vec.push(s.items, val)
            s.size = s.size + 1
        }

        fn stack_pop(s) {
            if s.size == 0 {
                return null
            }
            s.size = s.size - 1
            vec.pop(s.items)
        }

        fn stack_peek(s) {
            if s.size == 0 {
                return null
            }
            s.items[s.size - 1]
        }

        fn stack_empty(s) {
            s.size == 0
        }

        // ── Use the stack for balanced bracket checking ───────────────────────

        fn is_balanced(expr) {
            s = stack_new()
            i = 0
            ok = true
            // manually check first 64 chars (no string indexing yet)
            chars = ["(", ")", "[", "]", "{", "}"]
            // encode the expression as a vec of tokens for demonstration
            tokens = expr
            while i < vec.len(tokens) {
                ch = tokens[i]
                if ch == "(" || ch == "[" || ch == "{" {
                    stack_push(s, ch)
                } else if ch == ")" {
                    top = stack_pop(s)
                    if top != "(" { ok = false }
                } else if ch == "]" {
                    top = stack_pop(s)
                    if top != "[" { ok = false }
                } else if ch == "}" {
                    top = stack_pop(s)
                    if top != "{" { ok = false }
                }
                i = i + 1
            }
            ok && stack_empty(s)
        }

        sys.print(is_balanced(["(", "[", "]", ")"]))
        sys.print(is_balanced(["(", "[", ")", "]"]))
        sys.print(is_balanced(["{", "(", ")", "}"]))

        // ── Queue implemented with two stacks ────────────────────────────────

        fn queue_new() {
            {"inbox": [], "outbox": [], "size": 0}
        }

        fn queue_enqueue(q, val) {
            vec.push(q.inbox, val)
            q.size = q.size + 1
        }

        fn queue_dequeue(q) {
            if q.size == 0 {
                return null
            }
            if vec.len(q.outbox) == 0 {
                while vec.len(q.inbox) > 0 {
                    vec.push(q.outbox, vec.pop(q.inbox))
                }
            }
            q.size = q.size - 1
            vec.pop(q.outbox)
        }

        q = queue_new()
        queue_enqueue(q, "first")
        queue_enqueue(q, "second")
        queue_enqueue(q, "third")
        sys.print(queue_dequeue(q))
        sys.print(queue_dequeue(q))
        queue_enqueue(q, "fourth")
        sys.print(queue_dequeue(q))
        sys.print(queue_dequeue(q))
    "#).unwrap();
}
