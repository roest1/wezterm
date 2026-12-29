//! Which screen update to apply next, when some take longer to prepare.
//!
//! An update whose lines have images waits for the pixels to be fetched. One
//! without images is ready at once, and would overtake it: the late update then
//! puts lines back that are no longer there. Quitting a full screen program that
//! plays a video left its last lines behind that way, since the server had
//! nothing newer to send for them.
use std::collections::VecDeque;

/// Hands items out in the order their places were reserved, however long each
/// takes to become ready. They can still be prepared at the same time.
pub struct InOrder<T> {
    /// The place of the first entry in `waiting`
    first: u64,
    /// None is a place whose item is not ready yet
    waiting: VecDeque<Option<T>>,
}

impl<T> InOrder<T> {
    pub fn new() -> Self {
        Self {
            first: 0,
            waiting: VecDeque::new(),
        }
    }

    /// Take the next place. It must be filled: the items after it wait for it.
    pub fn reserve(&mut self) -> u64 {
        self.waiting.push_back(None);
        self.first + self.waiting.len() as u64 - 1
    }

    /// Put `item` in a place from `reserve`. Returns the items whose turn it now
    /// is, first to last; empty while an earlier place is still not filled.
    pub fn fill(&mut self, place: u64, item: T) -> Vec<T> {
        self.waiting[(place - self.first) as usize] = Some(item);
        let mut ready = vec![];
        while let Some(Some(_)) = self.waiting.front() {
            ready.extend(self.waiting.pop_front().flatten());
            self.first += 1;
        }
        ready
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn passes_on_what_is_ready_in_turn() {
        let mut updates = InOrder::new();
        let first = updates.reserve();
        assert_eq!(updates.fill(first, "a"), ["a"]);
        let second = updates.reserve();
        assert_eq!(updates.fill(second, "b"), ["b"]);
    }

    #[test]
    fn a_later_update_waits_for_an_earlier_one() {
        let mut updates = InOrder::new();
        let (video, quit, prompt) = (updates.reserve(), updates.reserve(), updates.reserve());
        assert!(updates.fill(quit, "quit").is_empty());
        assert_eq!(updates.fill(video, "video"), ["video", "quit"]);
        assert_eq!(updates.fill(prompt, "prompt"), ["prompt"]);
    }
}
