pub struct MenuItem;

pub fn menu_item(_pid: i32, _menu: &str, _title: &str) -> Option<MenuItem> {
    None
}

pub fn is_checked(_item: &MenuItem) -> bool {
    false
}

pub fn press(_item: &MenuItem) -> bool {
    false
}
