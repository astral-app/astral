use std::collections::HashMap;
use std::rc::Rc;

use crate::value::{TableRef, Value, float_to_int};

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Bool(bool),
    Int(i64),
    Float(u64),
    Str(Rc<[u8]>),
    Object(usize),
}

#[derive(Default)]
pub struct Table {
    array: Vec<Value>,
    slots: HashMap<Key, usize>,
    entries: Vec<(Value, Value)>,
    holes: usize,
    pub meta: Option<TableRef>,
}

fn normalized(key: &Value) -> Value {
    match key {
        Value::Float(float) => match float_to_int(*float) {
            Some(int) => Value::Int(int),
            None => key.clone(),
        },
        _ => key.clone(),
    }
}

fn key_of(key: &Value) -> Option<Key> {
    Some(match key {
        Value::Nil => return None,
        Value::Bool(flag) => Key::Bool(*flag),
        Value::Int(int) => Key::Int(*int),
        Value::Float(float) if float.is_nan() => return None,
        Value::Float(float) => Key::Float(float.to_bits()),
        Value::Str(text) => Key::Str(text.clone()),
        _ => Key::Object(key.identity()),
    })
}

impl Table {
    pub fn with_capacity(array: usize, hash: usize) -> Table {
        Table {
            array: Vec::with_capacity(array),
            slots: HashMap::with_capacity(hash),
            entries: Vec::with_capacity(hash),
            ..Table::default()
        }
    }

    pub fn get(&self, key: &Value) -> Value {
        let key = normalized(key);

        if let Value::Int(int) = key
            && int >= 1
            && (int as u64) <= self.array.len() as u64
        {
            return self.array[int as usize - 1].clone();
        }

        key_of(&key)
            .and_then(|key| self.slots.get(&key))
            .map(|slot| self.entries[*slot].1.clone())
            .unwrap_or_default()
    }

    pub fn get_int(&self, index: i64) -> Value {
        self.get(&Value::Int(index))
    }

    pub fn get_str(&self, key: &str) -> Value {
        self.get(&Value::str(key))
    }

    pub fn set(&mut self, key: Value, value: Value) -> Result<(), &'static str> {
        let key = normalized(&key);

        match &key {
            Value::Nil => return Err("index is nil"),
            Value::Float(float) if float.is_nan() => return Err("index is NaN"),
            _ => {}
        }

        if let Value::Int(int) = key {
            let length = self.array.len() as i64;

            if int >= 1 && int <= length {
                self.array[int as usize - 1] = value;
                self.trim();
                return Ok(());
            }

            if int == length + 1 && !value.is_nil() {
                self.remove_entry(&Key::Int(int));
                self.array.push(value);
                self.absorb();
                return Ok(());
            }
        }

        let Some(hashed) = key_of(&key) else {
            return Ok(());
        };

        match self.slots.get(&hashed) {
            Some(&slot) => {
                if value.is_nil() && !self.entries[slot].1.is_nil() {
                    self.holes += 1;
                } else if !value.is_nil() && self.entries[slot].1.is_nil() {
                    self.holes -= 1;
                }
                self.entries[slot].1 = value;
            }
            None if value.is_nil() => {}
            None => {
                if self.holes > 16 && self.holes * 2 > self.entries.len() {
                    self.compact();
                }
                self.slots.insert(hashed, self.entries.len());
                self.entries.push((key, value));
            }
        }

        Ok(())
    }

    pub fn set_str(&mut self, key: &str, value: Value) {
        let _ = self.set(Value::str(key), value);
    }

    fn remove_entry(&mut self, key: &Key) {
        if let Some(&slot) = self.slots.get(key)
            && !self.entries[slot].1.is_nil()
        {
            self.entries[slot].1 = Value::Nil;
            self.holes += 1;
        }
    }

    fn trim(&mut self) {
        while self.array.last().is_some_and(Value::is_nil) {
            self.array.pop();
        }
    }

    fn absorb(&mut self) {
        loop {
            let next = Key::Int(self.array.len() as i64 + 1);
            let Some(&slot) = self.slots.get(&next) else {
                return;
            };
            let value = std::mem::take(&mut self.entries[slot].1);

            if value.is_nil() {
                return;
            }

            self.holes += 1;
            self.array.push(value);
        }
    }

    fn compact(&mut self) {
        self.entries.retain(|(_, value)| !value.is_nil());
        self.slots = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(slot, (key, _))| key_of(key).map(|key| (key, slot)))
            .collect();
        self.holes = 0;
    }

    pub(crate) fn visit_slots(&self, mut visit: impl FnMut(&Value, &Value)) {
        for (index, value) in self.array.iter().enumerate() {
            visit(&Value::Int(index as i64 + 1), value);
        }

        for (key, value) in &self.entries {
            visit(key, value);
        }
    }

    pub fn length(&self) -> i64 {
        if !self.array.is_empty() {
            return self.array.len() as i64;
        }

        let mut border = 0;

        while !self.get_int(border + 1).is_nil() {
            border += 1;
        }

        border
    }

    pub fn array_len(&self) -> usize {
        self.array.len()
    }

    pub fn next(&self, key: &Value) -> Result<Option<(Value, Value)>, &'static str> {
        let key = normalized(key);
        let mut start_array = 0;
        let mut start_entries = 0;

        match &key {
            Value::Nil => {}
            Value::Int(int) if *int >= 1 && (*int as u64) <= self.array.len() as u64 => {
                start_array = *int as usize;
            }
            _ => {
                let slot = key_of(&key)
                    .and_then(|hashed| self.slots.get(&hashed).copied())
                    .ok_or("invalid key to 'next'")?;
                start_array = self.array.len();
                start_entries = slot + 1;
            }
        }

        for (index, value) in self.array.iter().enumerate().skip(start_array) {
            if !value.is_nil() {
                return Ok(Some((Value::Int(index as i64 + 1), value.clone())));
            }
        }

        Ok(self.entries[start_entries.min(self.entries.len())..]
            .iter()
            .find(|(_, value)| !value.is_nil())
            .cloned())
    }

    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.array
            .iter()
            .chain(self.entries.iter().map(|(_, value)| value))
            .filter(|value| !value.is_nil())
    }
}
