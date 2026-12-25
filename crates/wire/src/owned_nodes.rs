use super::fast_map::HashMap;

pub(crate) struct OwnedNodes<T> {
    nodes: HashMap<i32, (i32, T)>,
    owners: HashMap<i32, Vec<i32>>,
}

impl<T> Default for OwnedNodes<T> {
    fn default() -> Self {
        OwnedNodes {
            nodes: HashMap::default(),
            owners: HashMap::default(),
        }
    }
}

impl<T> OwnedNodes<T> {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn contains(&self, node: i32) -> bool {
        self.nodes.contains_key(&node)
    }

    pub fn get_mut(&mut self, node: i32) -> Option<(i32, &mut T)> {
        self.nodes
            .get_mut(&node)
            .map(|(owner, value)| (*owner, value))
    }

    pub fn insert(&mut self, node: i32, owner: i32, value: T) {
        let previous = self.nodes.insert(node, (owner, value));
        self.move_owner(node, previous.map(|(previous, _)| previous), owner);
    }

    pub fn set_owner(&mut self, node: i32, owner: i32) {
        let Some((current, _)) = self.nodes.get_mut(&node) else {
            return;
        };

        let previous = core::mem::replace(current, owner);
        self.move_owner(node, Some(previous), owner);
    }

    pub fn each_of(&mut self, owner: i32, mut work: impl FnMut(i32, &mut T)) {
        for node in self.owners.get(&owner).into_iter().flatten() {
            if let Some((_, value)) = self.nodes.get_mut(node) {
                work(*node, value);
            }
        }
    }

    pub fn forget(&mut self, node: i32) {
        if let Some((owner, _)) = self.nodes.remove(&node) {
            self.release(node, owner);
        }

        for owned in self.owners.remove(&node).unwrap_or_default() {
            self.nodes.remove(&owned);
        }
    }

    fn move_owner(&mut self, node: i32, previous: Option<i32>, owner: i32) {
        if previous == Some(owner) {
            return;
        }

        if let Some(previous) = previous {
            self.release(node, previous);
        }

        self.owners.entry(owner).or_default().push(node);
    }

    fn release(&mut self, node: i32, owner: i32) {
        let Some(owned) = self.owners.get_mut(&owner) else {
            return;
        };

        owned.retain(|other| *other != node);

        if owned.is_empty() {
            self.owners.remove(&owner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OwnedNodes;

    fn owned_by(nodes: &mut OwnedNodes<u8>, owner: i32) -> Vec<i32> {
        let mut found = Vec::new();
        nodes.each_of(owner, |node, _| found.push(node));
        found
    }

    #[test]
    fn a_removed_owner_takes_its_own_nodes_only() {
        let mut nodes = OwnedNodes::default();

        for (node, owner) in [(11, 10), (12, 10), (21, 20)] {
            nodes.insert(node, owner, 0);
        }

        nodes.forget(10);
        assert_eq!(nodes.len(), 1);
        assert_eq!(owned_by(&mut nodes, 10), Vec::<i32>::new());
        assert_eq!(owned_by(&mut nodes, 20), vec![21]);
    }

    #[test]
    fn a_node_that_moves_is_visited_for_its_new_owner_only() {
        let mut nodes = OwnedNodes::default();
        nodes.insert(11, 10, 0);
        nodes.insert(11, 10, 1);
        nodes.set_owner(11, 20);
        assert_eq!(owned_by(&mut nodes, 10), Vec::<i32>::new());
        assert_eq!(owned_by(&mut nodes, 20), vec![11]);
        nodes.forget(11);
        assert_eq!(nodes.len(), 0);
        assert!(nodes.owners.is_empty());
    }
}
