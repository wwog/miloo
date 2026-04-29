use std::collections::HashMap;

use crate::value::Value;

#[derive(Debug, Clone)]
pub enum OpCode {
    Const(usize),

    LoadGlobal(usize),
    StoreGlobal(usize),

    LoadLocal(usize),
    StoreLocal(usize),

    Add, Sub, Mul, Div, Mod,
    Eq, Neq, Gt, Lt, Gte, Lte,
    And, Or,
    Not, Neg,

    Jump(usize),
    JumpIfFalse(usize),

    Call(usize),
    Return,

    MakeVec(usize),
    MakeMap(usize),

    GetIndex,
    SetIndex,
    GetField(usize),
    SetField(usize),

    Try,

    Import(usize),

    Pop,
    Dup,
}

#[derive(Debug, Clone, Default)]
pub struct Chunk {
    pub code:      Vec<OpCode>,
    pub constants: Vec<Value>,
    pub lines:     Vec<u32>,
    str_index:     HashMap<String, usize>,
}

impl Chunk {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn emit(&mut self, op: OpCode, line: u32) -> usize {
        self.code.push(op);
        self.lines.push(line);
        self.code.len() - 1
    }

    pub fn add_const(&mut self, val: Value) -> usize {
        if let Value::Str(s) = &val {
            if let Some(&idx) = self.str_index.get(s.as_str()) {
                return idx;
            }
            let idx = self.constants.len();
            self.str_index.insert((**s).clone(), idx);
            self.constants.push(val);
            return idx;
        }
        self.constants.push(val);
        self.constants.len() - 1
    }

    pub fn patch_jump(&mut self, idx: usize, target: usize) {
        match &mut self.code[idx] {
            OpCode::Jump(a)        => *a = target,
            OpCode::JumpIfFalse(a) => *a = target,
            _ => panic!("patch_jump on non-jump"),
        }
    }

    pub fn current_pos(&self) -> usize {
        self.code.len()
    }
}
