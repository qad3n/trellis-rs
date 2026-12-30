// what the host pins for a call, empty when null
pub(crate) fn view<'a, T>(data: *const T, count: i32) -> &'a [T] {
    let count: usize = usize::try_from(count).unwrap_or(0);
    if data.is_null() || count == 0 {
        return &[];
    }

    // SAFETY: host pins that many values for the call
    unsafe { std::slice::from_raw_parts(data, count) }
}

// same for values written back
pub(crate) fn edit<'a, T>(data: *mut T, count: i32) -> &'a mut [T] {
    let count: usize = usize::try_from(count).unwrap_or(0);
    if data.is_null() || count == 0 {
        return &mut [];
    }

    // SAFETY: host pins that many values for the call
    unsafe { std::slice::from_raw_parts_mut(data, count) }
}

// table row by host number
pub(crate) fn row<T: Copy>(rows: &[T], index: i32) -> Option<T> {
    usize::try_from(index).ok().and_then(|index| rows.get(index).copied())
}
