//! Fetch §2.2.2 header list algorithms for byte and VM code-unit storage.

/// Get the combined value, distinguishing an absent field from an empty first value.
pub fn combine_header_values<'a, T: Copy + From<u8> + 'a>(
    values: impl IntoIterator<Item = &'a [T]>,
) -> Option<Vec<T>> {
    let mut values = values.into_iter();
    let mut result = values.next()?.to_vec();
    for value in values {
        result.extend([T::from(b','), T::from(b' ')]);
        result.extend_from_slice(value);
    }
    Some(result)
}

/// Group normalized names in stable order, allowing uncombined entries.
pub fn header_groups<'a, K: Eq, V, S: Fn(&K) -> bool + 'a>(
    fields: &'a mut [(K, V)],
    compare: &dyn Fn(&K, &K) -> std::cmp::Ordering,
    separate: S,
) -> impl Iterator<Item = &'a [(K, V)]> + use<'a, K, V, S> {
    fields.sort_by(|a, b| compare(&a.0, &b.0));
    fields.chunk_by(move |a, b| a.0 == b.0 && !separate(&a.0))
}
