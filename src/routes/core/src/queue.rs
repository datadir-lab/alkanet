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

    /// Removes and returns the messages that one of the `routes` that work now may carry.
    pub fn take_allowed(&mut self, routes: &[Mode]) -> Vec<T> {
        let allowed =
            |(_, needed): &mut (T, Mode)| routes.iter().any(|route| route.satisfies(*needed));
        self.waiting
            .extract_if(.., allowed)
            .map(|(message, _)| message)
            .collect()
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
        let mut queue = queue(&[(1, Private), (2, Fast), (3, Private)]);
        assert_eq!(queue.take_allowed(&[]), []);
        assert_eq!(queue.take_allowed(&[Fast]), [2]);
        assert_eq!(queue.iter().count(), 2);
        assert_eq!(queue.take_allowed(&[Fast, Private]), [1, 3]);
    }

    #[test]
    fn a_waiting_message_keeps_its_protection() {
        let mut queue = queue(&[(1, Private)]);
        queue.tighten(Fast);
        queue.push(2, Fast);
        assert_eq!(queue.take_allowed(&[Fast]), [2]);
        assert_eq!(queue.iter().collect::<Vec<_>>(), [&(1, Private)]);
    }

    #[test]
    fn a_stricter_mode_applies_to_waiting_messages() {
        let mut queue = queue(&[(1, Fast)]);
        queue.tighten(Private);
        assert_eq!(queue.take_allowed(&[Fast]), []);
        assert_eq!(queue.take_allowed(&[Private]), [1]);
    }

    #[test]
    fn a_withdrawn_message_is_not_sent() {
        let mut queue = queue(&[(1, Fast), (2, Fast)]);
        queue.remove(|message| *message == 1);
        assert_eq!(queue.take_allowed(&[Fast]), [2]);
    }
}
