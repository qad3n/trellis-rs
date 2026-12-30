use std::cell::RefCell;

// parts of a packed list
const SPLIT: char = '\u{1F}';

// utf 16 text the host keeps alive for the call
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub m_data: *const u16,
    pub m_length: i32,
}

impl Text {
    pub(crate) fn read(self) -> String {
        let length: usize = usize::try_from(self.m_length).unwrap_or(0);
        if self.m_data.is_null() || length == 0 {
            return String::new();
        }

        // SAFETY: host pins that many units for the call
        let units: &[u16] = unsafe { std::slice::from_raw_parts(self.m_data, length) };
        String::from_utf16_lossy(units)
    }

    // none when empty
    pub(crate) fn maybe(self) -> Option<String> { Some(self.read()).filter(|text| !text.is_empty()) }

    pub(crate) fn list(self) -> Vec<String> {
        if self.m_length <= 0 {
            return Vec::new();
        }
        self.read().split(SPLIT).map(str::to_string).collect()
    }
}

// byte offset of a utf 16 one
pub(crate) fn bytes(text: &str, units: i32) -> usize {
    let mut left: usize = usize::try_from(units).unwrap_or(0);
    text.char_indices()
        .find(|(_, character)| {
            let fits: bool = left >= character.len_utf16();
            left = left.saturating_sub(character.len_utf16());
            !fits
        })
        .map_or(text.len(), |(index, _)| index)
}

pub(crate) fn units(text: &str, bytes: usize) -> i32 {
    text.get(..bytes).map_or(0, |start| start.encode_utf16().count() as i32)
}

pub(crate) fn borrowed(list: &[String]) -> Vec<&str> { list.iter().map(String::as_str).collect() }

thread_local! {
    // last text handed out, held until next one
    static ANSWER: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn answer(text: &str) {
    ANSWER.with_borrow_mut(|answer| {
        answer.clear();
        answer.extend(text.encode_utf16());
    });
}

pub(crate) fn answered() -> Text {
    ANSWER.with_borrow(|answer| Text { m_data: answer.as_ptr(), m_length: answer.len() as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listsSplitAtTheUnitSeparator() {
        let units: Vec<u16> = "Low\u{1F}\u{1F}High".encode_utf16().collect();
        let text: Text = Text { m_data: units.as_ptr(), m_length: units.len() as i32 };
        assert_eq!(text.list(), vec!["Low", "", "High"]);

        let none: Text = Text { m_data: std::ptr::null(), m_length: 0 };
        assert!(none.list().is_empty());

        assert_eq!(none.maybe(), None);
    }

    #[test]
    fn offsetsMoveBetweenUnitsAndBytes() {
        let text: &str = "aé😀b";
        for (unit, byte) in [(0, 0), (1, 1), (2, 3), (4, 7), (5, 8)] {
            assert_eq!((bytes(text, unit), units(text, byte)), (byte, unit));
        }

        // inside a pair and past both ends
        assert_eq!((bytes(text, 3), bytes(text, -1), bytes(text, 9)), (3, 0, 8));
    }

    #[test]
    fn answersReadBack() {
        answer("naïve 日本");

        assert_eq!(answered().read(), "naïve 日本");
    }
}
