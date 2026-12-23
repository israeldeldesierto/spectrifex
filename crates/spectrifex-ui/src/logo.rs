//! The mark of Spectrifex as polygons, taken from `fexarium-brand` with the
//! `svg_points.py` of fexarium-kit.

use fx_ui::arena::logo::Ink;
use fx_ui::arena::{Logo, LogoArt, LogoInk};

pub const MARK: Logo<'static> = Logo {
    full: &FULL,
    // The kit takes `compact` up to 32 px, the height of the header. Inside the
    // app it is always the full drawing.
    compact: &FULL,
    ink: LogoInk::Theme,
};

const FULL: LogoArt = LogoArt {
    width: 176.600,
    height: 100.000,
    parts: &[
        (
            &[
                [16.300, 65.000],
                [56.300, 65.000],
                [72.600, 30.000],
                [162.600, 30.000],
                [176.600, 0.000],
                [46.600, 0.000],
            ],
            Ink::Letter,
        ),
        (
            &[
                [0.000, 100.000],
                [130.000, 100.000],
                [160.300, 35.000],
                [120.300, 35.000],
                [104.000, 70.000],
                [14.000, 70.000],
            ],
            Ink::Letter,
        ),
        (
            &[
                [61.300, 65.000],
                [71.300, 65.000],
                [85.300, 35.000],
                [75.300, 35.000],
            ],
            Ink::Stripe,
        ),
        (
            &[
                [76.300, 65.000],
                [86.300, 65.000],
                [100.300, 35.000],
                [90.300, 35.000],
            ],
            Ink::Stripe,
        ),
        (
            &[
                [91.300, 65.000],
                [101.300, 65.000],
                [115.300, 35.000],
                [105.300, 35.000],
            ],
            Ink::Stripe,
        ),
    ],
};
