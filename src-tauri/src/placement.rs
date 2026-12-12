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

/// The top left corner for a panel of `width` by `height` opened from `icon`.
///
/// The panel is centred on the icon and hangs below it when the icon is in the
/// upper half of the screen (the macOS menu bar, a Windows taskbar at the top),
/// or stands above it otherwise. It keeps `gap` away from the icon and from the
/// edges of `screen`, the part of the display that windows may use.
pub fn beside_icon(icon: Area, width: f64, height: f64, screen: Area, gap: f64) -> (f64, f64) {
    let centred = icon.x + icon.width / 2.0 - width / 2.0;
    let leftmost = screen.x + gap;
    let rightmost = (screen.right() - gap - width).max(leftmost);
    let x = centred.clamp(leftmost, rightmost);

    let icon_is_up = icon.y + icon.height / 2.0 < screen.y + screen.height / 2.0;
    let wanted = if icon_is_up {
        icon.bottom() + gap
    } else {
        icon.y - gap - height
    };
    let topmost = screen.y + gap;
    let bottommost = (screen.bottom() - gap - height).max(topmost);
    let y = wanted.clamp(topmost, bottommost);

    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1440 by 900 display with a 24 pixel menu bar above the usable part.
    const UNDER_A_MENU_BAR: Area = Area {
        x: 0.0,
        y: 24.0,
        width: 1440.0,
        height: 876.0,
    };

    /// A 1920 by 1080 display with a 40 pixel taskbar below the usable part.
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
    fn a_panel_stands_above_an_icon_in_a_taskbar_at_the_bottom() {
        let corner = beside_icon(icon_at(1700.0, 1048.0), 320.0, 200.0, ABOVE_A_TASKBAR, 6.0);

        assert_eq!(corner, (1552.0, 834.0));
    }

    #[test]
    fn a_panel_opened_from_an_icon_at_the_edge_stays_on_the_screen() {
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
    fn a_panel_taller_than_the_screen_starts_at_the_top_of_it() {
        let corner = beside_icon(icon_at(1000.0, 0.0), 320.0, 2000.0, UNDER_A_MENU_BAR, 6.0);

        assert_eq!(corner, (852.0, 30.0));
    }
}
