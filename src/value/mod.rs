use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use indexmap::IndexMap;

pub type FunctionId = usize;
pub type NativeFnId = usize;

#[derive(Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Rc<String>),

    Vec(Rc<RefCell<std::vec::Vec<Value>>>),
    Map(Rc<RefCell<IndexMap<String, Value>>>),

    Function(FunctionId),
    NativeFn(NativeFnId),

    // 绑定方法：target 作为调用时的第一个参数（self）自动传入
    BoundMethod { target: Box<Value>, method: NativeFnId },

    Ok(Box<Value>),
    Err(Box<Value>),

    Null,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n)    => write!(f, "{}", n),
            Value::Float(n)  => write!(f, "{}", n),
            Value::Bool(b)   => write!(f, "{}", b),
            Value::Str(s)    => write!(f, "{}", s),
            Value::Null      => write!(f, "null"),
            Value::Function(id)  => write!(f, "<fn:{}>", id),
            Value::NativeFn(id)  => write!(f, "<native:{}>", id),
            Value::BoundMethod { method, .. } => write!(f, "<bound method:{}>", method),
            Value::Ok(v)     => write!(f, "Ok({})", v),
            Value::Err(e)    => write!(f, "Err({})", e),
            Value::Vec(v)    => {
                let v = v.borrow();
                write!(f, "[")?;
                for (i, val) in v.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}", val)?;
                }
                write!(f, "]")
            }
            Value::Map(m)    => {
                let m = m.borrow();
                write!(f, "{{")?;
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, "}}")
            }
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b)  => *b,
        Value::Null     => false,
        Value::Int(n)   => *n != 0,
        Value::Float(n) => *n != 0.0,
        Value::Str(s)   => !s.is_empty(),
        _               => true,
    }
}

pub fn add(a: Value, b: Value) -> Result<Value, String> {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => Ok(Value::Int(x + y)),
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x + y)),
        (Value::Int(x),   Value::Float(y)) => Ok(Value::Float(x as f64 + y)),
        (Value::Float(x), Value::Int(y))   => Ok(Value::Float(x + y as f64)),
        (Value::Str(a),   Value::Str(b))   => Ok(Value::Str(Rc::new((*a).clone() + &*b))),
        (a, b) => Err(format!("type error: cannot add {} and {}", a, b)),
    }
}

pub fn sub(a: Value, b: Value) -> Result<Value, String> {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => Ok(Value::Int(x - y)),
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x - y)),
        (Value::Int(x),   Value::Float(y)) => Ok(Value::Float(x as f64 - y)),
        (Value::Float(x), Value::Int(y))   => Ok(Value::Float(x - y as f64)),
        (a, b) => Err(format!("type error: cannot subtract {} and {}", a, b)),
    }
}

pub fn mul(a: Value, b: Value) -> Result<Value, String> {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => Ok(Value::Int(x * y)),
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x * y)),
        (Value::Int(x),   Value::Float(y)) => Ok(Value::Float(x as f64 * y)),
        (Value::Float(x), Value::Int(y))   => Ok(Value::Float(x * y as f64)),
        (a, b) => Err(format!("type error: cannot multiply {} and {}", a, b)),
    }
}

pub fn div(a: Value, b: Value) -> Result<Value, String> {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => {
            if y == 0 { return Err("division by zero".into()); }
            Ok(Value::Int(x / y))
        }
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x / y)),
        (Value::Int(x),   Value::Float(y)) => Ok(Value::Float(x as f64 / y)),
        (Value::Float(x), Value::Int(y))   => Ok(Value::Float(x / y as f64)),
        (a, b) => Err(format!("type error: cannot divide {} and {}", a, b)),
    }
}

pub fn rem(a: Value, b: Value) -> Result<Value, String> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => {
            if y == 0 { return Err("division by zero".into()); }
            Ok(Value::Int(x % y))
        }
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x % y)),
        (Value::Int(x),   Value::Float(y)) => Ok(Value::Float(x as f64 % y)),
        (Value::Float(x), Value::Int(y))   => Ok(Value::Float(x % y as f64)),
        (a, b) => Err(format!("type error: cannot modulo {} and {}", a, b)),
    }
}

pub fn neg(a: Value) -> Result<Value, String> {
    match a {
        Value::Int(x)   => Ok(Value::Int(-x)),
        Value::Float(x) => Ok(Value::Float(-x)),
        a => Err(format!("type error: cannot negate {}", a)),
    }
}

pub fn eq_val(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Int(x),   Value::Float(y)) => (*x as f64) == *y,
        (Value::Float(x), Value::Int(y))   => *x == (*y as f64),
        (Value::Bool(x),  Value::Bool(y))  => x == y,
        (Value::Str(x),   Value::Str(y))   => x == y,
        (Value::Null,     Value::Null)     => true,
        _ => false,
    }
}

pub fn cmp_val(a: &Value, b: &Value) -> Result<std::cmp::Ordering, String> {
    match (a, b) {
        (Value::Int(x),   Value::Int(y))   => Ok(x.cmp(y)),
        (Value::Float(x), Value::Float(y)) => Ok(x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal)),
        (Value::Int(x),   Value::Float(y)) => Ok((*x as f64).partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal)),
        (Value::Float(x), Value::Int(y))   => Ok(x.partial_cmp(&(*y as f64)).unwrap_or(std::cmp::Ordering::Equal)),
        (a, b) => Err(format!("type error: cannot compare {} and {}", a, b)),
    }
}
