//! Dragging a tab out of a tab bar as a small box that follows the pointer,
//! then grows into a full window where it is dropped, or joins the tab bar of
//! the window it is dropped on.
//!
//! The box is a real window: the tab moves to a new mux window as soon as it
//! leaves the tab bar, and that window is made small and handed to the
//! compositor, which moves it with the pointer (`xdg_toplevel_drag_v1` on
//! Wayland). Its terminal keeps the size it had, so the box shows the top left
//! of it and nothing is resized until it has grown back to that size.
//!
//! Where the windowing system cannot do this, `WindowOps::can_tab_drag` says
//! so and the tab moves to a new window when the button is let go, as before.

use crate::frontend::front_end;
use crate::tabbar::TabBarItem;
use crate::termwindow::{TermWindowNotif, UIItem, UIItemType};
use ::window::{Dimensions, Point, WindowOps};
use mux::tab::TabId;
use mux::window::WindowId as MuxWindowId;
use mux::Mux;
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// How long the box takes to grow into a window.
const GROW: Duration = Duration::from_millis(180);
/// How long a window takes to shrink into the box, when its only tab is
/// dragged.
const SHRINK: Duration = Duration::from_millis(120);
/// How long the gap for a tab takes to open in another tab bar.
const GAP_OPEN: Duration = Duration::from_millis(120);
/// The box: the dragged tab and this many rows of its terminal below it.
const BOX_ROWS: usize = 5;
/// The box is at least this many cells wide.
const BOX_MIN_COLS: usize = 24;

/// The tab drag in progress in this process. The GUI runs on one thread.
#[derive(Clone, Debug)]
pub struct TabDrag {
    pub tab_id: TabId,
    /// The mux window the tab moved to: the box.
    pub box_window: Option<MuxWindowId>,
    /// Where the pointer sits in the box, in pixels.
    pub grab: (isize, isize),
    pub box_size: (usize, usize),
    /// The dragged tab's width in its tab bar: the gap other tab bars open.
    pub tab_width: f32,
}

thread_local! {
    static TAB_DRAG: RefCell<Option<TabDrag>> = RefCell::new(None);
}

pub fn current() -> Option<TabDrag> {
    TAB_DRAG.with(|d| d.borrow().clone())
}

fn begin(drag: TabDrag) {
    TAB_DRAG.with(|d| d.borrow_mut().replace(drag));
}

fn set_box_window(window: MuxWindowId) {
    TAB_DRAG.with(|d| {
        if let Some(drag) = d.borrow_mut().as_mut() {
            drag.box_window.replace(window);
        }
    });
}

fn end() -> Option<TabDrag> {
    TAB_DRAG.with(|d| d.borrow_mut().take())
}

/// A window that is still the box of a tab drag.
#[derive(Debug, Clone, Copy)]
pub struct TabBox {
    /// The size it grows to: what its terminal needs.
    pub full: Dimensions,
    pub growing: bool,
}

/// Where a dragged tab would land in a tab bar.
#[derive(Debug, Clone, Copy)]
pub struct TabDropHover {
    pub index: usize,
    pub since: Instant,
}

impl super::TermWindow {
    /// Whether this window's only tab is the one being dragged: then the
    /// window itself becomes the box, as soon as the tab moves.
    pub(super) fn has_lone_tab(&self) -> bool {
        Mux::get()
            .get_window(self.mux_window_id)
            .map(|window| window.count_tabs() == 1)
            .unwrap_or(false)
    }

    /// The tab at `tab_idx`, being dragged, has left the tab bar, or is
    /// this window's only tab. Turn it into a box that follows the pointer,
    /// if the windowing system can. False leaves the drag as it was.
    pub(super) fn begin_tab_drag(
        &mut self,
        item: &UIItem,
        tab_idx: usize,
        context: &dyn WindowOps,
    ) -> bool {
        if current().is_some() || self.tab_box.is_some() || !context.can_tab_drag() {
            return false;
        }
        let mux = Mux::get();
        let (tab, workspace, lone) = match mux.get_window(self.mux_window_id) {
            Some(window) => match window.get_tab_at_idx(tab_idx) {
                Some(tab) => (
                    tab.clone(),
                    window.get_workspace().to_string(),
                    window.count_tabs() == 1,
                ),
                None => return false,
            },
            None => return false,
        };
        // A mux server's tab moves by its request, when the button is let go.
        let remote = tab.iter_panes_ignoring_zoom().iter().any(|pos| {
            mux.get_domain(pos.pane.domain_id())
                .map(|domain| domain.detachable())
                .unwrap_or(true)
        });
        if remote {
            return false;
        }

        let cell_width = self.render_metrics.cell_size.width as usize;
        let cell_height = self.render_metrics.cell_size.height as usize;
        let box_width = (item.width + 4 * cell_width)
            .max(BOX_MIN_COLS * cell_width)
            .min(self.dimensions.pixel_width);
        let box_height =
            (item.y + item.height + BOX_ROWS * cell_height).min(self.dimensions.pixel_height);
        // In the box the tab is the first one in the bar.
        let first_tab_x = self
            .ui_items
            .iter()
            .filter_map(|item| match item.item_type {
                UIItemType::TabBar(TabBarItem::Tab { tab_idx: 0, .. }) => Some(item.x),
                _ => None,
            })
            .next()
            .unwrap_or(0);
        let grab_in_tab = self
            .dragging_tab_start_offset
            .unwrap_or(item.width as isize / 2)
            .clamp(0, item.width as isize);
        let grab = (
            (first_tab_x as isize + grab_in_tab).min(box_width as isize - 1),
            (item.y + item.height / 2) as isize,
        );

        begin(TabDrag {
            tab_id: tab.tab_id(),
            box_window: lone.then_some(self.mux_window_id),
            grab,
            box_size: (box_width, box_height),
            tab_width: item.width as f32,
        });
        if lone {
            // This window rides the drag, and shrinks into the box. Its tab
            // is its first, so the pointer stays on it as it shrinks.
            let pointer = self
                .dragging
                .as_ref()
                .map(|(_, event)| (event.coords.x, event.coords.y))
                .unwrap_or(grab);
            context.start_tab_drag(Some(pointer));
            self.tab_box = Some(TabBox {
                full: self.dimensions,
                growing: false,
            });
            self.animate_size((box_width, box_height), SHRINK, |_| {});
        } else {
            context.start_tab_drag(None);
        }

        // The compositor has the pointer now.
        self.dragging = None;
        self.dragging_tab_start_offset = None;
        self.current_mouse_buttons.clear();
        self.current_mouse_capture = None;
        context.set_cursor(None);

        if !lone {
            if let Some(mut window) = mux.get_window_mut(self.mux_window_id) {
                window.remove_tab_id(tab.tab_id());
            }
            // Announces the window when dropped, by when it has its tab.
            let window_id = mux.new_empty_window(Some(workspace), None);
            set_box_window(*window_id);
            if let Err(err) = mux.add_tab_to_window(&tab, *window_id) {
                log::error!("Failed to move tab to a new window: {err:#}");
            }
        }
        context.invalidate();
        true
    }

    /// Whether this new window is the box of the tab drag in progress, and
    /// if so, its size and where the pointer sits in it.
    pub(super) fn tab_box_for_new_window(
        mux_window_id: MuxWindowId,
    ) -> Option<((usize, usize), (isize, isize))> {
        let drag = current()?;
        let mux = Mux::get();
        let window = mux.get_window(mux_window_id)?;
        let is_box = drag.box_window == Some(mux_window_id)
            || (window.count_tabs() == 1
                && window.get_tab_at_idx(0).map(|t| t.tab_id()) == Some(drag.tab_id));
        is_box.then_some((drag.box_size, drag.grab))
    }

    /// Grow the box into a full window, where it was dropped.
    pub fn grow_tab_box(&mut self) {
        let Some(tab_box) = self.tab_box.as_mut() else {
            return;
        };
        if tab_box.growing {
            return;
        }
        // Dropped on a tab bar: its tab is gone and so is this window.
        let has_tab = Mux::get()
            .get_window(self.mux_window_id)
            .map(|window| !window.is_empty())
            .unwrap_or(false);
        if !has_tab {
            return;
        }
        tab_box.growing = true;
        let full = (tab_box.full.pixel_width, tab_box.full.pixel_height);
        self.animate_size(full, GROW, |tw| tw.finish_tab_box());
    }

    /// Resize this window to `to` over `duration`, easing out, then call
    /// `then`. The box never resizes its terminal, so only the window moves.
    fn animate_size(
        &self,
        to: (usize, usize),
        duration: Duration,
        then: impl FnOnce(&mut super::TermWindow) + Send + Sync + 'static,
    ) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let from = (
            self.dimensions.pixel_width as f32,
            self.dimensions.pixel_height as f32,
        );
        let to = (to.0 as f32, to.1 as f32);
        promise::spawn::spawn(async move {
            let start = Instant::now();
            loop {
                let t = (start.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.0);
                // Ease out: quick at first, settling into place.
                let eased = 1.0 - (1.0 - t).powi(3);
                let width = (from.0 + (to.0 - from.0) * eased).round() as usize;
                let height = (from.1 + (to.1 - from.1) * eased).round() as usize;
                window.notify(TermWindowNotif::SetInnerSize { width, height });
                if t >= 1.0 {
                    break;
                }
                smol::Timer::after(Duration::from_millis(8)).await;
            }
            window.notify(TermWindowNotif::Apply(Box::new(then)));
        })
        .detach();
    }

    /// Grown: from here on it is an ordinary window.
    fn finish_tab_box(&mut self) {
        let Some(tab_box) = self.tab_box.take() else {
            return;
        };
        let Some(window) = self.window.clone() else {
            return;
        };
        // Its terminal had this size all along, so this resizes nothing; it
        // lays the window out and sets its minimum size again.
        self.apply_dimensions(&tab_box.full, None, &window);
        window.invalidate();
    }

    /// Where in this window's tab bar a tab dropped at `point` would go.
    fn tab_drop_index(&self, point: Point) -> Option<usize> {
        let tabs: Vec<&UIItem> = self
            .ui_items
            .iter()
            .filter(|item| matches!(item.item_type, UIItemType::TabBar(TabBarItem::Tab { .. })))
            .collect();
        let first = tabs.first()?;
        let clearance = first.height as isize;
        if point.y < first.y as isize - clearance
            || point.y > (first.y + first.height) as isize + clearance
        {
            return None;
        }
        Some(
            tabs.iter()
                .filter(|item| ((item.x + item.width / 2) as isize) < point.x)
                .count(),
        )
    }

    pub(super) fn tab_drag_over(&mut self, point: Point) {
        let index = self.tab_drop_index(point);
        let unchanged = self.tab_drop_hover.map(|hover| hover.index) == index;
        if !unchanged {
            self.tab_drop_hover = index.map(|index| TabDropHover {
                index,
                since: self
                    .tab_drop_hover
                    .map(|hover| hover.since)
                    .unwrap_or_else(Instant::now),
            });
            self.invalidate_fancy_tab_bar();
            if let Some(window) = self.window.as_ref() {
                window.invalidate();
            }
        }
    }

    pub(super) fn tab_drag_left(&mut self) {
        if self.tab_drop_hover.take().is_some() {
            self.invalidate_fancy_tab_bar();
            if let Some(window) = self.window.as_ref() {
                window.invalidate();
            }
        }
    }

    /// The dragged tab was let go over this window: if over its tab bar, it
    /// joins it there. Anywhere else the box grows where it is.
    pub(super) fn tab_drag_dropped(&mut self, point: Point) {
        let index = self.tab_drop_index(point);
        self.tab_drag_left();
        let (Some(index), Some(drag)) = (index, current()) else {
            return;
        };
        let mux = Mux::get();
        let Some(tab) = mux.get_tab(drag.tab_id) else {
            return;
        };
        let Some(from) = mux.window_containing_tab(drag.tab_id) else {
            return;
        };
        if from == self.mux_window_id {
            return;
        }
        if let Some(mut window) = mux.get_window_mut(from) {
            window.remove_tab_id(drag.tab_id);
        }
        {
            let Some(mut window) = mux.get_window_mut(self.mux_window_id) else {
                return;
            };
            let index = index.min(window.count_tabs());
            window.insert_tab_at_idx(index, &tab);
            window.remember_and_set_active_tab_idx(index);
        }
        tab.resize(self.terminal_size);
        // The box has nothing left: close it.
        mux.prune_dead_windows();
        if let Some(window) = self.window.as_ref() {
            window.focus();
            window.invalidate();
        }
    }

    /// The drag is over, wherever it ended. Every window hears this.
    pub(super) fn tab_drag_ended(&mut self) {
        self.tab_drag_left();
        if let Some(drag) = end() {
            if let Some(box_window) = drag.box_window {
                if box_window != self.mux_window_id {
                    if let Some(gui) = front_end().gui_window_for_mux_window(box_window) {
                        gui.window
                            .notify(TermWindowNotif::Apply(Box::new(|tw| tw.grow_tab_box())));
                    }
                }
            }
        }
        self.grow_tab_box();
    }

    /// How far the tabs from `index` on move right to make room for the
    /// dragged tab, easing open.
    pub(super) fn tab_drop_gap(&self) -> Option<(usize, f32)> {
        let hover = self.tab_drop_hover?;
        let width = current()?.tab_width;
        let t = (hover.since.elapsed().as_secs_f32() / GAP_OPEN.as_secs_f32()).min(1.0);
        if t < 1.0 {
            self.update_next_frame_time(Some(Instant::now() + Duration::from_millis(8)));
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        Some((hover.index, width * eased))
    }
}
