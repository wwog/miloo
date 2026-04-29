use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::ast::{BinOp, Expr, Stmt, UnOp};
use crate::bytecode::{Chunk, OpCode};
use crate::value::Value;

pub struct Function {
    pub name:        Option<String>,
    pub arity:       usize,
    pub chunk:       Chunk,
    pub local_count: usize,
}

enum Scope {
    Global { fn_id: usize },
    Function {
        fn_id:       usize,
        locals:      HashMap<String, usize>,  // name → slot index
        break_holes: Vec<usize>,
        loop_start:  Option<usize>,
    },
}

pub struct Compiler {
    pub functions: Vec<Function>,
    scopes:        Vec<Scope>,
    current_line:  u32,
}

impl Compiler {
    pub fn new() -> Self {
        let script_fn = Function {
            name: Some("<script>".into()),
            arity: 0,
            chunk: Chunk::new(),
            local_count: 0,
        };
        Compiler {
            functions:    vec![script_fn],
            scopes:       vec![Scope::Global { fn_id: 0 }],
            current_line: 1,
        }
    }

    // ── compile entry: returns FunctionId of top-level "script" function ──────

    pub fn compile_program(
        &mut self,
        stmts: &[Stmt],
    ) -> Result<usize, String> {
        self.compile_stmts(stmts, true)?;
        self.emit(OpCode::Return);
        Ok(0) // script fn is always id 0
    }

    // ── scope helpers ─────────────────────────────────────────────────────────

    fn scope(&self) -> &Scope {
        self.scopes.last().unwrap()
    }

    fn scope_mut(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }

    fn in_function(&self) -> bool {
        matches!(self.scope(), Scope::Function { .. })
    }

    fn current_fn_id(&self) -> usize {
        match self.scope() {
            Scope::Global { fn_id }      => *fn_id,
            Scope::Function { fn_id, .. } => *fn_id,
        }
    }

    fn emit(&mut self, op: OpCode) -> usize {
        let line = self.current_line;
        let id = self.current_fn_id();
        self.functions[id].chunk.emit(op, line)
    }

    fn add_const(&mut self, val: Value) -> usize {
        let id = self.current_fn_id();
        self.functions[id].chunk.add_const(val)
    }

    fn patch(&mut self, idx: usize, target: usize) {
        let id = self.current_fn_id();
        self.functions[id].chunk.patch_jump(idx, target);
    }

    fn pos(&self) -> usize {
        let id = self.current_fn_id();
        self.functions[id].chunk.current_pos()
    }

    // ── pre-scan locals (D2) ──────────────────────────────────────────────────

    fn prescan_locals(stmts: &[Stmt]) -> Vec<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut order: Vec<String> = vec![];
        Self::prescan_stmts(stmts, &mut seen, &mut order);
        order
    }

    fn prescan_stmts(stmts: &[Stmt], seen: &mut HashSet<String>, order: &mut Vec<String>) {
        for s in stmts {
            Self::prescan_stmt(s, seen, order);
        }
    }

    fn prescan_stmt(stmt: &Stmt, seen: &mut HashSet<String>, order: &mut Vec<String>) {
        match stmt {
            Stmt::Expr(e)         => Self::prescan_expr(e, seen, order),
            Stmt::Return(Some(e)) => Self::prescan_expr(e, seen, order),
            _ => {}
        }
    }

    fn prescan_expr(expr: &Expr, seen: &mut HashSet<String>, order: &mut Vec<String>) {
        match expr {
            Expr::Assign { name, value } => {
                if seen.insert(name.clone()) {
                    order.push(name.clone());
                }
                Self::prescan_expr(value, seen, order);
            }
            Expr::If { cond, then, else_ } => {
                Self::prescan_expr(cond, seen, order);
                Self::prescan_stmts(then, seen, order);
                Self::prescan_stmts(else_, seen, order);
            }
            Expr::While { cond, body } => {
                Self::prescan_expr(cond, seen, order);
                Self::prescan_stmts(body, seen, order);
            }
            Expr::Binary { left, right, .. } => {
                Self::prescan_expr(left, seen, order);
                Self::prescan_expr(right, seen, order);
            }
            Expr::Unary { expr, .. } => Self::prescan_expr(expr, seen, order),
            Expr::Call { callee, args } => {
                Self::prescan_expr(callee, seen, order);
                for a in args { Self::prescan_expr(a, seen, order); }
            }
            Expr::Index { target, index } => {
                Self::prescan_expr(target, seen, order);
                Self::prescan_expr(index, seen, order);
            }
            Expr::Member { target, .. } => Self::prescan_expr(target, seen, order),
            Expr::Try(e)  => Self::prescan_expr(e, seen, order),
            Expr::Vec(items)  => { for i in items { Self::prescan_expr(i, seen, order); } }
            Expr::Map(pairs)  => { for (_, v) in pairs { Self::prescan_expr(v, seen, order); } }
            // Fn body is a new scope — don't prescan into it
            _ => {}
        }
    }

    // ── function boundary helpers ─────────────────────────────────────────────

    fn begin_function(
        &mut self,
        name: Option<String>,
        params: Vec<String>,
        body: &[Stmt],
    ) -> usize {
        let extra = Self::prescan_locals(body);
        let mut locals: HashMap<String, usize> = HashMap::new();
        // params first (slot 0..arity), then body-only locals
        for p in &params {
            let slot = locals.len();
            locals.entry(p.clone()).or_insert(slot);
        }
        for n in extra {
            let slot = locals.len();
            locals.entry(n).or_insert(slot);
        }
        let local_count = locals.len();
        let id = self.functions.len();
        self.functions.push(Function {
            name,
            arity: params.len(),
            chunk: Chunk::new(),
            local_count,
        });
        self.scopes.push(Scope::Function {
            fn_id: id,
            locals,
            break_holes:  vec![],
            loop_start: None,
        });
        id
    }

    fn end_function(&mut self, fn_id: usize) -> Chunk {
        // Emit Return if the function didn't already end with one.
        let already_returned = self.functions[fn_id].chunk.code.last()
            .map(|op| matches!(op, OpCode::Return))
            .unwrap_or(false);
        if !already_returned {
            // compile_stmts with keep_last=true left the last expr value on stack,
            // or body was empty — push null for the empty case.
            if self.functions[fn_id].chunk.code.is_empty() {
                let ci = self.add_const(Value::Null);
                self.emit(OpCode::Const(ci));
            }
            self.emit(OpCode::Return);
        }

        let scope = self.scopes.pop().unwrap();
        if let Scope::Function { .. } = scope {
            std::mem::take(&mut self.functions[fn_id].chunk)
        } else {
            panic!("end_function: not in function scope");
        }
    }

    // ── resolve variable ──────────────────────────────────────────────────────

    fn resolve_local(&self, name: &str) -> Option<usize> {
        if let Scope::Function { locals, .. } = self.scope() {
            locals.get(name).copied()
        } else {
            None
        }
    }

    fn load_var(&mut self, name: &str) {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(OpCode::LoadLocal(slot));
        } else {
            let ci = self.add_const(Value::Str(Rc::new(name.to_owned())));
            self.emit(OpCode::LoadGlobal(ci));
        }
    }

    fn store_var(&mut self, name: &str) {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(OpCode::StoreLocal(slot));
        } else {
            let ci = self.add_const(Value::Str(Rc::new(name.to_owned())));
            self.emit(OpCode::StoreGlobal(ci));
        }
    }

    // ── compile statements ────────────────────────────────────────────────────

    fn compile_stmts(&mut self, stmts: &[Stmt], keep_last: bool) -> Result<(), String> {
        if stmts.is_empty() {
            if keep_last {
                let ci = self.add_const(Value::Null);
                self.emit(OpCode::Const(ci));
            }
            return Ok(());
        }
        for (i, s) in stmts.iter().enumerate() {
            let is_last = i + 1 == stmts.len();
            self.compile_stmt(s, keep_last && is_last)?;
        }
        // If keep_last but last stmt wasn't an Expr (e.g. while, break, return),
        // push null so there's always a value on the stack.
        if keep_last {
            if let Some(last) = stmts.last() {
                let needs_null = !matches!(last, Stmt::Expr(_));
                if needs_null {
                    let ci = self.add_const(Value::Null);
                    self.emit(OpCode::Const(ci));
                }
            }
        }
        Ok(())
    }

    fn compile_stmt(&mut self, stmt: &Stmt, keep_last: bool) -> Result<(), String> {
        match stmt {
            Stmt::Expr(e) => {
                self.compile_expr(e, false)?;
                if !keep_last {
                    self.emit(OpCode::Pop);
                }
            }
            Stmt::Return(opt) => {
                if !self.in_function() {
                    return Err("'return' outside function".into());
                }
                match opt {
                    Some(e) => self.compile_expr(e, false)?,
                    None    => { let ci = self.add_const(Value::Null); self.emit(OpCode::Const(ci)); }
                }
                self.emit(OpCode::Return);
            }
            Stmt::Break => {
                let in_loop = matches!(self.scope(), Scope::Function { loop_start: Some(_), .. });
                if !in_loop {
                    return Err("'break' outside loop".into());
                }
                let jump_idx = self.emit(OpCode::Jump(0));
                if let Scope::Function { break_holes, .. } = self.scope_mut() {
                    break_holes.push(jump_idx);
                }
            }
            Stmt::Continue => {
                if let Scope::Function { loop_start, .. } = self.scope() {
                    match loop_start {
                        Some(start) => {
                            let start = *start;
                            self.emit(OpCode::Jump(start));
                        }
                        None => return Err("'continue' outside loop".into()),
                    }
                } else {
                    return Err("'continue' outside loop".into());
                }
            }
            Stmt::Import(name) => {
                let ci = self.add_const(Value::Str(Rc::new(name.clone())));
                self.emit(OpCode::Import(ci));
                self.emit(OpCode::StoreGlobal(ci));
            }
        }
        Ok(())
    }

    // ── compile expressions ───────────────────────────────────────────────────

    fn compile_expr(&mut self, expr: &Expr, _is_tail: bool) -> Result<(), String> {
        match expr {
            Expr::Int(n)   => { let ci = self.add_const(Value::Int(*n));   self.emit(OpCode::Const(ci)); }
            Expr::Float(f) => { let ci = self.add_const(Value::Float(*f)); self.emit(OpCode::Const(ci)); }
            Expr::Bool(b)  => { let ci = self.add_const(Value::Bool(*b));  self.emit(OpCode::Const(ci)); }
            Expr::Null     => { let ci = self.add_const(Value::Null);      self.emit(OpCode::Const(ci)); }
            Expr::Str(s)   => {
                let ci = self.add_const(Value::Str(Rc::new(s.clone())));
                self.emit(OpCode::Const(ci));
            }

            Expr::Var(name) => self.load_var(name),

            Expr::Assign { name, value } => {
                self.compile_expr(value, false)?;
                self.store_var(name);
                // assignment as expression leaves Null on stack (used via Stmt::Expr → Pop)
                // But if used as expression value, we need the value.
                // Design: treat assign as stmt-only; re-load the value.
                self.load_var(name);
            }

            Expr::IndexAssign { target, index, value } => {
                self.compile_expr(target, false)?;
                self.compile_expr(index, false)?;
                self.compile_expr(value, false)?;
                self.emit(OpCode::SetIndex);
                let ci = self.add_const(Value::Null);
                self.emit(OpCode::Const(ci));
            }

            Expr::FieldAssign { target, name, value } => {
                self.compile_expr(target, false)?;
                self.compile_expr(value, false)?;
                let ci = self.add_const(Value::Str(Rc::new(name.clone())));
                self.emit(OpCode::SetField(ci));
                let ci2 = self.add_const(Value::Null);
                self.emit(OpCode::Const(ci2));
            }

            Expr::Binary { op, left, right } => {
                self.compile_binary(op, left, right)?;
            }

            Expr::Unary { op, expr } => {
                self.compile_expr(expr, false)?;
                match op {
                    UnOp::Neg => { self.emit(OpCode::Neg); }
                    UnOp::Not => { self.emit(OpCode::Not); }
                }
            }

            Expr::Call { callee, args } => {
                self.compile_expr(callee, false)?;
                for a in args { self.compile_expr(a, false)?; }
                self.emit(OpCode::Call(args.len()));
            }

            Expr::Fn { params, body } => {
                let fn_id = self.begin_function(None, params.clone(), body);
                self.compile_stmts(body, true)?;
                let chunk = self.end_function(fn_id);
                self.functions[fn_id].chunk = chunk;
                let ci = self.add_const(Value::Function(fn_id));
                self.emit(OpCode::Const(ci));
            }

            Expr::If { cond, then, else_ } => {
                self.compile_if(cond, then, else_, false)?;
            }

            Expr::While { cond, body } => {
                self.compile_while(cond, body)?;
                let ci = self.add_const(Value::Null);
                self.emit(OpCode::Const(ci));
            }

            Expr::Index { target, index } => {
                self.compile_expr(target, false)?;
                self.compile_expr(index, false)?;
                self.emit(OpCode::GetIndex);
            }

            Expr::Member { target, name } => {
                self.compile_expr(target, false)?;
                let ci = self.add_const(Value::Str(Rc::new(name.clone())));
                self.emit(OpCode::GetField(ci));
            }

            Expr::Vec(items) => {
                for item in items { self.compile_expr(item, false)?; }
                self.emit(OpCode::MakeVec(items.len()));
            }

            Expr::Map(pairs) => {
                for (key, val) in pairs {
                    let ci = self.add_const(Value::Str(Rc::new(key.clone())));
                    self.emit(OpCode::Const(ci));
                    self.compile_expr(val, false)?;
                }
                self.emit(OpCode::MakeMap(pairs.len()));
            }

            Expr::Try(inner) => {
                if !self.in_function() {
                    return Err("'?' can only be used inside a function".into());
                }
                self.compile_expr(inner, false)?;
                self.emit(OpCode::Try);
            }
        }
        Ok(())
    }

    fn compile_binary(&mut self, op: &BinOp, left: &Expr, right: &Expr) -> Result<(), String> {
        match op {
            BinOp::And => {
                // left && right
                // stack: [...] → [..., result]
                // Dup so JumpIfFalse consumes the dup; if false, original left remains as result
                self.compile_expr(left, false)?;
                self.emit(OpCode::Dup);
                let hole = self.emit(OpCode::JumpIfFalse(0));
                // left is truthy: discard the original left, evaluate right
                self.emit(OpCode::Pop);
                self.compile_expr(right, false)?;
                let end = self.pos();
                self.patch(hole, end);
            }
            BinOp::Or => {
                // left || right
                // Dup so JumpIfFalse consumes dup; if false, pop original and eval right
                self.compile_expr(left, false)?;
                self.emit(OpCode::Dup);
                let hole_true = self.emit(OpCode::JumpIfFalse(0));
                // left is truthy: original left is result, jump over right
                let hole_end = self.emit(OpCode::Jump(0));
                let right_start = self.pos();
                self.patch(hole_true, right_start);
                // left was falsy: discard it, evaluate right
                self.emit(OpCode::Pop);
                self.compile_expr(right, false)?;
                let end = self.pos();
                self.patch(hole_end, end);
            }
            _ => {
                self.compile_expr(left, false)?;
                self.compile_expr(right, false)?;
                let opcode = match op {
                    BinOp::Add => OpCode::Add,
                    BinOp::Sub => OpCode::Sub,
                    BinOp::Mul => OpCode::Mul,
                    BinOp::Div => OpCode::Div,
                    BinOp::Mod => OpCode::Mod,
                    BinOp::Eq  => OpCode::Eq,
                    BinOp::Neq => OpCode::Neq,
                    BinOp::Gt  => OpCode::Gt,
                    BinOp::Lt  => OpCode::Lt,
                    BinOp::Gte => OpCode::Gte,
                    BinOp::Lte => OpCode::Lte,
                    BinOp::And | BinOp::Or => unreachable!(),
                };
                self.emit(opcode);
            }
        }
        Ok(())
    }

    fn compile_if(
        &mut self,
        cond: &Expr,
        then: &[Stmt],
        else_: &[Stmt],
        expr_mode: bool,
    ) -> Result<(), String> {
        self.compile_expr(cond, false)?;
        let hole_else = self.emit(OpCode::JumpIfFalse(0));
        self.compile_stmts(then, expr_mode)?;
        if !expr_mode {
            // push Null so both paths leave exactly one value for the outer Pop
            let ci = self.add_const(Value::Null);
            self.emit(OpCode::Const(ci));
        }
        let hole_end = self.emit(OpCode::Jump(0));
        let else_start = self.pos();
        self.patch(hole_else, else_start);
        if else_.is_empty() {
            if expr_mode {
                return Err("if expression requires else branch".into());
            }
            let ci = self.add_const(Value::Null);
            self.emit(OpCode::Const(ci));
        } else {
            self.compile_stmts(else_, expr_mode)?;
            if !expr_mode {
                let ci = self.add_const(Value::Null);
                self.emit(OpCode::Const(ci));
            }
        }
        let end = self.pos();
        self.patch(hole_end, end);
        Ok(())
    }

    fn compile_while(&mut self, cond: &Expr, body: &[Stmt]) -> Result<(), String> {
        let start = self.pos();
        // set loop context
        if let Scope::Function { loop_start, .. } = self.scope_mut() {
            *loop_start = Some(start);
        }

        self.compile_expr(cond, false)?;
        let hole_end = self.emit(OpCode::JumpIfFalse(0));
        self.compile_stmts(body, false)?;
        self.emit(OpCode::Jump(start));
        let end = self.pos();
        self.patch(hole_end, end);

        // patch break holes
        let holes: Vec<usize> = if let Scope::Function { break_holes, .. } = self.scope_mut() {
            std::mem::take(break_holes)
        } else { vec![] };
        for h in holes { self.patch(h, end); }

        // clear loop context
        if let Scope::Function { loop_start, .. } = self.scope_mut() {
            *loop_start = None;
        }
        Ok(())
    }
}

pub fn compile(stmts: &[Stmt]) -> Result<(Vec<Function>, usize), String> {
    let mut c = Compiler::new();
    let main_id = c.compile_program(stmts)?;
    Ok((c.functions, main_id))
}
