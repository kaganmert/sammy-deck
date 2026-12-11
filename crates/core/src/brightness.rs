use std::fmt;

use crate::error::{Error, Result};

/// The light output of a Monitor's panel, on the Monitor's own scale of 0 to 50.
///
/// This is the number the Monitor's on-screen menu shows next to Brightness. It is
/// never converted to a percentage, so what SammyDeck shows always matches the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Brightness(u8);

impl Brightness {
    /// The top of the Monitor's scale.
    pub const MAX: u8 = 50;

    /// Accepts `value` if it is on the Monitor's scale.
    pub fn new(value: i64) -> Result<Self> {
        u8::try_from(value)
            .ok()
            .filter(|value| *value <= Self::MAX)
            .map(Self)
            .ok_or(Error::BrightnessOutOfRange {
                value,
                max: Self::MAX,
            })
    }

    /// The value on the Monitor's scale.
    pub fn value(self) -> u8 {
        self.0
    }

    /// Moves by `delta` steps, stopping at either end of the scale.
    pub fn stepped(self, delta: i64) -> Self {
        let moved = i64::from(self.0)
            .saturating_add(delta)
            .clamp(0, i64::from(Self::MAX));
        // `moved` is within 0..=MAX, so the conversion cannot fail.
        Self(u8::try_from(moved).unwrap_or(Self::MAX))
    }
}

impl fmt::Display for Brightness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_both_ends_of_the_scale() {
        assert_eq!(Brightness::new(0).unwrap().value(), 0);
        assert_eq!(Brightness::new(50).unwrap().value(), 50);
    }

    #[test]
    fn rejects_a_value_above_the_scale() {
        assert!(matches!(
            Brightness::new(51),
            Err(Error::BrightnessOutOfRange { value: 51, max: 50 })
        ));
    }

    #[test]
    fn rejects_a_negative_value() {
        assert!(matches!(
            Brightness::new(-1),
            Err(Error::BrightnessOutOfRange { value: -1, .. })
        ));
    }

    #[test]
    fn stepping_up_stops_at_the_top() {
        assert_eq!(Brightness::new(48).unwrap().stepped(5).value(), 50);
    }

    #[test]
    fn stepping_down_stops_at_zero() {
        assert_eq!(Brightness::new(3).unwrap().stepped(-5).value(), 0);
    }

    #[test]
    fn stepping_within_the_scale_moves_by_the_delta() {
        assert_eq!(Brightness::new(20).unwrap().stepped(-5).value(), 15);
    }
}
