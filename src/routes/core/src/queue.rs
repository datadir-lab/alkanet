// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Messages that wait for an allowed route.

use crate::Mode;
use alloc::vec::Vec;

/// Messages in the order they were written, each with the protection it needs.
#[derive(Clone, Debug)]
pub struct Queue<T> {
    waiting: Vec<(T, Mode)>,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
        }
    }
}

impl<T> Queue<T> {
    /// Adds a message written under `mode`.
    pub fn push(&mut self, message: T, mode: Mode) {
        self.waiting.push((message, mode));
    }

    /// Raises the protection of all waiting messages. There is no way to lower it: the author has to
    /// withdraw a message and send it again.
    pub fn tighten(&mut self, mode: Mode) {
        for (_, needed) in &mut self.waiting {
            *needed = needed.stricter(mode);
        }
    }

    /// The next message, if one of the `routes` that work now may carry it, and the route to use.
    ///
    /// Later messages never overtake it. Among the allowed routes, it takes the one closest to what the
    /// author chose. The message stays until [`Queue::remove`].
    #[must_use]
    pub fn next_allowed(&self, routes: &[Mode]) -> Option<(&T, Mode)> {
        let (message, needed) = self.waiting.first()?;
        Some((message, needed.choose(routes)?))
    }

    /// The first message that is `ready`, if one of the `routes` may carry it. Messages that are not ready yet
    /// do not hold back later ones.
    #[must_use]
    pub fn next_ready(
        &self,
        routes: &[Mode],
        mut ready: impl FnMut(&T) -> bool,
    ) -> Option<(&T, Mode)> {
        let (message, needed) = self.waiting.iter().find(|(message, _)| ready(message))?;
        Some((message, needed.choose(routes)?))
    }

    /// Removes messages, for example because their author withdrew them.
    pub fn remove(&mut self, unwanted: impl Fn(&T) -> bool) {
        self.waiting.retain(|(message, _)| !unwanted(message));
    }

    /// The waiting messages and the protection they need.
    pub fn iter(&self) -> impl Iterator<Item = &(T, Mode)> {
        self.waiting.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::Queue;
    use crate::Mode::{Fast, Private};
    use alloc::vec::Vec;

    fn queue(messages: &[(u8, crate::Mode)]) -> Queue<u8> {
        let mut queue = Queue::default();
        for (message, mode) in messages {
            queue.push(*message, *mode);
        }
        queue
    }

    #[test]
    fn a_message_waits_when_no_allowed_route_works() {
        let mut queue = queue(&[(1, Private), (2, Fast)]);
        assert_eq!(queue.next_allowed(&[]), None);
        assert_eq!(
            queue.next_allowed(&[Fast]),
            None,
            "and nothing overtakes it"
        );
        assert_eq!(queue.next_allowed(&[Fast, Private]), Some((&1, Private)));
        queue.remove(|message| *message == 1);
        assert_eq!(queue.next_allowed(&[Private, Fast]), Some((&2, Fast)));
    }

    #[test]
    fn a_waiting_message_keeps_its_protection() {
        let mut queue = queue(&[(1, Private)]);
        queue.tighten(Fast);
        queue.push(2, Fast);
        assert_eq!(queue.next_allowed(&[Fast]), None);
        assert_eq!(
            queue.iter().collect::<Vec<_>>(),
            [&(1, Private), &(2, Fast)]
        );
    }

    #[test]
    fn a_stricter_mode_applies_to_waiting_messages() {
        let mut queue = queue(&[(1, Fast)]);
        queue.tighten(Private);
        assert_eq!(queue.next_allowed(&[Fast]), None);
        assert_eq!(queue.next_allowed(&[Private]), Some((&1, Private)));
    }

    #[test]
    fn a_withdrawn_message_is_not_sent() {
        let mut queue = queue(&[(1, Fast), (2, Fast)]);
        queue.remove(|message| *message == 1);
        assert_eq!(queue.next_allowed(&[Fast]), Some((&2, Fast)));
    }

    /// A message that is not ready yet, such as an update that waits by chance, does not hold back later ones.
    #[test]
    fn a_message_that_is_not_ready_does_not_hold_back_later_ones() {
        let queue = queue(&[(1, Fast), (2, Fast), (3, Fast)]);
        let ready = |message: &u8| *message != 1;
        assert_eq!(queue.next_ready(&[Fast], ready), Some((&2, Fast)));
        assert_eq!(queue.next_ready(&[Fast], |_: &u8| false), None);
    }

    #[test]
    fn when_all_are_ready_the_order_stays() {
        let mut queue = queue(&[(1, Fast), (2, Fast)]);
        assert_eq!(queue.next_ready(&[Fast], |_: &u8| true), Some((&1, Fast)));
        queue.remove(|message| *message == 1);
        assert_eq!(queue.next_ready(&[Fast], |_: &u8| true), Some((&2, Fast)));
    }

    #[test]
    fn a_ready_message_still_waits_for_an_allowed_route() {
        let queue = queue(&[(1, Private), (2, Fast)]);
        assert_eq!(
            queue.next_ready(&[Fast], |_: &u8| true),
            None,
            "nothing overtakes it"
        );
        assert_eq!(queue.next_ready(&[], |_: &u8| true), None);
        assert_eq!(
            queue.next_ready(&[Private], |_: &u8| true),
            Some((&1, Private))
        );
    }
}
