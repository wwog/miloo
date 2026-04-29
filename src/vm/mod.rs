use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::bytecode::OpCode;
use crate::compiler::Function;
use crate::value::{self, NativeFnId, Value};

pub struct Frame {
    pub ip:   usize,
    pub func: usize,
    pub base: usize,
}

pub struct VM {
    stack:         Vec<Value>,
    globals:       HashMap<String, Value>,
    frames:        Vec<Frame>,
    functions:     Vec<Function>,
    pub natives:   Vec<Box<dyn Fn(&[Value]) -> Value>>,
    modules:       HashMap<String, Value>,
    prototypes:    HashMap<String, HashMap<String, NativeFnId>>,
    fuel:          u64,
    max_call_depth: usize,
}

impl VM {
    pub fn new(
        functions: Vec<Function>,
        natives: Vec<Box<dyn Fn(&[Value]) -> Value>>,
        modules: HashMap<String, Value>,
        globals: HashMap<String, Value>,
    ) -> Self {
        // 从 modules 中自动提取原型表：每个 Module 中的 NativeFn 视为该类型的原型方法
        let mut prototypes = HashMap::new();
        for (mod_name, mod_val) in &modules {
            if let Value::Module(m) = mod_val {
                let mut proto = HashMap::new();
                for (k, v) in m.iter() {
                    if let Value::NativeFn(id) = v {
                        proto.insert(k.clone(), *id);
                    }
                }
                if !proto.is_empty() {
                    prototypes.insert(mod_name.clone(), proto);
                }
            }
        }
        VM {
            stack: vec![],
            globals,
            frames: vec![],
            functions,
            natives,
            modules,
            prototypes,
            fuel: 10_000_000,
            max_call_depth: 500,
        }
    }

    pub fn set_fuel(&mut self, n: u64) {
        self.fuel = n;
    }

    pub fn take_globals(&mut self) -> HashMap<String, Value> {
        std::mem::take(&mut self.globals)
    }

    pub fn call_function(&mut self, fn_id: usize, args: Vec<Value>) -> Result<Value, String> {
        let func = &self.functions[fn_id];
        if args.len() != func.arity {
            return Err(format!(
                "function expects {} arguments, got {}",
                func.arity,
                args.len()
            ));
        }
        let base = self.stack.len();
        for a in args { self.stack.push(a); }
        let extra = func.local_count.saturating_sub(func.arity);
        for _ in 0..extra { self.stack.push(Value::Null); }
        self.frames.push(Frame { ip: 0, func: fn_id, base });
        self.run()
    }

    fn run(&mut self) -> Result<Value, String> {
        loop {
            if self.fuel == 0 {
                return Err("script exceeded execution limit".into());
            }
            self.fuel -= 1;

            let frame = self.frames.last().unwrap();
            let fn_id = frame.func;
            let ip = frame.ip;
            let op = self.functions[fn_id].chunk.code[ip].clone();
            self.frames.last_mut().unwrap().ip += 1;

            match op {
                OpCode::Const(i) => {
                    let v = self.functions[fn_id].chunk.constants[i].clone();
                    self.stack.push(v);
                }

                OpCode::LoadLocal(i) => {
                    let base = self.frames.last().unwrap().base;
                    let v = self.stack[base + i].clone();
                    self.stack.push(v);
                }
                OpCode::StoreLocal(i) => {
                    let v = self.pop();
                    let base = self.frames.last().unwrap().base;
                    self.stack[base + i] = v;
                }

                OpCode::LoadGlobal(i) => {
                    let name = self.const_str(fn_id, i);
                    match self.globals.get(&name).cloned() {
                        Some(v) => self.stack.push(v),
                        None => return Err(format!("undefined variable '{}'", name)),
                    }
                }
                OpCode::StoreGlobal(i) => {
                    let v = self.pop();
                    let name = self.const_str(fn_id, i);
                    self.globals.insert(name, v);
                }

                OpCode::Add => { let (b, a) = (self.pop(), self.pop()); self.stack.push(value::add(a, b)?); }
                OpCode::Sub => { let (b, a) = (self.pop(), self.pop()); self.stack.push(value::sub(a, b)?); }
                OpCode::Mul => { let (b, a) = (self.pop(), self.pop()); self.stack.push(value::mul(a, b)?); }
                OpCode::Div => { let (b, a) = (self.pop(), self.pop()); self.stack.push(value::div(a, b)?); }
                OpCode::Mod => { let (b, a) = (self.pop(), self.pop()); self.stack.push(value::rem(a, b)?); }

                OpCode::Eq  => { let (b, a) = (self.pop(), self.pop()); self.stack.push(Value::Bool(value::eq_val(&a, &b))); }
                OpCode::Neq => { let (b, a) = (self.pop(), self.pop()); self.stack.push(Value::Bool(!value::eq_val(&a, &b))); }
                OpCode::Gt  => { let (b, a) = (self.pop(), self.pop()); self.stack.push(Value::Bool(value::cmp_val(&a, &b)? == std::cmp::Ordering::Greater)); }
                OpCode::Lt  => { let (b, a) = (self.pop(), self.pop()); self.stack.push(Value::Bool(value::cmp_val(&a, &b)? == std::cmp::Ordering::Less)); }
                OpCode::Gte => { let (b, a) = (self.pop(), self.pop()); self.stack.push(Value::Bool(value::cmp_val(&a, &b)? != std::cmp::Ordering::Less)); }
                OpCode::Lte => { let (b, a) = (self.pop(), self.pop()); self.stack.push(Value::Bool(value::cmp_val(&a, &b)? != std::cmp::Ordering::Greater)); }

                OpCode::Not => { let v = self.pop(); self.stack.push(Value::Bool(!value::truthy(&v))); }
                OpCode::Neg => { let v = self.pop(); self.stack.push(value::neg(v)?); }

                // And/Or are handled via JumpIfFalse in compiler
                OpCode::And | OpCode::Or => unreachable!("And/Or should not appear in bytecode"),

                OpCode::Jump(addr) => { self.frames.last_mut().unwrap().ip = addr; }
                OpCode::JumpIfFalse(addr) => {
                    let v = self.pop();
                    if !value::truthy(&v) {
                        self.frames.last_mut().unwrap().ip = addr;
                    }
                }

                OpCode::Call(n) => {
                    let callee_idx = self.stack.len() - n - 1;
                    let callee = self.stack[callee_idx].clone();
                    match callee {
                        Value::NativeFn(id) => {
                            let args_start = self.stack.len() - n;
                            let result = (self.natives[id])(&self.stack[args_start..]);
                            self.stack.truncate(callee_idx);
                            self.stack.push(result);
                        }
                        Value::BoundMethod { target, method } => {
                            let args_start = self.stack.len() - n;
                            let mut method_args = Vec::with_capacity(n + 1);
                            method_args.push(*target);
                            method_args.extend_from_slice(&self.stack[args_start..]);
                            let result = (self.natives[method])(&method_args);
                            self.stack.truncate(callee_idx);
                            self.stack.push(result);
                        }
                        Value::Function(id) => {
                            let func = &self.functions[id];
                            if n != func.arity {
                                return Err(format!(
                                    "function expects {} arguments, got {}",
                                    func.arity, n
                                ));
                            }
                            if self.frames.len() >= self.max_call_depth {
                                return Err("call stack overflow".into());
                            }
                            // remove callee slot, leaving args in place as new frame base
                            self.stack.remove(callee_idx);
                            let base = callee_idx;
                            let extra = func.local_count.saturating_sub(func.arity);
                            for _ in 0..extra { self.stack.push(Value::Null); }
                            self.frames.push(Frame { ip: 0, func: id, base });
                        }
                        _ => return Err("value is not callable".into()),
                    }
                }

                OpCode::Return => {
                    let retval = self.pop();
                    let frame = self.frames.pop().unwrap();
                    self.stack.truncate(frame.base);
                    self.stack.push(retval.clone());
                    if self.frames.is_empty() {
                        return Ok(retval);
                    }
                }

                OpCode::Try => {
                    match self.pop() {
                        Value::Ok(v)  => self.stack.push(*v),
                        Value::Err(e) => {
                            let err_val = Value::Err(e);
                            let frame = self.frames.pop().unwrap();
                            self.stack.truncate(frame.base);
                            self.stack.push(err_val.clone());
                            if self.frames.is_empty() {
                                return Ok(err_val);
                            }
                        }
                        other => self.stack.push(other),
                    }
                }

                OpCode::Import(i) => {
                    let name = self.const_str(fn_id, i);
                    let module = self.modules.get(&name).cloned().unwrap_or(Value::Null);
                    self.stack.push(module);
                }

                OpCode::MakeVec(n) => {
                    let items = self.drain_top(n);
                    self.stack.push(Value::Vec(Rc::new(RefCell::new(items))));
                }

                OpCode::MakeMap(n) => {
                    let pairs = self.drain_top(n * 2);
                    let mut map = IndexMap::new();
                    for chunk in pairs.chunks(2) {
                        if let Value::Str(k) = &chunk[0] {
                            map.insert((**k).clone(), chunk[1].clone());
                        }
                    }
                    self.stack.push(Value::Map(Rc::new(RefCell::new(map))));
                }

                OpCode::GetIndex => {
                    let idx = self.pop();
                    let target = self.pop();
                    self.stack.push(get_index(target, idx)?);
                }
                OpCode::SetIndex => {
                    let val = self.pop();
                    let idx = self.pop();
                    let target = self.pop();
                    set_index(target, idx, val)?;
                }

                OpCode::GetField(i) => {
                    let name = self.const_str(fn_id, i);
                    let target = self.pop();
                    self.stack.push(self.get_field(target, &name)?);
                }
                OpCode::SetField(i) => {
                    let name = self.const_str(fn_id, i);
                    let val = self.pop();
                    let target = self.pop();
                    set_field(target, &name, val)?;
                }

                OpCode::Pop => { self.pop(); }
                OpCode::Dup => {
                    let v = self.stack.last().unwrap().clone();
                    self.stack.push(v);
                }
            }
        }
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().expect("stack underflow")
    }

    fn drain_top(&mut self, n: usize) -> Vec<Value> {
        let len = self.stack.len();
        self.stack.drain(len - n..).collect()
    }

    fn const_str(&self, fn_id: usize, const_idx: usize) -> String {
        if let Value::Str(s) = &self.functions[fn_id].chunk.constants[const_idx] {
            (**s).clone()
        } else {
            panic!("const_str: constant is not a string");
        }
    }
}

fn get_index(target: Value, idx: Value) -> Result<Value, String> {
    match (target, idx) {
        (Value::Vec(v), Value::Int(i)) => {
            let v = v.borrow();
            let i = if i < 0 { v.len() as i64 + i } else { i } as usize;
            Ok(v.get(i).cloned().unwrap_or(Value::Null))
        }
        (Value::Map(m), Value::Str(k)) => {
            Ok(m.borrow().get(k.as_str()).cloned().unwrap_or(Value::Null))
        }
        (t, i) => Err(format!("cannot index {} with {}", t, i)),
    }
}

fn set_index(target: Value, idx: Value, val: Value) -> Result<(), String> {
    match (target, idx) {
        (Value::Vec(v), Value::Int(i)) => {
            let mut v = v.borrow_mut();
            let i = if i < 0 { v.len() as i64 + i } else { i } as usize;
            if i < v.len() { v[i] = val; } else { return Err(format!("index {} out of bounds", i)); }
            Ok(())
        }
        (Value::Map(m), Value::Str(k)) => {
            m.borrow_mut().insert((*k).clone(), val);
            Ok(())
        }
        (t, i) => Err(format!("cannot index-assign {} with {}", t, i)),
    }
}

impl VM {
    fn get_field(&self, target: Value, name: &str) -> Result<Value, String> {
        match target {
            Value::Module(m) => {
                Ok(m.get(name).cloned().unwrap_or(Value::Null))
            }
            Value::Map(m) => {
                let m_ref = m.borrow();
                if let Some(v) = m_ref.get(name) {
                    return Ok(v.clone());
                }
                drop(m_ref);
                // 实例字段不存在时，查原型
                if let Some(proto) = self.prototypes.get("map") {
                    if let Some(&id) = proto.get(name) {
                        return Ok(Value::BoundMethod { target: Box::new(Value::Map(m)), method: id });
                    }
                }
                Ok(Value::Null)
            }
            target @ Value::Vec(_) => {
                if let Some(proto) = self.prototypes.get("vec") {
                    if let Some(&id) = proto.get(name) {
                        return Ok(Value::BoundMethod { target: Box::new(target), method: id });
                    }
                }
                Err(format!("cannot get field '{}' on {}", name, target))
            }
            target @ Value::Str(_) => {
                if let Some(proto) = self.prototypes.get("str") {
                    if let Some(&id) = proto.get(name) {
                        return Ok(Value::BoundMethod { target: Box::new(target), method: id });
                    }
                }
                Err(format!("cannot get field '{}' on {}", name, target))
            }
            target => Err(format!("cannot get field '{}' on {}", name, target)),
        }
    }
}

fn set_field(target: Value, name: &str, val: Value) -> Result<(), String> {
    match target {
        Value::Map(m) => { m.borrow_mut().insert(name.to_owned(), val); Ok(()) }
        Value::Module(_) => Err(format!("cannot assign to field '{}': modules are read-only", name)),
        t => Err(format!("cannot set field '{}' on {}", name, t)),
    }
}
