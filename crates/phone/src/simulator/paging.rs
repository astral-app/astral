use super::{Simulator, locate};
use crate::routes::{self, Act, Pressed};

const VIEWER_PAGES: &str = "viewer-pages";
const SEARCH_PAGER: &str = "search-pages";

impl Simulator {
    /// Picks the tab of the page someone swiped to.
    pub fn turned_page(&mut self, node: i32, page: usize) {
        let Some(tree) = self.phone.tree() else {
            return;
        };

        let mut above = Vec::new();

        let Some(pager) = locate(&tree, i64::from(node), &mut above) else {
            return;
        };

        let pressed = Pressed {
            node: pager,
            above: &above,
        };

        if routes::id_of(pager) == VIEWER_PAGES {
            self.turn_viewer(page);
        } else if let Some(route) = routes::tab_beside(routes::id_of(pager), page) {
            self.swap(route);
        } else if routes::id_of(pager) == SEARCH_PAGER || routes::within(&pressed, routes::DETAILS)
        {
            self.perform(Act::Tab(page), pager);
        }
    }
}
