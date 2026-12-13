//! Where the panel sits. The rail is the fixed point: expanding and
//! collapsing never move it on screen. All values are logical pixels with a
//! top-left origin.

use ohmyc_core::assistant::persist::PanelAnchor;

pub const RAIL_WIDTH: f64 = 56.0;
pub const PANEL_WIDTH: f64 = 592.0;
pub const PANEL_HEIGHT: f64 = 400.0;
const EDGE_MARGIN: f64 = 16.0;

/// A monitor's usable area (menu bar and Dock excluded).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
}

/// Left edge of the work area, vertically centered.
pub fn default_anchor(work: WorkArea) -> PanelAnchor {
    PanelAnchor {
        x: work.x + EDGE_MARGIN,
        y: work.y + ((work.height - PANEL_HEIGHT) / 2.0).max(0.0),
    }
}

/// Pull a saved anchor back on screen, e.g. after a display was unplugged.
pub fn clamp_anchor(anchor: PanelAnchor, work: WorkArea) -> PanelAnchor {
    let max_x = (work.x + work.width - RAIL_WIDTH).max(work.x);
    let max_y = (work.y + work.height - PANEL_HEIGHT).max(work.y);
    PanelAnchor {
        x: anchor.x.clamp(work.x, max_x),
        y: anchor.y.clamp(work.y, max_y),
    }
}

/// Window frame for a rail anchored at `anchor`. Returns the frame and
/// whether the queue opens to the left of the rail because the right side
/// has no room.
pub fn frame_for(anchor: PanelAnchor, expanded: bool, work: WorkArea) -> (Frame, bool) {
    if !expanded {
        return (
            Frame {
                x: anchor.x,
                y: anchor.y,
                width: RAIL_WIDTH,
            },
            false,
        );
    }
    let mirrored = anchor.x + PANEL_WIDTH > work.x + work.width;
    let x = if mirrored {
        anchor.x - (PANEL_WIDTH - RAIL_WIDTH)
    } else {
        anchor.x
    };
    (
        Frame {
            x,
            y: anchor.y,
            width: PANEL_WIDTH,
        },
        mirrored,
    )
}

/// Inverse of `frame_for`: where the rail is, given the window's position.
pub fn anchor_from_window(x: f64, y: f64, expanded: bool, mirrored: bool) -> PanelAnchor {
    let rail_x = if expanded && mirrored {
        x + (PANEL_WIDTH - RAIL_WIDTH)
    } else {
        x
    };
    PanelAnchor { x: rail_x, y }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: WorkArea = WorkArea {
        x: 0.0,
        y: 25.0,
        width: 1440.0,
        height: 875.0,
    };

    #[test]
    fn default_anchor_hugs_the_left_edge_and_centers() {
        let anchor = default_anchor(WORK);
        assert_eq!(anchor.x, 16.0);
        assert_eq!(anchor.y, 25.0 + (875.0 - 400.0) / 2.0);
    }

    #[test]
    fn expanding_rightward_keeps_the_rail_where_it_was() {
        let anchor = default_anchor(WORK);
        let (collapsed, _) = frame_for(anchor, false, WORK);
        let (expanded, mirrored) = frame_for(anchor, true, WORK);
        assert!(!mirrored);
        assert_eq!(expanded.x, collapsed.x);
        assert_eq!(expanded.width, 592.0);
        assert_eq!(anchor_from_window(expanded.x, expanded.y, true, mirrored), anchor);
    }

    #[test]
    fn near_the_right_edge_the_queue_opens_leftward_and_the_rail_stays() {
        let anchor = PanelAnchor { x: 1300.0, y: 200.0 };
        let (expanded, mirrored) = frame_for(anchor, true, WORK);
        assert!(mirrored);
        assert_eq!(
            expanded.x + expanded.width,
            anchor.x + RAIL_WIDTH,
            "rail's right edge is unmoved"
        );
        assert!(expanded.x >= WORK.x);
        assert_eq!(anchor_from_window(expanded.x, expanded.y, true, mirrored), anchor);
        let (collapsed, _) = frame_for(anchor, false, WORK);
        assert_eq!(collapsed.x, anchor.x);
    }

    #[test]
    fn exactly_fitting_does_not_mirror() {
        let anchor = PanelAnchor {
            x: 1440.0 - 592.0,
            y: 100.0,
        };
        assert!(!frame_for(anchor, true, WORK).1);
        let one_more = PanelAnchor {
            x: anchor.x + 1.0,
            ..anchor
        };
        assert!(frame_for(one_more, true, WORK).1);
    }

    #[test]
    fn off_screen_anchor_is_pulled_back() {
        let anchor = clamp_anchor(PanelAnchor { x: 5000.0, y: -300.0 }, WORK);
        assert_eq!(anchor.x, 1440.0 - RAIL_WIDTH);
        assert_eq!(anchor.y, 25.0);
    }
}
