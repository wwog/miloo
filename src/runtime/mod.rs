use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::value::Value;

pub fn register_sys() -> (&'static str, Vec<(&'static str, Box<dyn Fn(&[Value]) -> Value>)>) {
    let entries: Vec<(&str, Box<dyn Fn(&[Value]) -> Value>)> = vec![
        ("print", Box::new(|args: &[Value]| {
            let s = args.iter().map(|v| format!("{}", v)).collect::<Vec<_>>().join(" ");
            println!("{}", s);
            Value::Null
        })),
    ];
    ("sys", entries)
}

pub fn register_vec() -> (&'static str, Vec<(&'static str, Box<dyn Fn(&[Value]) -> Value>)>) {
    let entries: Vec<(&str, Box<dyn Fn(&[Value]) -> Value>)> = vec![
        ("push", Box::new(|args: &[Value]| {
            if let (Some(Value::Vec(v)), Some(val)) = (args.get(0), args.get(1)) {
                v.borrow_mut().push(val.clone());
            }
            Value::Null
        })),
        ("pop", Box::new(|args: &[Value]| {
            if let Some(Value::Vec(v)) = args.first() {
                v.borrow_mut().pop().unwrap_or(Value::Null)
            } else { Value::Null }
        })),
        ("len", Box::new(|args: &[Value]| {
            if let Some(Value::Vec(v)) = args.first() {
                Value::Int(v.borrow().len() as i64)
            } else { Value::Int(0) }
        })),
    ];
    ("vec", entries)
}

pub fn register_map() -> (&'static str, Vec<(&'static str, Box<dyn Fn(&[Value]) -> Value>)>) {
    let entries: Vec<(&str, Box<dyn Fn(&[Value]) -> Value>)> = vec![
        ("get", Box::new(|args: &[Value]| {
            if let (Some(Value::Map(m)), Some(Value::Str(k))) = (args.get(0), args.get(1)) {
                m.borrow().get(k.as_str()).cloned().unwrap_or(Value::Null)
            } else { Value::Null }
        })),
        ("set", Box::new(|args: &[Value]| {
            if let (Some(Value::Map(m)), Some(Value::Str(k)), Some(v)) =
                (args.get(0), args.get(1), args.get(2))
            {
                m.borrow_mut().insert((**k).clone(), v.clone());
            }
            Value::Null
        })),
        ("keys", Box::new(|args: &[Value]| {
            if let Some(Value::Map(m)) = args.first() {
                let keys: Vec<Value> = m
                    .borrow()
                    .keys()
                    .map(|k| Value::Str(Rc::new(k.clone())))
                    .collect();
                Value::Vec(Rc::new(RefCell::new(keys)))
            } else {
                Value::Vec(Rc::new(RefCell::new(vec![])))
            }
        })),
    ];
    ("map", entries)
}

pub fn build_module(
    entries: Vec<(&str, Box<dyn Fn(&[Value]) -> Value>)>,
    natives: &mut Vec<Box<dyn Fn(&[Value]) -> Value>>,
) -> Value {
    let mut map = IndexMap::new();
    for (name, f) in entries {
        let id = natives.len();
        natives.push(f);
        map.insert(name.to_owned(), Value::NativeFn(id));
    }
    Value::Module(Rc::new(map))
}
