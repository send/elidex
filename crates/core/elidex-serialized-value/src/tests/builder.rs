//! The limits of the builder.

use super::*;

#[test]
fn grow_moves_a_run_that_is_not_the_last() {
    let pool = Pool::new();
    let mut builder = TestBuilder::new();
    let mut first = builder.open_elements([number(1.0)].into_iter()).unwrap();
    let second = builder.open_elements([number(9.0)].into_iter()).unwrap();
    builder.grow(&mut first, 1).unwrap();
    builder.push_element(&mut first, number(2.0)).unwrap();
    assert_eq!(
        builder.push_element(&mut first, number(3.0)),
        Err(BuildError::TooLarge)
    );
    // Now the last: it grows in place.
    builder.grow(&mut first, 1).unwrap();
    builder.push_element(&mut first, number(3.0)).unwrap();
    let arrays = [first.close(), second.close()].map(|run| {
        fill_node(
            &mut builder,
            Node::Array {
                length: 3,
                run,
                rest: Vec::new(),
                named: Vec::new(),
            },
        )
    });
    let ids = [node_id(&arrays[0]), node_id(&arrays[1])];
    let table = round_trip(finish_set(builder, arrays.into()), &pool);
    let value = |n: f64| Value::<StrId>::Number(Num::new(n));
    assert_eq!(
        table.elements(ids[0]).unwrap(),
        [value(1.0), value(2.0), value(3.0)]
    );
    assert_eq!(table.elements(ids[1]).unwrap(), [value(9.0)]);
}

#[test]
fn a_reserved_node_left_unfilled_is_refused() {
    let mut builder = TestBuilder::new();
    let _left = builder.reserve().unwrap();
    assert_eq!(
        builder.finish(Value::Null).err(),
        Some(BuildError::Unfilled)
    );
}

#[test]
fn a_run_takes_no_more_than_its_slots_and_fits_u32() {
    let mut builder = TestBuilder::new();
    let mut run = builder.open_props(0).unwrap();
    assert_eq!(
        builder.push_prop(&mut run, TestHandle(0), Value::Null),
        Err(BuildError::TooLarge)
    );
    let too_many = usize::try_from(u64::from(u32::MAX) + 1).unwrap_or(usize::MAX);
    assert_eq!(
        builder.open_props(too_many).err(),
        Some(BuildError::TooLarge)
    );
    let mut elements = builder.open_elements([Value::Null].into_iter()).unwrap();
    assert_eq!(
        builder.grow(&mut elements, usize::MAX),
        Err(BuildError::TooLarge)
    );
}

#[test]
fn a_moved_run_must_end_within_u32() {
    let mut builder = TestBuilder::new();
    let mut first = builder.open_elements([Value::Null].into_iter()).unwrap();
    let _last = builder.open_elements([Value::Null].into_iter()).unwrap();
    // The slots fit `u32`; their end after the move does not.
    assert_eq!(
        builder.grow(&mut first, u32::MAX as usize - 1),
        Err(BuildError::TooLarge)
    );
}
