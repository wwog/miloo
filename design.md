# Miloo Script — 确定性设计文档

目标：Rust 实现、动态类型、单一语义、可嵌入、高性能（字节码 VM），不引入 JIT。

---

## 已确认设计决策

| ID | 决策 | 结论 |
|---|---|---|
| D1 | 闭包 | **无 upvalue**，`fn` 只访问全局变量和自身参数/局部变量 |
| D2 | 变量作用域 | **函数级作用域**（类 JS `var`），`if`/`while` 块不产生新作用域 |
| D3 | Vec/Map 语义 | **引用语义**，内部用 `Rc<RefCell<...>>`，赋值共享引用 |
| D4 | `?` 边界 | **编译期约束**，`?` 只能在函数体内使用，否则报编译错误 |
| D5 | Import | **仅引入预注册 native API**，不支持文件系统，模块注入为全局 Map |

---

## 1. 工程模块

```
miloo/
 ├─ src/
 │   ├─ lexer/
 │   ├─ parser/
 │   ├─ ast/
 │   ├─ compiler/     // AST -> bytecode，含作用域分析
 │   ├─ bytecode/
 │   ├─ vm/
 │   ├─ value/
 │   ├─ runtime/      // stdlib + native API 注册
 │   └─ api/          // 对外 Engine
 └─ main.rs
```

---

## 2. 词法（Lexer）

### Token

```rust
pub enum Token {
    // 字面量
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,

    // 标识符
    Ident(String),

    // 运算符
    Plus, Minus, Star, Slash,
    Eq, EqEq, NotEq,
    Gt, Lt, Gte, Lte,
    AndAnd, OrOr,
    Bang,

    // 分隔符
    LParen, RParen,
    LBrace, RBrace,
    LBracket, RBracket,
    Comma, Dot, Colon,
    Semicolon,   // 换行/分号产生，parser 用于语句边界

    // 关键字
    Fn, If, Else, While, Break, Continue, Return, Import,

    Question, // ?

    Eof,
}
```

### 换行规则（自动分号插入）

Lexer 在以下情况将 `\n` 转换为 `Semicolon`：

- 上一个有效 token 是：`Ident`、字面量、`)`、`]`、`}`、`break`、`continue`、`return`

其余换行忽略。Parser 以 `Semicolon` 作为语句结束边界。

---

## 3. 语法（Pratt Parser）

### 优先级表（固定）

```
优先级   运算符
1        ||
2        &&
3        == !=
4        > < >= <=
5        + -
6        * /
7        前缀：- !
8        后缀：call()  index[]  .member
```

### AST

```rust
pub enum Expr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Null,

    Var(String),

    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    Unary  { op: UnOp,  expr: Box<Expr> },

    // 赋值：name = expr
    Assign { name: String, value: Box<Expr> },

    // 下标赋值：target[index] = value
    IndexAssign { target: Box<Expr>, index: Box<Expr>, value: Box<Expr> },

    // 成员赋值：target.name = value
    FieldAssign { target: Box<Expr>, name: String, value: Box<Expr> },

    Call { callee: Box<Expr>, args: Vec<Expr> },

    // D1: Fn 是表达式，但不捕获外层局部变量
    Fn { params: Vec<String>, body: Vec<Stmt> },

    // if 兼作表达式和语句（见"if 编译规则"）
    // else_ 为空 Vec 时视为语句；作为表达式时 else 必须存在
    If    { cond: Box<Expr>, then: Vec<Stmt>, else_: Vec<Stmt> },
    While { cond: Box<Expr>, body: Vec<Stmt> },

    Index  { target: Box<Expr>, index: Box<Expr> },
    Member { target: Box<Expr>, name: String },

    Vec(Vec<Expr>),
    Map(Vec<(String, Expr)>),

    // D4: 编译期检查必须在函数体内
    Try(Box<Expr>),
}

pub enum Stmt {
    Expr(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
    Import(String),
}
```

---

## 4. 值模型

```rust
use std::rc::Rc;
use std::cell::RefCell;
use indexmap::IndexMap;

// D3: Vec/Map 使用 Rc<RefCell<...>>，赋值共享引用
#[derive(Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Rc<String>),

    Vec(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<IndexMap<String, Value>>>),

    Function(FunctionId),   // 函数表索引
    NativeFn(NativeFnId),   // native 函数表索引

    // D1: 无 Closure variant
    // Result 拆为两个 variant
    Ok(Box<Value>),
    Err(Box<Value>),

    Null,
}
```

### 函数表示

```rust
pub struct Function {
    pub name: Option<String>,
    pub arity: usize,
    pub chunk: Chunk,
    pub local_count: usize, // 编译期确定的局部变量槽数量（含 params）
}
```

---

## 5. 字节码

### 指令集

```rust
pub enum OpCode {
    // 常量
    Const(usize),           // 压入 constants[i]

    // 全局变量（D2: 函数外赋值产生）
    LoadGlobal(usize),      // 常量池中的名字字符串索引
    StoreGlobal(usize),

    // 局部变量（D2: 函数内赋值产生，槽号由编译期分配）
    LoadLocal(usize),       // 栈帧内槽偏移
    StoreLocal(usize),

    // 算术 / 逻辑
    Add, Sub, Mul, Div,
    Eq, Neq, Gt, Lt, Gte, Lte,
    And, Or,
    Not, Neg,

    // 控制流
    Jump(usize),
    JumpIfFalse(usize),     // 短路 && 和 or 均通过此指令实现，不单独设 JumpIfTrue

    // 函数调用
    Call(usize),            // 参数个数
    Return,

    // 集合构造
    MakeVec(usize),         // 弹出 n 个值构造 Vec
    MakeMap(usize),         // 弹出 n 对 kv 构造 Map（key 为 Str 常量）

    // 集合访问
    GetIndex,
    SetIndex,
    GetField(usize),        // 常量池中字段名索引
    SetField(usize),

    // D4: ? 操作符，仅在函数体内合法（编译期保证）
    // Ok(v)  → 解包 v 压栈
    // Err(e) → 当前函数立即返回 Err(e)（仅弹当前帧，不跨帧展开）
    Try,

    // D5: import，常量池中为模块名字符串索引
    // 查找预注册模块 Map，压栈；随后由 StoreGlobal 存入全局
    Import(usize),

    Pop,
}
```

### Chunk

```rust
pub struct Chunk {
    pub code: Vec<OpCode>,
    pub constants: Vec<Value>,  // 字符串已 intern
    pub lines: Vec<u32>,        // 与 code 等长，用于错误报告
}
```

---

## 6. 编译器

### 作用域规则（D2，函数级作用域）

编译器维护两级：

```
Scope::Global
Scope::Function { locals: Vec<String> }
```

**D2 规则（函数级作用域，类 JS var）：**

`if`/`while` 块**不产生新作用域**。块内出现的赋值与函数顶层等价，变量在整个函数内可见。

```
fn foo() {
    if true {
        x = 1       // x 属于 foo 的局部变量
    }
    print(x)        // 合法，x 在此可见，值为 1 或 Null（若 if 未执行）
}
```

**预扫描规则：**

进入 `Fn` 编译时，先完整扫描 `body`，收集所有出现在赋值左侧（`Assign.name`、`IndexAssign`、`FieldAssign` 不计）的名字，加入 `locals`，params 优先占前几个槽。

**读写决策：**

- `Assign { name }` → 若 `locals` 中已有 `name`（含预扫描注册的）→ `StoreLocal`；否则 → `StoreGlobal`
- `Var(name)` → 先查 `locals` → `LoadLocal`；找不到 → `LoadGlobal`

**预扫描时序陷阱（已知行为，非 bug）：**

```
fn foo() {
    print(x)   // x 被预扫描为局部变量，此时槽值为 Null
    x = 1
}
```

`x` 在预扫描阶段已注册为局部变量，`print(x)` 读取到未初始化的槽，值为 `Null`。这是**函数级作用域的已知行为**，与 JS `var` 变量提升一致，第一版接受此语义，不做运行时检查。

**参数与局部变量同名：**

`params` 优先注册到 `locals` 的前几个槽。若函数体内对参数名赋值（`param = new_val`），预扫描识别该名已存在，走 `StoreLocal(param_index)`，即直接修改参数槽。这是合理且预期的行为。

---

### if 编译规则

**作为语句**（父节点是 `Stmt::Expr`，且返回值不被使用）：

```
compile(cond)
JumpIfFalse L_else
compile_stmts(then)          // 各语句结果 Pop 清理
Jump L_end
L_else:
compile_stmts(else_)         // 各语句结果 Pop 清理
L_end:
                             // 栈不增加值
```

**作为表达式**（返回值被使用，如 `x = if ...`）：

- 编译器标记当前 if 为"表达式模式"
- `then` / `else_` 的最后一条必须是 `Stmt::Expr(e)`，编译时**不插入 Pop**，其余语句正常 Pop
- `else_` 不可为空（编译期检查，缺少 else 报错）
- 两个分支均在栈顶留下恰好一个值

```
compile(cond)
JumpIfFalse L_else
compile_stmts_keep_last(then)
Jump L_end
L_else:
compile_stmts_keep_last(else_)
L_end:
                             // 栈顶恰好一个值
```

---

### while 编译

```
L_start:
compile(cond)
JumpIfFalse L_end
compile_stmts(body)
Jump L_start
L_end:
```

`break` → `Jump L_end`（编译器记录当前 while 的 L_end patch 列表）
`continue` → `Jump L_start`

---

### 函数调用编译

```
compile(callee)
compile(arg0)
...
compile(argN-1)
Call(N)
```

---

### `?` 编译（D4）

```
expr?
→ compile(expr)
→ Try
```

编译器在 `Scope::Global` 遇到 `Try` 时报错：`"'?' can only be used inside a function"`。

---

### import 编译（D5）

```
import math
→ Import(const_index("math"))
→ StoreGlobal(const_index("math"))
```

---

### 短路逻辑编译（`&&` / `||`）

`&&`：
```
compile(left)
JumpIfFalse L_false   // 不弹出，留在栈顶
Pop
compile(right)
L_false:
```

`||`：
```
compile(left)
Dup
JumpIfFalse L_next    // left 为假，丢弃它，求 right
Pop
Jump L_end
L_next:
Pop
compile(right)
L_end:
```

---

## 7. 虚拟机（VM）

```rust
pub struct VM {
    stack:     Vec<Value>,
    globals:   HashMap<String, Value>,
    frames:    Vec<Frame>,
    functions: Vec<Function>,
    natives:   Vec<Box<dyn Fn(Vec<Value>) -> Value>>,
    modules:   HashMap<String, Value>,  // 预注册模块
}

pub struct Frame {
    pub ip:   usize,
    pub func: FunctionId,
    pub base: usize,  // 该帧局部变量在 stack 中的起始偏移
}
```

### 执行循环

```rust
loop {
    let op = current_chunk().code[frame.ip];
    frame.ip += 1;

    match op {
        Const(i)        => push(chunk.constants[i].clone()),

        LoadLocal(i)    => push(stack[frame.base + i].clone()),
        StoreLocal(i)   => { stack[frame.base + i] = pop(); }

        LoadGlobal(i)   => {
            let name = const_str(i);
            match globals.get(&name) {
                Some(v) => push(v.clone()),
                None    => return Err(RuntimeError::undefined(name, current_line())),
            }
        }
        StoreGlobal(i)  => { globals.insert(const_str(i), pop()); }

        Add => { let (a, b) = (pop(), pop()); push(add(b, a)?); }
        // Sub Mul Div Eq Neq Gt Lt Gte Lte 类似

        Not => { let v = pop(); push(Value::Bool(!truthy(&v))); }
        Neg => { push(neg(pop())?); }

        Jump(addr)        => { frame.ip = addr; }
        JumpIfFalse(addr) => {
            if !truthy(&peek()) { frame.ip = addr; }
            pop();
        }

        Call(n) => {
            let args: Vec<Value> = drain_top(n);
            let callee = pop();
            match callee {
                Value::NativeFn(id) => {
                    let result = natives[id](args);
                    push(result);
                }
                Value::Function(id) => {
                    let func = &functions[id];
                    assert_eq!(args.len(), func.arity, "arity mismatch");
                    let base = stack.len();
                    // 将参数压入作为局部变量槽 0..arity
                    for a in args { push(a); }
                    // 剩余局部槽初始化为 Null
                    for _ in func.arity..func.local_count { push(Value::Null); }
                    frames.push(Frame { ip: 0, func: id, base });
                }
                _ => return Err(RuntimeError::not_callable(current_line())),
            }
        }

        Return => {
            let retval = pop();
            // 清理栈：弹出该帧所有局部变量
            stack.truncate(frame.base);
            frames.pop();
            push(retval);
            if frames.is_empty() { return Ok(retval_clone); }
        }

        Try => {
            match pop() {
                Value::Ok(v)  => push(*v),
                Value::Err(e) => {
                    // 当前函数立即返回 Err(e)：截断当前帧栈，弹帧，压入 Err(e)
                    // 与 Return 逻辑相同，只是返回值固定为 Err(e)
                    let err_val = Value::Err(e);
                    stack.truncate(frame.base);
                    frames.pop();
                    push(err_val);
                    if frames.is_empty() { return Ok(err_val_clone); }
                }
                other => push(other),  // 非 Result 类型透传
            }
        }

        Import(i) => {
            let name = const_str(i);
            let module = modules.get(&name).cloned().unwrap_or(Value::Null);
            push(module);
            // 随后由 StoreGlobal 将模块存入全局变量
        }

        MakeVec(n) => {
            let items = drain_top(n);
            push(Value::Vec(Rc::new(RefCell::new(items))));
        }

        MakeMap(n) => {
            // 栈上布局：key0(Str) val0 key1(Str) val1 ...，共 2n 个
            let pairs = drain_top(n * 2);
            let mut map = IndexMap::new();
            for chunk in pairs.chunks(2) {
                if let Value::Str(k) = &chunk[0] {
                    map.insert((**k).clone(), chunk[1].clone());
                }
            }
            push(Value::Map(Rc::new(RefCell::new(map))));
        }

        GetIndex => {
            let idx = pop();
            let target = pop();
            push(get_index(target, idx)?);
        }
        SetIndex => {
            let val = pop();
            let idx = pop();
            let target = pop();
            set_index(target, idx, val)?;
            // SetIndex 不留返回值
        }

        GetField(i) => {
            let name = const_str(i);
            let target = pop();
            push(get_field(target, &name)?);
        }
        SetField(i) => {
            let name = const_str(i);
            let val = pop();
            let target = pop();
            set_field(target, &name, val)?;
        }

        Pop => { pop(); }
        Dup => { push(peek().clone()); }
    }
}
```

---

## 8. 性能策略

### 快路径（无动态分派）

```rust
fn add(a: Value, b: Value) -> Result<Value, RuntimeError> {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => Ok(Value::Int(x + y)),
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x + y)),
        (Value::Int(x),   Value::Float(y)) => Ok(Value::Float(x as f64 + y)),
        (Value::Float(x), Value::Int(y))   => Ok(Value::Float(x + y as f64)),
        (Value::Str(a),   Value::Str(b))   => Ok(Value::Str(Rc::new((*a).clone() + &*b))),
        (a, b) => Err(RuntimeError::type_error("+", &a, &b)),
    }
}
```

### 字符串 intern

常量池中的 `Str` 在编译期去重，运行时 `Rc<String>` 共享。`GetField`/`SetField` 用常量池索引而非字符串比较。

---

## 9. 嵌入 API

```rust
pub struct Engine {
    vm: VM,
}

impl Engine {
    pub fn new() -> Self { ... }

    pub fn register(&mut self, name: &str, f: impl Fn(Vec<Value>) -> Value + 'static);

    // 注册模块：entries 注入为全局 Map，import <name> 后可通过 name.fn() 调用
    pub fn register_module(&mut self, name: &str, entries: Vec<(&str, NativeFnDef)>);

    pub fn eval(&mut self, source: &str) -> Result<Value, MilooError>;
}
```

### 使用示例

```rust
let mut engine = Engine::new();

engine.register_module("sys", vec![
    ("print", |args| { println!("{}", display(&args[0])); Value::Null }),
]);

engine.eval(r#"
    import sys

    fn sum(n) {
        i = 0
        s = 0
        while i < n {
            s = s + i
            i = i + 1
        }
        s
    }

    sys.print(sum(100))
"#).unwrap();
```

---

## 10. 标准库（最小集，全部 native）

通过 `register_module` 注册：

### `sys`
- `print(v)` → 打印值，返回 `Null`

### `vec`
- `push(vec, v)` → 原地追加，返回 `Null`
- `pop(vec)` → 原地弹出，返回弹出的值或 `Null`
- `len(vec)` → 返回 `Int`

### `map`
- `get(map, key)` → 返回值或 `Null`
- `set(map, key, value)` → 原地写入，返回 `Null`
- `keys(map)` → 返回 `Vec<Str>`

---

## 11. 错误模型

```rust
pub enum MilooError {
    Lexer  { msg: String, line: u32 },
    Parse  { msg: String, line: u32 },
    Compile{ msg: String, line: u32 },  // 含 D4 的 ? 越界检查
    Runtime{ msg: String, line: u32 },  // 含未定义变量、类型错误等
}
```

脚本层 `Value::Ok` / `Value::Err` 与 Rust 层 `MilooError` 完全隔离。

---

## 12. 实现顺序

```
1. value/        Value 定义 + 基础运算（add/sub/eq/truthy）
2. lexer/        Token + 自动分号插入
3. ast/          Expr + Stmt + BinOp + UnOp
4. parser/       Pratt 解析器
5. compiler/     AST → Chunk
                   ├─ 作用域分析（D2 预扫描）
                   ├─ ? 编译期约束（D4）
                   └─ import 编译（D5）
6. vm/           执行循环 + Call/Return + Try
7. runtime/      stdlib 注册（sys / vec / map）
8. api/          Engine 封装
9. 优化          快路径、字符串 intern
```

---

## 13. 已知语义限制（文档化）

| 限制 | 说明 |
|---|---|
| 函数级作用域 | `if`/`while` 块内变量在整个函数可见，与 JS `var` 行为一致 |
| 变量提升 | 函数内先读后赋同名变量，读取到 `Null`（预扫描提升行为） |
| 无 upvalue | `fn` 不捕获外层局部变量，只能访问全局和自身 locals |
| 无 GC | 第一版用 `Rc`，循环引用会泄漏（不支持循环数据结构） |
| 无文件 import | `import` 仅引入预注册 native 模块 |
| 无 class | 无对象系统，Map 作为轻量替代 |
