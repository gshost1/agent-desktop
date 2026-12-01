/// Which menu item one segment of a menu path names among the items of one live menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuPick {
    Found(usize),
    Missing,
    Ambiguous(Vec<usize>),
}
