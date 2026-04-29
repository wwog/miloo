#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // literals
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,

    // identifier
    Ident(String),

    // operators
    Plus, Minus, Star, Slash, Percent,
    Eq, EqEq, NotEq,
    Gt, Lt, Gte, Lte,
    AndAnd, OrOr,
    Bang,

    // delimiters
    LParen, RParen,
    LBrace, RBrace,
    LBracket, RBracket,
    Comma, Dot, Colon,
    Semicolon,

    // keywords
    Fn, If, Else, While, Break, Continue, Return, Import,

    Question,

    Eof,
}

pub struct Lexer {
    src:   Vec<char>,
    pos:   usize,
    line:  u32,
    last:  Option<Token>, // for auto-semicolon
}

impl Lexer {
    pub fn new(src: &str) -> Self {
        Lexer { src: src.chars().collect(), pos: 0, line: 1, last: None }
    }

    pub fn tokenize(&mut self) -> Result<Vec<(Token, u32)>, String> {
        let mut tokens = vec![];
        loop {
            let (tok, line) = self.next_token()?;
            let is_eof = tok == Token::Eof;
            tokens.push((tok, line));
            if is_eof { break; }
        }
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.src.get(self.pos).copied()
    }

    fn peek2(&self) -> Option<char> {
        self.src.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.src.get(self.pos).copied();
        self.pos += 1;
        c
    }

    fn skip_whitespace_no_newline(&mut self) {
        while let Some(c) = self.peek() {
            if c == ' ' || c == '\t' || c == '\r' {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn semi_on_last(&self) -> bool {
        match &self.last {
            Some(t) => matches!(t,
                Token::Ident(_) | Token::Int(_) | Token::Float(_)
                | Token::Str(_) | Token::Bool(_) | Token::Null
                | Token::RParen | Token::RBracket | Token::RBrace
                | Token::Break | Token::Continue | Token::Return
                | Token::Question
            ),
            None => false,
        }
    }

    fn next_token(&mut self) -> Result<(Token, u32), String> {
        loop {
            self.skip_whitespace_no_newline();
            let line = self.line;

            match self.peek() {
                None => {
                    return Ok((Token::Eof, line));
                }
                Some('\n') => {
                    self.advance();
                    self.line += 1;
                    if self.semi_on_last() {
                        let tok = Token::Semicolon;
                        self.last = Some(tok.clone());
                        return Ok((tok, line));
                    }
                    // else skip newline and loop
                }
                Some('/') if self.peek2() == Some('/') => {
                    // line comment
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.advance();
                    }
                }
                Some(c) => {
                    let tok = self.lex_one(c)?;
                    self.last = Some(tok.clone());
                    return Ok((tok, line));
                }
            }
        }
    }

    fn lex_one(&mut self, c: char) -> Result<Token, String> {
        match c {
            '(' => { self.advance(); Ok(Token::LParen) }
            ')' => { self.advance(); Ok(Token::RParen) }
            '{' => { self.advance(); Ok(Token::LBrace) }
            '}' => { self.advance(); Ok(Token::RBrace) }
            '[' => { self.advance(); Ok(Token::LBracket) }
            ']' => { self.advance(); Ok(Token::RBracket) }
            ',' => { self.advance(); Ok(Token::Comma) }
            '.' => { self.advance(); Ok(Token::Dot) }
            ':' => { self.advance(); Ok(Token::Colon) }
            ';' => { self.advance(); Ok(Token::Semicolon) }
            '+' => { self.advance(); Ok(Token::Plus) }
            '-' => { self.advance(); Ok(Token::Minus) }
            '*' => { self.advance(); Ok(Token::Star) }
            '?' => { self.advance(); Ok(Token::Question) }
            '%' => { self.advance(); Ok(Token::Percent) }
            '/' => { self.advance(); Ok(Token::Slash) }
            '!' => {
                self.advance();
                if self.peek() == Some('=') { self.advance(); Ok(Token::NotEq) }
                else { Ok(Token::Bang) }
            }
            '=' => {
                self.advance();
                if self.peek() == Some('=') { self.advance(); Ok(Token::EqEq) }
                else { Ok(Token::Eq) }
            }
            '<' => {
                self.advance();
                if self.peek() == Some('=') { self.advance(); Ok(Token::Lte) }
                else { Ok(Token::Lt) }
            }
            '>' => {
                self.advance();
                if self.peek() == Some('=') { self.advance(); Ok(Token::Gte) }
                else { Ok(Token::Gt) }
            }
            '&' => {
                self.advance();
                if self.peek() == Some('&') { self.advance(); Ok(Token::AndAnd) }
                else { Err(format!("line {}: unexpected '&'", self.line)) }
            }
            '|' => {
                self.advance();
                if self.peek() == Some('|') { self.advance(); Ok(Token::OrOr) }
                else { Err(format!("line {}: unexpected '|'", self.line)) }
            }
            '"' | '\'' => self.lex_string(),
            '0'..='9' => self.lex_number(),
            'a'..='z' | 'A'..='Z' | '_' => self.lex_ident(),
            other => Err(format!("line {}: unexpected character '{}'", self.line, other)),
        }
    }

    fn lex_string(&mut self) -> Result<Token, String> {
        let quote = self.advance().unwrap();
        let mut s = String::new();
        loop {
            match self.advance() {
                None => return Err(format!("line {}: unterminated string", self.line)),
                Some(c) if c == quote => break,
                Some('\\') => {
                    match self.advance() {
                        Some('n')  => s.push('\n'),
                        Some('t')  => s.push('\t'),
                        Some('\\') => s.push('\\'),
                        Some('"')  => s.push('"'),
                        Some('\'') => s.push('\''),
                        Some(c)    => { s.push('\\'); s.push(c); }
                        None => return Err(format!("line {}: unterminated escape", self.line)),
                    }
                }
                Some(c) => s.push(c),
            }
        }
        Ok(Token::Str(s))
    }

    fn lex_number(&mut self) -> Result<Token, String> {
        let mut s = String::new();
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            s.push(self.advance().unwrap());
        }
        if self.peek() == Some('.') && self.peek2().is_some_and(|c| c.is_ascii_digit()) {
            s.push(self.advance().unwrap()); // '.'
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                s.push(self.advance().unwrap());
            }
            let f: f64 = s.parse().map_err(|_| format!("line {}: invalid float", self.line))?;
            return Ok(Token::Float(f));
        }
        let n: i64 = s.parse().map_err(|_| format!("line {}: invalid int", self.line))?;
        Ok(Token::Int(n))
    }

    fn lex_ident(&mut self) -> Result<Token, String> {
        let mut s = String::new();
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            s.push(self.advance().unwrap());
        }
        let tok = match s.as_str() {
            "fn"       => Token::Fn,
            "if"       => Token::If,
            "else"     => Token::Else,
            "while"    => Token::While,
            "break"    => Token::Break,
            "continue" => Token::Continue,
            "return"   => Token::Return,
            "import"   => Token::Import,
            "true"     => Token::Bool(true),
            "false"    => Token::Bool(false),
            "null"     => Token::Null,
            _          => Token::Ident(s),
        };
        Ok(tok)
    }
}
