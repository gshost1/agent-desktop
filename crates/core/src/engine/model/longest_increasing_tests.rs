use super::longest_increasing;

#[test]
fn an_ordered_list_keeps_every_position() {
    assert_eq!(longest_increasing(&[0, 1, 2, 3]), vec![0, 1, 2, 3]);
}

#[test]
fn one_item_moved_to_the_front_is_the_only_one_left_out() {
    assert_eq!(longest_increasing(&[3, 0, 1, 2]), vec![1, 2, 3]);
}

#[test]
fn a_reversed_list_keeps_one_position() {
    assert_eq!(longest_increasing(&[2, 1, 0]).len(), 1);
    assert!(longest_increasing(&[]).is_empty());
}
