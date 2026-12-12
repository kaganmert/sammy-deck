//! Where the Quick Panel goes on the desktop.

/// A rectangle on the desktop, in physical pixels, with the y axis pointing down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    fn right(self) -> f64 {
        self.x + self.width
    }

    fn bottom(self) -> f64 {
        self.y + self.height
    }
}

impl Area {
    /// Whether the point is in the area. An area ends just before the one
    /// that starts at its right or bottom edge.
    fn holds(self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// Which of `displays` the icon is on: the one that holds its centre. An icon
/// in a menu bar sticks out a little above the Display it is on.
pub fn display_of(icon: Area, displays: &[Area]) -> Option<usize> {
    let (x, y) = (icon.x + icon.width / 2.0, icon.y + icon.height / 2.0);
    displays.iter().position(|display| display.holds(x, y))
}

/// The top left corner for a panel of `width` by `height` opened from `icon`.
///
/// The panel is centred on the icon and hangs `gap` below it, and is then moved
/// as little as it takes to keep it `gap` inside `usable`, the part of the
/// Display that windows may use. Below an icon in the macOS menu bar that moves
/// nothing; from an icon in a taskbar at the bottom it puts the panel just
/// above the taskbar.
pub fn beside_icon(icon: Area, width: f64, height: f64, usable: Area, gap: f64) -> (f64, f64) {
    let centred = icon.x + icon.width / 2.0 - width / 2.0;
    let leftmost = usable.x + gap;
    let rightmost = (usable.right() - gap - width).max(leftmost);

    let below = icon.bottom() + gap;
    let topmost = usable.y + gap;
    let bottommost = (usable.bottom() - gap - height).max(topmost);

    (
        centred.clamp(leftmost, rightmost),
        below.clamp(topmost, bottommost),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1440 by 900 Display with a 24 pixel menu bar above the usable part.
    const UNDER_A_MENU_BAR: Area = Area {
        x: 0.0,
        y: 24.0,
        width: 1440.0,
        height: 876.0,
    };

    /// A 1920 by 1080 Display with a 40 pixel taskbar below the usable part.
    const ABOVE_A_TASKBAR: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    };

    fn icon_at(x: f64, y: f64) -> Area {
        Area {
            x,
            y,
            width: 24.0,
            height: 24.0,
        }
    }

    #[test]
    fn a_panel_hangs_centred_below_an_icon_in_the_menu_bar() {
        let corner = beside_icon(icon_at(1000.0, 0.0), 320.0, 200.0, UNDER_A_MENU_BAR, 6.0);

        assert_eq!(corner, (852.0, 30.0));
    }

    #[test]
    fn a_panel_hangs_a_gap_below_its_icon_wherever_the_icon_is() {
        let corner = beside_icon(icon_at(1000.0, 300.0), 320.0, 200.0, UNDER_A_MENU_BAR, 6.0);

        assert_eq!(corner, (852.0, 330.0));
    }

    #[test]
    fn a_panel_opened_from_a_taskbar_at_the_bottom_stands_just_above_the_taskbar() {
        let corner = beside_icon(icon_at(1700.0, 1048.0), 320.0, 200.0, ABOVE_A_TASKBAR, 6.0);

        assert_eq!(corner, (1552.0, 834.0));
    }

    #[test]
    fn a_panel_opened_from_an_icon_at_the_edge_stays_on_the_display() {
        let corner = beside_icon(icon_at(1410.0, 0.0), 320.0, 200.0, UNDER_A_MENU_BAR, 6.0);

        assert_eq!(corner, (1114.0, 30.0));
    }

    #[test]
    fn a_panel_follows_its_icon_onto_a_display_left_of_the_main_one() {
        let second_display = Area {
            x: -1440.0,
            ..UNDER_A_MENU_BAR
        };

        let corner = beside_icon(icon_at(-1438.0, 0.0), 320.0, 200.0, second_display, 6.0);

        assert_eq!(corner, (-1434.0, 30.0));
    }

    #[test]
    fn a_panel_taller_than_the_display_starts_at_the_top_of_it() {
        let corner = beside_icon(icon_at(1000.0, 0.0), 320.0, 2000.0, UNDER_A_MENU_BAR, 6.0);

        assert_eq!(corner, (852.0, 30.0));
    }

    /// Three Displays side by side and below one another, as their corners and
    /// sizes are reported: a wide one, a small one below it, a tall one to the
    /// right that starts higher up.
    const WIDE: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 5120.0,
        height: 2880.0,
    };
    const BELOW: Area = Area {
        x: 1664.0,
        y: 3652.0,
        width: 3456.0,
        height: 2234.0,
    };
    const TALL: Area = Area {
        x: 5120.0,
        y: -1468.0,
        width: 2880.0,
        height: 5120.0,
    };

    #[test]
    fn an_icon_is_on_the_display_whose_area_holds_its_centre() {
        let icon = Area {
            x: 3954.0,
            y: -2.0,
            width: 76.0,
            height: 66.0,
        };

        assert_eq!(display_of(icon, &[WIDE, BELOW, TALL]), Some(0));
    }

    #[test]
    fn an_icon_in_the_menu_bar_of_another_display_is_on_that_display() {
        let icon = Area {
            x: 7600.0,
            y: -1470.0,
            width: 76.0,
            height: 66.0,
        };

        assert_eq!(display_of(icon, &[WIDE, BELOW, TALL]), Some(2));
    }

    #[test]
    fn an_icon_where_two_displays_meet_is_on_the_one_that_starts_there() {
        let icon = Area {
            x: 5082.0,
            y: -2.0,
            width: 76.0,
            height: 66.0,
        };

        assert_eq!(display_of(icon, &[WIDE, BELOW, TALL]), Some(2));
    }

    #[test]
    fn an_icon_that_is_on_no_display_is_on_none() {
        let icon = Area {
            x: 100.0,
            y: 3000.0,
            width: 76.0,
            height: 66.0,
        };

        assert_eq!(display_of(icon, &[WIDE, BELOW, TALL]), None);
    }
}
