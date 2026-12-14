use ::window::parameters::Border;
use ::window::ResizeIncrement;

/// The narrowest a window may be made, in columns. A shell's line editor
/// cannot work in a window a few columns wide: readline takes a width of
/// one column to mean 80, and lays out a prompt wider than the window
/// wrongly, so what it drew is scrambled when the window widens again.
pub const MIN_COLS: u16 = 10;

pub struct ResizeIncrementCalculator {
    pub x: u16,
    pub y: u16,
    pub padding_left: usize,
    pub padding_top: usize,
    pub padding_right: usize,
    pub padding_bottom: usize,
    pub border: Border,
    pub tab_bar_height: usize,
}

impl Into<ResizeIncrement> for ResizeIncrementCalculator {
    fn into(self) -> ResizeIncrement {
        let base_width = (self.padding_left
            + self.padding_right
            + (self.border.left + self.border.right).get()) as u16;
        let base_height = (self.padding_top
            + self.padding_bottom
            + (self.border.top + self.border.bottom).get()
            + self.tab_bar_height) as u16;
        ResizeIncrement {
            x: self.x,
            y: self.y,
            base_width,
            base_height,
            // The padding, borders and tab bar, plus MIN_COLS columns and
            // one row.
            min_width: base_width.saturating_add(self.x.saturating_mul(MIN_COLS)),
            min_height: base_height.saturating_add(self.y),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn calc() -> ResizeIncrementCalculator {
        ResizeIncrementCalculator {
            x: 9,
            y: 20,
            padding_left: 14,
            padding_top: 10,
            padding_right: 14,
            padding_bottom: 10,
            border: Border::default(),
            tab_bar_height: 30,
        }
    }

    #[test]
    fn minimum_is_the_padding_plus_min_cols_and_a_row() {
        let incr: ResizeIncrement = calc().into();
        assert_eq!(incr.min_width, 28 + 9 * MIN_COLS);
        assert_eq!(incr.min_height, 50 + 20);
    }

    #[test]
    fn without_steps_keeps_the_minimum() {
        let incr: ResizeIncrement = calc().into();
        let plain = incr.without_steps();
        assert_eq!(
            (plain.x, plain.y, plain.base_width, plain.base_height),
            (1, 1, 0, 0)
        );
        assert_eq!(
            (plain.min_width, plain.min_height),
            (incr.min_width, incr.min_height)
        );
    }
}
