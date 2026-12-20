//! Mini stays fixed on screen as adjacent content opens. All coordinates
//! are logical pixels measured from the top left.

use ohmyc_core::assistant::persist::PanelAnchor;

use crate::assistant::{AssistantLayout, AssistantSurface, AssistantViewport};

const MINI_WIDTH: f64 = 120.0;
const MINI_HEIGHT: f64 = 100.0;
const GAP: f64 = 10.0;
const RAIL_WIDTH: f64 = 56.0;
const PANEL_WIDTH: f64 = 592.0;
const REPLIES_WIDTH: f64 = 390.0;
const MAX_HEIGHT: f64 = 400.0;
const EDGE_MARGIN: f64 = 16.0;

// Leave room on either side of Mini for the largest panel, including at screen edges.
const MINI_LEFT: f64 = GAP + PANEL_WIDTH;
const MINI_TOP: f64 = MAX_HEIGHT - MINI_HEIGHT;
pub const WEBVIEW_WIDTH: f64 = MINI_WIDTH + 2.0 * MINI_LEFT;
pub const WEBVIEW_HEIGHT: f64 = MINI_HEIGHT + 2.0 * MINI_TOP;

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
    pub height: f64,
    pub layout: AssistantLayout,
}

impl Frame {
    /// Leave the original content rect and Mini's webview coordinates intact.
    /// No native resize occurs on a keystroke or on the idle timeout.
    pub fn reserve_keys(&mut self, work: WorkArea) {
        let anchor = self.anchor();
        let below = anchor.y + MINI_HEIGHT;
        let above = anchor.y - work.y;
        let room = work.y + work.height - below;
        let height = 112.0;
        let top = if room >= height {
            below
        } else if above >= height {
            anchor.y - height
        } else {
            return;
        };
        // Compact surfaces leave both sides free. In taller views stay clear
        // of the rail or list even when Mini sits at the screen edge.
        let mut min = work.x;
        let mut max = work.x + work.width;
        if self.height > MINI_HEIGHT {
            if self.layout.mirrored {
                min = anchor.x;
            } else {
                max = anchor.x + MINI_WIDTH;
            }
        }
        let width = 212.0_f64.min(max - min);
        let left = (anchor.x + (MINI_WIDTH - width) / 2.0).clamp(min, (max - width).max(min));
        let x = self.x.min(left);
        let y = self.y.min(top);
        let content = AssistantViewport {
            left: self.x - x,
            top: self.y - y,
            width: self.width,
            height: self.height,
        };
        self.layout.content = Some(content);
        self.layout.keys = Some(AssistantViewport {
            left: left - x,
            top: top - y,
            width,
            height,
        });
        self.width = (self.x + self.width).max(left + width) - x;
        self.height = (self.y + self.height).max(top + height) - y;
        self.x = x;
        self.y = y;
        if let Some(view) = &mut self.layout.viewport {
            view.left -= content.left;
            view.top -= content.top;
            view.width = self.width;
            view.height = self.height;
        }
    }

    pub fn has_mini_gutters(self) -> bool {
        self.height > MINI_HEIGHT
    }

    /// Window-local points above or below Mini pass through. Keep the bridge
    /// across the gap at Mini's height so the pointer can reach the hover rail.
    pub fn passes_mouse_through(self, x: f64, y: f64) -> bool {
        if let Some(rect) = self.layout.content {
            if !(0.0..self.width).contains(&x) || !(0.0..self.height).contains(&y) {
                return false;
            }
            if !(rect.left..rect.left + rect.width).contains(&x) || !(rect.top..rect.top + rect.height).contains(&y) {
                return true;
            }
        }
        let anchor = self.anchor();
        let mini_left = anchor.x - self.x;
        let top = anchor.y - self.y;
        let column = (mini_left - GAP)..(mini_left + MINI_WIDTH + GAP);
        column.contains(&x)
            && (0.0..self.width).contains(&x)
            && (0.0..self.height).contains(&y)
            && !(top..top + MINI_HEIGHT).contains(&y)
    }

    /// Recover Mini's position after dragging any part of the window.
    pub fn anchor(self) -> PanelAnchor {
        let rect = self.layout.content.unwrap_or(AssistantViewport {
            left: 0.0,
            top: 0.0,
            width: self.width,
            height: self.height,
        });
        PanelAnchor {
            x: self.x
                + rect.left
                + if self.layout.mirrored {
                    rect.width - MINI_WIDTH
                } else {
                    0.0
                },
            y: self.y + rect.top + self.layout.mini_top,
        }
    }
}

/// Left edge of the work area, vertically centered.
pub fn default_anchor(work: WorkArea) -> PanelAnchor {
    PanelAnchor {
        x: work.x + EDGE_MARGIN,
        y: work.y + ((work.height - MINI_HEIGHT) / 2.0).max(0.0),
    }
}

/// Pull a saved anchor back on screen, including positions saved by the narrower rail.
pub fn clamp_anchor(anchor: PanelAnchor, work: WorkArea) -> PanelAnchor {
    PanelAnchor {
        x: anchor.x.clamp(work.x, work.x + (work.width - MINI_WIDTH).max(0.0)),
        y: anchor.y.clamp(work.y, work.y + (work.height - MINI_HEIGHT).max(0.0)),
    }
}

pub fn frame_for(anchor: PanelAnchor, surface: AssistantSurface, rows: u32, work: WorkArea) -> Frame {
    use AssistantSurface::*;

    let anchor = clamp_anchor(anchor, work);
    let (side_width, height) = match surface {
        Mini => (0.0, MINI_HEIGHT),
        // One 64px card and up to 14px of card edges fit inside Mini's height.
        Stack => (GAP + REPLIES_WIDTH, MINI_HEIGHT),
        List => {
            let cards = f64::from(rows.max(1)) * (64.0 + 8.0) - 8.0;
            (GAP + REPLIES_WIDTH, cards.clamp(MINI_HEIGHT, MAX_HEIGHT))
        }
        HoverRail | Rail => (GAP + RAIL_WIDTH, MAX_HEIGHT),
        Panel => (GAP + PANEL_WIDTH, MAX_HEIGHT),
    };

    // If neither side fits, give the content the larger side without moving Mini.
    let left = anchor.x - work.x;
    let right = (work.x + work.width - anchor.x - MINI_WIDTH).max(0.0);
    let mirrored = right < side_width && left > right;
    let side_width = side_width.min(if mirrored { left } else { right });
    let width = MINI_WIDTH.min(work.width) + side_width;
    let height = height.min(work.height);
    let y = (anchor.y - (height - MINI_HEIGHT) / 2.0).clamp(work.y, work.y + (work.height - height));

    Frame {
        x: if mirrored { anchor.x - side_width } else { anchor.x },
        y,
        width,
        height,
        layout: AssistantLayout {
            keys: None,
            content: None,
            expanded: matches!(surface, Rail | List | Panel),
            mirrored,
            mini_top: anchor.y - y,
            viewport: Some(AssistantViewport {
                left: MINI_LEFT - if mirrored { side_width } else { 0.0 },
                top: MINI_TOP - (anchor.y - y),
                width,
                height,
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::AssistantSurface::*;
    use super::*;

    const WORK: WorkArea = WorkArea {
        x: 0.0,
        y: 25.0,
        width: 1440.0,
        height: 875.0,
    };

    #[test]
    fn surfaces_fit_their_contents_and_only_explicit_expansion_takes_focus() {
        let anchor = default_anchor(WORK);
        assert_eq!(anchor, PanelAnchor { x: 16.0, y: 412.5 });
        for (surface, rows, width, height, expanded) in [
            (Mini, 0, 120.0, 100.0, false),
            (Stack, 1, 520.0, 100.0, false),
            (Stack, 100, 520.0, 100.0, false),
            (HoverRail, 0, 186.0, 400.0, false),
            (Rail, 0, 186.0, 400.0, true),
            (List, 0, 520.0, 100.0, true),
            (List, 1, 520.0, 100.0, true),
            (List, 2, 520.0, 136.0, true),
            (List, 6, 520.0, 400.0, true),
            (List, 5, 520.0, 352.0, true),
            (List, u32::MAX, 520.0, 400.0, true),
            (Panel, 0, 722.0, 400.0, true),
        ] {
            let frame = frame_for(anchor, surface, rows, WORK);
            assert_eq!((frame.width, frame.height), (width, height));
            assert_eq!(frame.layout.expanded, expanded);
            assert!(!frame.layout.mirrored);
            assert_eq!(frame.layout.mini_top, (height - 100.0) / 2.0);
            assert_eq!(frame.anchor(), anchor);
        }
    }

    #[test]
    fn only_the_empty_space_above_and_below_mini_passes_clicks_through() {
        for surface in [HoverRail, Rail, Panel, List] {
            let frame = frame_for(default_anchor(WORK), surface, 20, WORK);
            assert!(frame.has_mini_gutters());
            for x in [0.0, 60.0, 125.0, 129.5] {
                assert!(frame.passes_mouse_through(x, 149.5));
                assert!(!frame.passes_mouse_through(x, 150.0));
                assert!(!frame.passes_mouse_through(x, 249.5));
                assert!(frame.passes_mouse_through(x, 250.0));
            }
            for y in [0.0, 200.0, 399.5] {
                assert!(!frame.passes_mouse_through(130.0, y));
                assert!(!frame.passes_mouse_through(frame.width - 1.0, y));
            }
            assert!(!frame.passes_mouse_through(-1.0, 0.0));
            assert!(!frame.passes_mouse_through(60.0, 400.0));
        }
    }

    #[test]
    fn gutters_follow_mini_when_mirrored_and_clamped_against_screen_edges() {
        let top = frame_for(PanelAnchor { x: 1320.0, y: 25.0 }, Rail, 0, WORK);
        assert!(!top.passes_mouse_through(55.5, 300.0));
        assert!(top.passes_mouse_through(56.0, 300.0));
        assert!(!top.passes_mouse_through(60.0, 99.5));
        assert!(top.passes_mouse_through(185.5, 100.0));
        assert!(!top.passes_mouse_through(186.0, 100.0));

        let bottom = frame_for(PanelAnchor { x: 1320.0, y: 800.0 }, List, 2, WORK);
        assert!(!bottom.passes_mouse_through(389.5, 0.0));
        assert!(bottom.passes_mouse_through(460.0, 35.5));
        assert!(!bottom.passes_mouse_through(460.0, 36.0));
    }

    #[test]
    fn key_display_preserves_anchor_and_only_the_original_hit_targets() {
        for anchor in [
            PanelAnchor { x: 0.0, y: 25.0 },
            PanelAnchor { x: 725.0, y: 684.0 },
            PanelAnchor { x: 1320.0, y: 800.0 },
        ] {
            for surface in [Mini, Stack, HoverRail, Rail, Panel, List] {
                let original = frame_for(anchor, surface, 3, WORK);
                let mut frame = original;
                frame.reserve_keys(WORK);
                assert_eq!(frame.anchor(), anchor);
                let keys = frame.layout.keys.unwrap();
                assert!(frame.passes_mouse_through(keys.left + 60.0, keys.top + 48.0));
                assert!(frame.has_mini_gutters());
                let content = frame.layout.content.unwrap();
                for x in [0.0, 59.0, 120.0, original.width - 1.0] {
                    for y in [0.0, 50.0, original.height - 1.0] {
                        if x < original.width {
                            assert_eq!(
                                frame.passes_mouse_through(content.left + x, content.top + y),
                                original.passes_mouse_through(x, y)
                            );
                        }
                    }
                }
                let view = frame.layout.viewport.unwrap();
                assert_eq!(view.left + anchor.x - frame.x, MINI_LEFT);
                assert_eq!(view.top + anchor.y - frame.y, MINI_TOP);
                assert!(frame.x >= WORK.x && frame.x + frame.width <= WORK.width);
                assert!(frame.y >= WORK.y && frame.y + frame.height <= WORK.y + WORK.height);
                frame.x += 12.0;
                assert_eq!(frame.anchor().x, anchor.x + 12.0);
            }
        }
    }

    #[test]
    fn compact_windows_accept_clicks_everywhere_without_tracking() {
        for surface in [Mini, Stack, List] {
            let frame = frame_for(default_anchor(WORK), surface, 1, WORK);
            assert!(!frame.has_mini_gutters());
            assert!(!frame.passes_mouse_through(60.0, 0.0));
            assert!(!frame.passes_mouse_through(60.0, 99.5));
        }
    }

    #[test]
    fn mini_stays_at_one_webview_position_as_the_window_moves_and_resizes() {
        for anchor in [
            PanelAnchor { x: 0.0, y: 25.0 },
            PanelAnchor { x: 1202.0, y: 370.0 },
            PanelAnchor { x: 1320.0, y: 800.0 },
        ] {
            for surface in [Mini, List, HoverRail, Panel, Stack] {
                let frame = frame_for(anchor, surface, 3, WORK);
                let viewport = frame.layout.viewport.unwrap();
                assert_eq!((viewport.width, viewport.height), (frame.width, frame.height));
                assert_eq!(viewport.left + anchor.x - frame.x, 602.0);
                assert_eq!(viewport.top + anchor.y - frame.y, 300.0);
                assert!(viewport.left >= 0.0 && viewport.left + viewport.width <= WEBVIEW_WIDTH);
                assert!(viewport.top >= 0.0 && viewport.top + viewport.height <= WEBVIEW_HEIGHT);
            }
        }
    }

    #[test]
    fn old_rail_or_unplugged_display_positions_keep_the_whole_mini_visible() {
        let frame = frame_for(PanelAnchor { x: 1384.0, y: -300.0 }, Mini, 0, WORK);
        assert_eq!((frame.x, frame.y), (1320.0, 25.0));
        let panel = frame_for(PanelAnchor { x: -5000.0, y: 8000.0 }, Panel, 0, WORK);
        assert_eq!((panel.x, panel.y), (0.0, 500.0));
        assert_eq!(panel.layout.mini_top, 300.0);
    }

    #[test]
    fn exactly_fitting_does_not_mirror() {
        let anchor = PanelAnchor { x: 718.0, y: 100.0 };
        assert!(!frame_for(anchor, Panel, 0, WORK).layout.mirrored);
        let panel = frame_for(PanelAnchor { x: 719.0, ..anchor }, Panel, 0, WORK);
        assert!(panel.layout.mirrored);
        assert_eq!(panel.x, 117.0);
        assert_eq!(panel.layout.mini_top, 75.0);
    }

    #[test]
    fn narrow_secondary_screen_uses_the_larger_side_and_clamps_height() {
        let work = WorkArea {
            x: -800.0,
            y: -300.0,
            width: 800.0,
            height: 300.0,
        };
        for (x, left, mirrored) in [(-520.0, -520.0, false), (-400.0, -800.0, true)] {
            let anchor = PanelAnchor { x, y: -250.0 };
            let frame = frame_for(anchor, Panel, 0, work);
            assert_eq!((frame.x, frame.y), (left, -300.0));
            assert_eq!((frame.width, frame.height), (520.0, 300.0));
            assert_eq!(frame.layout.mirrored, mirrored);
            assert_eq!(frame.anchor(), anchor);
        }
    }

    #[test]
    fn dragging_a_mirrored_panel_and_switching_surfaces_preserves_mini() {
        let mut frame = frame_for(PanelAnchor { x: 1320.0, y: 800.0 }, Panel, 0, WORK);
        assert_eq!((frame.x, frame.y), (718.0, 500.0));
        assert!(frame.layout.mirrored);
        frame.x -= 90.0;
        frame.y -= 40.0;
        let dragged = PanelAnchor { x: 1230.0, y: 760.0 };
        assert_eq!(frame.anchor(), dragged);
        for surface in [Mini, Stack, HoverRail, Rail, Panel, List, Mini] {
            frame = frame_for(frame.anchor(), surface, 4, WORK);
            assert_eq!(frame.anchor(), dragged);
            assert!(frame.x >= WORK.x && frame.x + frame.width <= 1440.0);
            assert!(frame.y >= WORK.y && frame.y + frame.height <= 900.0);
        }
        assert_eq!((frame.x, frame.y), (1230.0, 760.0));
    }
}
