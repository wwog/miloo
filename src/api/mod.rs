use std::collections::HashMap;

use crate::compiler;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::runtime::{self, build_module};
use crate::value::Value;
use crate::vm::VM;

#[derive(Debug)]
pub enum MilooError {
    Lexer   { msg: String },
    Parse   { msg: String },
    Compile { msg: String },
    Runtime { msg: String },
}

impl std::fmt::Display for MilooError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MilooError::Lexer   { msg } => write!(f, "LexError: {}", msg),
            MilooError::Parse   { msg } => write!(f, "ParseError: {}", msg),
            MilooError::Compile { msg } => write!(f, "CompileError: {}", msg),
            MilooError::Runtime { msg } => write!(f, "RuntimeError: {}", msg),
        }
    }
}

pub struct Engine {
    natives: Vec<Box<dyn Fn(&[Value]) -> Value>>,
    modules: HashMap<String, Value>,
    globals: HashMap<String, Value>,
    max_steps: u64,
}

impl Engine {
    pub fn new() -> Self {
        let mut e = Engine { natives: vec![], modules: HashMap::new(), globals: HashMap::new(), max_steps: 10_000_000 };
        e.register_stdlib();
        e
    }

    fn register_stdlib(&mut self) {
        let (name, entries) = runtime::register_sys();
        let module = build_module(entries, &mut self.natives);
        self.modules.insert(name.to_owned(), module);

        let (name, entries) = runtime::register_vec();
        let module = build_module(entries, &mut self.natives);
        self.modules.insert(name.to_owned(), module);

        let (name, entries) = runtime::register_map();
        let module = build_module(entries, &mut self.natives);
        self.modules.insert(name.to_owned(), module);
    }

    pub fn set_max_steps(&mut self, n: u64) {
        self.max_steps = n;
    }

    pub fn register(&mut self, name: &str, f: impl Fn(&[Value]) -> Value + 'static) {
        let id = self.natives.len();
        self.natives.push(Box::new(f));
        // 直接注册为全局变量，脚本中可直接 name(args...) 调用
        self.globals.insert(name.to_owned(), Value::NativeFn(id));
    }

    pub fn register_module(
        &mut self,
        name: &str,
        entries: Vec<(&str, Box<dyn Fn(&[Value]) -> Value>)>,
    ) {
        let module = build_module(entries, &mut self.natives);
        self.modules.insert(name.to_owned(), module);
    }

    pub fn eval(&mut self, source: &str) -> Result<Value, MilooError> {
        let tokens = Lexer::new(source)
            .tokenize()
            .map_err(|msg| MilooError::Lexer { msg })?;

        let stmts = Parser::new(tokens)
            .parse_program()
            .map_err(|msg| MilooError::Parse { msg })?;

        let (functions, main_id) = compiler::compile(&stmts)
            .map_err(|msg| MilooError::Compile { msg })?;

        let natives = std::mem::take(&mut self.natives);
        let modules_snapshot: HashMap<String, Value> = self
            .modules
            .iter()
            .map(|(k, v)| (k.clone(), crate::value::deep_clone(v)))
            .collect();
        let mut vm = VM::new(functions, natives, modules_snapshot, self.globals.clone());
        vm.set_fuel(self.max_steps);
        let result = vm.call_function(main_id, vec![])
            .map_err(|msg| MilooError::Runtime { msg })?;

        self.natives = std::mem::take(&mut vm.natives);
        Ok(result)
    }
}

impl Default for Engine {
    fn default() -> Self { Self::new() }
}
