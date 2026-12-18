use std::collections::HashMap;
use std::rc::Rc;

pub const MAX_SHORT_LENGTH: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StrId(pub u32);

#[derive(Default)]
pub struct Strings {
    list: Vec<Rc<[u8]>>,
    index: HashMap<Rc<[u8]>, StrId>,
}

impl Strings {
    pub fn intern(&mut self, bytes: &[u8]) -> StrId {
        if let Some(id) = self.index.get(bytes) {
            return *id;
        }

        let id = StrId(self.list.len() as u32);
        let shared: Rc<[u8]> = Rc::from(bytes);
        self.list.push(shared.clone());
        self.index.insert(shared, id);
        id
    }

    pub fn get(&self, id: StrId) -> &[u8] {
        &self.list[id.0 as usize]
    }

    pub fn is_short(&self, id: StrId) -> bool {
        self.get(id).len() <= MAX_SHORT_LENGTH
    }
}
