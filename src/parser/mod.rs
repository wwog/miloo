use crate::ast::{BinOp, Expr, Stmt, UnOp};
use crate::lexer::Token;

pub struct Parser {
    tokens: Vec<(Token, u32)>,
    pos:    usize,
}

impl Parser {
    pub fn new(tokens: Vec<(Token, u32)>) -> Self {
        Parser { tokens, pos: 0 }
    }

    pub fn parse_program(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = vec![];
        while !self.at_eof() {
            self.skip_semis();
            if self.at_eof() { break; }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    // ── helpers ──────────────────────────────────────────────────────────────

    fn peek(&self) -> &Token {
        &self.tokens[self.pos].0
    }

    fn line(&self) -> u32 {
        self.tokens[self.pos].1
    }

    fn at_eof(&self) -> bool {
        *self.peek() == Token::Eof
    }

    fn advance(&mut self) -> &Token {
        let t = &self.tokens[self.pos].0;
        if self.pos + 1 < self.tokens.len() { self.pos += 1; }
        t
    }

    fn expect(&mut self, expected: &Token) -> Result<(), String> {
        if self.peek() == expected {
            self.advance();
            Ok(())
        } else {
            Err(format!("line {}: expected {:?}, got {:?}", self.line(), expected, self.peek()))
        }
    }

    fn skip_semis(&mut self) {
        while *self.peek() == Token::Semicolon { self.advance(); }
    }

    fn expect_semi(&mut self) -> Result<(), String> {
        match self.peek() {
            Token::Semicolon | Token::RBrace | Token::Eof => {
                if *self.peek() == Token::Semicolon { self.advance(); }
                Ok(())
            }
            t => Err(format!("line {}: expected ';' or newline, got {:?}", self.line(), t)),
        }
    }

    // ── statements ───────────────────────────────────────────────────────────

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        match self.peek().clone() {
            Token::Return => {
                self.advance();
                if matches!(self.peek(), Token::Semicolon | Token::RBrace | Token::Eof) {
                    self.expect_semi()?;
                    Ok(Stmt::Return(None))
                } else {
                    let e = self.parse_expr(0)?;
                    self.expect_semi()?;
                    Ok(Stmt::Return(Some(e)))
                }
            }
            Token::Break => {
                self.advance();
                self.expect_semi()?;
                Ok(Stmt::Break)
            }
            Token::Continue => {
                self.advance();
                self.expect_semi()?;
                Ok(Stmt::Continue)
            }
            Token::Import => {
                self.advance();
                if let Token::Ident(name) = self.peek().clone() {
                    self.advance();
                    self.expect_semi()?;
                    Ok(Stmt::Import(name))
                } else {
                    Err(format!("line {}: expected module name after import", self.line()))
                }
            }
            _ => {
                let e = self.parse_expr(0)?;
                self.expect_semi()?;
                Ok(Stmt::Expr(e))
            }
        }
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(&Token::LBrace)?;
        let mut stmts = vec![];
        loop {
            self.skip_semis();
            if *self.peek() == Token::RBrace || self.at_eof() { break; }
            stmts.push(self.parse_stmt()?);
        }
        self.expect(&Token::RBrace)?;
        Ok(stmts)
    }

    // ── Pratt expression parser ───────────────────────────────────────────────

    fn parse_expr(&mut self, min_bp: u8) -> Result<Expr, String> {
        let mut lhs = self.parse_prefix()?;

        loop {
            // assignment: right-associative, lowest priority
            if *self.peek() == Token::Eq {
                self.advance();
                let rhs = self.parse_expr(0)?;
                lhs = match lhs {
                    Expr::Var(name) => Expr::Assign { name, value: Box::new(rhs) },
                    Expr::Index { target, index } =>
                        Expr::IndexAssign { target, index, value: Box::new(rhs) },
                    Expr::Member { target, name } =>
                        Expr::FieldAssign { target, name, value: Box::new(rhs) },
                    _ => return Err(format!("line {}: invalid assignment target", self.line())),
                };
                break;
            }

            let bp = self.infix_bp();
            if bp == (0, 0) { break; }
            if bp.0 < min_bp { break; }

            lhs = self.parse_infix(lhs, bp)?;
        }

        // ? postfix (highest)
        while *self.peek() == Token::Question {
            self.advance();
            lhs = Expr::Try(Box::new(lhs));
        }

        Ok(lhs)
    }

    fn parse_prefix(&mut self) -> Result<Expr, String> {
        match self.peek().clone() {
            Token::Int(n)   => { self.advance(); Ok(Expr::Int(n)) }
            Token::Float(f) => { self.advance(); Ok(Expr::Float(f)) }
            Token::Bool(b)  => { self.advance(); Ok(Expr::Bool(b)) }
            Token::Str(s)   => { self.advance(); Ok(Expr::Str(s)) }
            Token::Null     => { self.advance(); Ok(Expr::Null) }

            Token::Ident(name) => {
                self.advance();
                Ok(Expr::Var(name))
            }

            Token::Minus => {
                self.advance();
                let e = self.parse_expr(7)?;
                Ok(Expr::Unary { op: UnOp::Neg, expr: Box::new(e) })
            }
            Token::Bang => {
                self.advance();
                let e = self.parse_expr(7)?;
                Ok(Expr::Unary { op: UnOp::Not, expr: Box::new(e) })
            }

            Token::LParen => {
                self.advance();
                let e = self.parse_expr(0)?;
                self.expect(&Token::RParen)?;
                Ok(e)
            }

            Token::Fn => self.parse_fn_expr(),

            Token::If => self.parse_if_expr(),

            Token::LBracket => self.parse_vec_literal(),

            Token::LBrace => self.parse_map_literal(),

            Token::While => {
                self.advance();
                let cond = self.parse_expr(0)?;
                let body = self.parse_block()?;
                Ok(Expr::While { cond: Box::new(cond), body })
            }

            t => Err(format!("line {}: unexpected token {:?}", self.line(), t)),
        }
    }

    // returns (left_bp, right_bp). left_bp < min_bp → stop.
    // 0 means not an infix operator.
    fn infix_bp(&self) -> (u8, u8) {
        match self.peek() {
            Token::OrOr         => (1, 2),
            Token::AndAnd       => (3, 4),
            Token::EqEq | Token::NotEq => (5, 6),
            Token::Gt | Token::Lt | Token::Gte | Token::Lte => (7, 8),
            Token::Plus | Token::Minus => (9, 10),
            Token::Star | Token::Slash | Token::Percent => (11, 12),
            // postfix call/index/member: treated separately below, high bp
            Token::LParen | Token::LBracket | Token::Dot => (15, 16),
            _ => (0, 0),
        }
    }

    fn parse_infix(&mut self, lhs: Expr, bp: (u8, u8)) -> Result<Expr, String> {
        match self.peek().clone() {
            Token::LParen => {
                self.advance();
                let mut args = vec![];
                if *self.peek() != Token::RParen {
                    args.push(self.parse_expr(0)?);
                    while *self.peek() == Token::Comma {
                        self.advance();
                        if *self.peek() == Token::RParen { break; }
                        args.push(self.parse_expr(0)?);
                    }
                }
                self.expect(&Token::RParen)?;
                Ok(Expr::Call { callee: Box::new(lhs), args })
            }
            Token::LBracket => {
                self.advance();
                let idx = self.parse_expr(0)?;
                self.expect(&Token::RBracket)?;
                Ok(Expr::Index { target: Box::new(lhs), index: Box::new(idx) })
            }
            Token::Dot => {
                self.advance();
                if let Token::Ident(name) = self.peek().clone() {
                    self.advance();
                    Ok(Expr::Member { target: Box::new(lhs), name })
                } else {
                    Err(format!("line {}: expected field name after '.'", self.line()))
                }
            }
            op => {
                self.advance();
                let binop = match op {
                    Token::Plus   => BinOp::Add,
                    Token::Minus  => BinOp::Sub,
                    Token::Star   => BinOp::Mul,
                    Token::Slash  => BinOp::Div,
                    Token::Percent => BinOp::Mod,
                    Token::EqEq   => BinOp::Eq,
                    Token::NotEq  => BinOp::Neq,
                    Token::Gt     => BinOp::Gt,
                    Token::Lt     => BinOp::Lt,
                    Token::Gte    => BinOp::Gte,
                    Token::Lte    => BinOp::Lte,
                    Token::AndAnd => BinOp::And,
                    Token::OrOr   => BinOp::Or,
                    t => return Err(format!("line {}: unexpected infix {:?}", self.line(), t)),
                };
                let rhs = self.parse_expr(bp.1)?;
                Ok(Expr::Binary { op: binop, left: Box::new(lhs), right: Box::new(rhs) })
            }
        }
    }

    fn parse_fn_expr(&mut self) -> Result<Expr, String> {
        self.expect(&Token::Fn)?;
        // optional name: fn foo(params) → Assign { name: foo, value: Fn }
        let maybe_name = if let Token::Ident(name) = self.peek().clone() {
            self.advance();
            Some(name)
        } else {
            None
        };
        self.expect(&Token::LParen)?;
        let mut params = vec![];
        if *self.peek() != Token::RParen {
            if let Token::Ident(p) = self.peek().clone() {
                self.advance();
                params.push(p);
            }
            while *self.peek() == Token::Comma {
                self.advance();
                if *self.peek() == Token::RParen { break; }
                if let Token::Ident(p) = self.peek().clone() {
                    self.advance();
                    params.push(p);
                } else {
                    return Err(format!("line {}: expected parameter name", self.line()));
                }
            }
        }
        self.expect(&Token::RParen)?;
        let body = self.parse_block()?;
        let fn_expr = Expr::Fn { params, body };
        if let Some(name) = maybe_name {
            Ok(Expr::Assign { name, value: Box::new(fn_expr) })
        } else {
            Ok(fn_expr)
        }
    }

    fn parse_if_expr(&mut self) -> Result<Expr, String> {
        self.expect(&Token::If)?;
        let cond = self.parse_expr(0)?;
        let then = self.parse_block()?;
        // RBrace may insert a semicolon; peek past semis to find else without consuming them.
        // If else follows, consume the semis then else; otherwise leave semis for expect_semi.
        let else_ = if self.peek_past_semis() == &Token::Else {
            self.skip_semis();
            self.advance(); // consume Else
            if *self.peek() == Token::If {
                // else if — wrap recursively
                let inner = self.parse_if_expr()?;
                vec![Stmt::Expr(inner)]
            } else {
                self.parse_block()?
            }
        } else {
            vec![]
        };
        Ok(Expr::If { cond: Box::new(cond), then, else_ })
    }

    fn peek_past_semis(&self) -> &Token {
        let mut i = self.pos;
        while i < self.tokens.len() {
            if self.tokens[i].0 != Token::Semicolon {
                return &self.tokens[i].0;
            }
            i += 1;
        }
        &Token::Eof
    }

    fn parse_vec_literal(&mut self) -> Result<Expr, String> {
        self.expect(&Token::LBracket)?;
        let mut items = vec![];
        if *self.peek() != Token::RBracket {
            items.push(self.parse_expr(0)?);
            while *self.peek() == Token::Comma {
                self.advance();
                if *self.peek() == Token::RBracket { break; }
                items.push(self.parse_expr(0)?);
            }
        }
        self.expect(&Token::RBracket)?;
        Ok(Expr::Vec(items))
    }

    fn parse_map_literal(&mut self) -> Result<Expr, String> {
        self.expect(&Token::LBrace)?;
        let mut pairs = vec![];
        self.skip_semis();
        if *self.peek() != Token::RBrace {
            let key = self.parse_map_key()?;
            self.expect(&Token::Colon)?;
            let val = self.parse_expr(0)?;
            pairs.push((key, val));
            loop {
                self.skip_semis();
                if *self.peek() == Token::Comma { self.advance(); self.skip_semis(); }
                if *self.peek() == Token::RBrace { break; }
                if matches!(self.peek(), Token::Eof) { break; }
                let key = self.parse_map_key()?;
                self.expect(&Token::Colon)?;
                let val = self.parse_expr(0)?;
                pairs.push((key, val));
            }
        }
        self.expect(&Token::RBrace)?;
        Ok(Expr::Map(pairs))
    }

    fn parse_map_key(&mut self) -> Result<String, String> {
        match self.peek().clone() {
            Token::Ident(s) | Token::Str(s) => { self.advance(); Ok(s) }
            t => Err(format!("line {}: expected map key, got {:?}", self.line(), t)),
        }
    }
}
