//! English cardinal categories for integer quantities. Select complete messages here.
#[derive(Clone, Copy)]
pub(crate) enum Cardinal {
    One,
    Other,
}

impl Cardinal {
    // English uses "one" only for the integer 1. This helper takes unsigned counts
    // because none of the messages using it count signed or fractional quantities.
    pub(crate) fn english<T: Copy + PartialEq + From<u8>>(count: T) -> Self {
        if count == T::from(1) {
            Self::One
        } else {
            Self::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_integer_categories_include_zero_and_numbers_ending_in_one() {
        assert!(matches!(Cardinal::english(1_u8), Cardinal::One));
        for count in [0_u64, 2, 11, 21, 101, u64::MAX] {
            assert!(matches!(Cardinal::english(count), Cardinal::Other));
        }
    }
}
