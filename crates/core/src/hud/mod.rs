pub mod panel;
pub mod slider;
pub mod timeline;
pub mod volkey;

pub fn moved<T: PartialEq>(before: Option<T>, now: T) -> bool {
    before.is_some_and(|b| b != now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_reading_is_not_a_change() {
        assert!(!moved(None, 40));
        assert!(!moved(Some(40), 40));
        assert!(moved(Some(40), 50));
        assert!(moved(Some(40), 0));
    }
}
