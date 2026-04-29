# Miloo

Miloo 是一个用 Rust 实现的轻量嵌入式脚本语言：动态类型、确定性语义、可嵌入、高性能字节码 VM（不引入 JIT），并通过 `Engine` 将脚本作为扩展/配置能力无缝集成到宿主应用中。

## 主要特性

- **确定性语义**：无 upvalue 闭包；函数级作用域（块不新增作用域）。
- **字节码 VM**：脚本编译为字节码后执行，快路径减少动态分派；字符串常量池 intern 去重。
- **可嵌入 API**：在 Rust 侧注册原生函数/模块，然后 `eval` 执行脚本。
- **最小标准库**：内置 `sys` / `vec` / `map`，全部通过模块注入实现。

## 快速开始

### 运行示例

在仓库根目录执行：

```bash
cargo run --example fizzbuzz
cargo run --example fibonacci
cargo run --example native_module
cargo run --example error_handling
cargo run --example sorting
```

### Rust 最小嵌入示例

```rust
use miloo::Engine;
use miloo::value::Value;

fn main() {
    let mut engine = Engine::new();

    // 注册自定义原生函数（可选）
    engine.register("hello", |args| {
        println!("=> {:?}", args.get(0).unwrap_or(&Value::Null));
        Value::Null
    });

    let v = engine.eval(r#"
        import sys
        hello("Miloo")
        sys.print(1 + 2)
    "#);

    println!("result = {:?}", v);
}
```

## 实现

本仓库的“主程序/实现”部分由两位模型共同产出与迭代：

- 主程序一：**Claude Code 4.6**
- 主程序二：**Kimi 2.6**

主审核由 **Codex** 执行，用于：

- 审核实现与 `design.md` 中确定性设计是否一致
- 复核接口边界（例如：`import` 只允许预注册模块、`?` 的编译期约束等）
- 检查可能引入的不确定行为（如需要 GC/闭包 upvalue/运行期隐式类型转换等）

主架构采用多 Agent 讨论的意见集合，但最终遵循**作者约束**（Author Constraints）作为裁决准则：

- 以 `design.md` 的“已确认设计决策”为唯一最终语义来源；多 Agent 建议可以采纳，但不得违反这些决策。
- 保持确定性：不引入 JIT、避免依赖运行期不确定机制；保持语义可解释与可嵌入。
- 保持语言最小化与可维护性：新增能力必须同时补齐文档化语义/限制，否则不合并。

## 许可协议

MIT License（见 `LICENSE`）。

