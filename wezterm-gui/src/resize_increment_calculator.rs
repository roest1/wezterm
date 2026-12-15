use crate::termwindow::resize::effective_right_padding;
use ::window::parameters::Border;
use ::window::ResizeIncrement;
use config::{ConfigHandle, Dimension, DimensionContext};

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
    /// Non-percent horizontal/vertical padding in pixels, used for `min_width`
    /// and `min_height` so percentage padding cannot ratchet the minimum size
    /// up with the window's current dimensions.
    pub fixed_padding_width: usize,
    pub fixed_padding_height: usize,
    /// Sum of horizontal/vertical `Dimension::Percent` padding fractions (e.g.
    /// `0.5` for 25% left + 25% right).
    pub percent_padding_width: f32,
    pub percent_padding_height: f32,
    pub border: Border,
    pub tab_bar_height: usize,
}

impl ResizeIncrementCalculator {
    /// Splits configured `window_padding` into its fixed pixel contribution
    /// (independent of current window dimensions) and its percentage fraction
    /// along each axis.
    pub fn padding_for_minimum(
        config: &ConfigHandle,
        h_context: DimensionContext,
        v_context: DimensionContext,
    ) -> (usize, usize, f32, f32) {
        let fixed_h = DimensionContext {
            pixel_max: 0.0,
            ..h_context
        };
        let fixed_v = DimensionContext {
            pixel_max: 0.0,
            ..v_context
        };
        let fixed_width = config.window_padding.left.evaluate_as_pixels(fixed_h) as usize
            + effective_right_padding(config, fixed_h);
        let fixed_height = config.window_padding.top.evaluate_as_pixels(fixed_v) as usize
            + config.window_padding.bottom.evaluate_as_pixels(fixed_v) as usize;
        let pct = |dim: Dimension| match dim {
            Dimension::Percent(p) if p > 0.0 => p,
            _ => 0.0,
        };
        let percent_width = pct(config.window_padding.left) + pct(config.window_padding.right);
        let percent_height = pct(config.window_padding.top) + pct(config.window_padding.bottom);
        (fixed_width, fixed_height, percent_width, percent_height)
    }
}

/// Smallest total span `W` such that `W - percent * W - fixed >= content`,
/// i.e. `ceil((fixed + content) / (1 - percent))`, independent of current
/// window size.
fn min_span(fixed: usize, content: usize, percent: f32) -> u16 {
    let need = fixed.saturating_add(content);
    let total = if percent > 0.0 && percent < 1.0 {
        ((need as f32) / (1.0 - percent)).ceil() as usize
    } else {
        need
    };
    total.min(u16::MAX as usize) as u16
}

impl Into<ResizeIncrement> for ResizeIncrementCalculator {
    fn into(self) -> ResizeIncrement {
        let border_width = (self.border.left + self.border.right).get() as usize;
        let border_height = (self.border.top + self.border.bottom).get() as usize;
        let base_width = (self.padding_left + self.padding_right + border_width) as u16;
        let base_height =
            (self.padding_top + self.padding_bottom + border_height + self.tab_bar_height) as u16;
        ResizeIncrement {
            x: self.x,
            y: self.y,
            base_width,
            base_height,
            // Fixed padding, borders and tab bar plus MIN_COLS columns / one
            // row, scaled for any percentage padding so the minimum stays
            // independent of the window's current size.
            min_width: min_span(
                self.fixed_padding_width.saturating_add(border_width),
                (self.x as usize).saturating_mul(MIN_COLS as usize),
                self.percent_padding_width,
            ),
            min_height: min_span(
                self.fixed_padding_height
                    .saturating_add(border_height)
                    .saturating_add(self.tab_bar_height),
                self.y as usize,
                self.percent_padding_height,
            ),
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
            fixed_padding_width: 28,
            fixed_padding_height: 20,
            percent_padding_width: 0.0,
            percent_padding_height: 0.0,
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
    fn percent_padding_minimum_is_independent_of_current_window_size() {
        // E.g. 25% left + 25% right on a 1920px window evaluates to 480px per
        // side right now, but the minimum width for 10 cols of 9px is 90 / 0.5
        // = 180px, not 960 + 90 = 1050px.
        let mut c = calc();
        c.padding_left = 480;
        c.padding_right = 480;
        c.fixed_padding_width = 0;
        c.percent_padding_width = 0.5;
        let incr: ResizeIncrement = c.into();
        assert_eq!(incr.min_width, 180);
    }

    #[test]
    fn mixed_fixed_and_percent_padding_minimum() {
        // 25% left + 9px right + 10 cols of 9px => (9 + 90) / 0.75 = 132px.
        let mut c = calc();
        c.padding_left = 480;
        c.padding_right = 9;
        c.fixed_padding_width = 9;
        c.percent_padding_width = 0.25;
        let incr: ResizeIncrement = c.into();
        assert_eq!(incr.min_width, 132);
    }

    #[test]
    fn degenerate_percent_padding_does_not_overflow() {
        let mut c = calc();
        c.fixed_padding_width = 10;
        c.percent_padding_width = 1.0;
        let incr: ResizeIncrement = c.into();
        assert_eq!(incr.min_width, 10 + 9 * MIN_COLS);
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
