#[derive(Debug, Clone, PartialEq)]
pub enum BinOp {
    Add, Sub, Mul, Div, Mod,
    Eq, Neq, Gt, Lt, Gte, Lte,
    And, Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Null,

    Var(String),

    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    Unary  { op: UnOp,  expr: Box<Expr> },

    Assign      { name: String,          value: Box<Expr> },
    IndexAssign { target: Box<Expr>, index: Box<Expr>, value: Box<Expr> },
    FieldAssign { target: Box<Expr>, name: String,     value: Box<Expr> },

    Call   { callee: Box<Expr>, args: Vec<Expr> },

    Fn     { params: Vec<String>, body: Vec<Stmt> },

    If     { cond: Box<Expr>, then: Vec<Stmt>, else_: Vec<Stmt> },
    While  { cond: Box<Expr>, body: Vec<Stmt> },

    Index  { target: Box<Expr>, index: Box<Expr> },
    Member { target: Box<Expr>, name: String },

    Vec(Vec<Expr>),
    Map(Vec<(String, Expr)>),

    Try(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
    Import(String),
}
