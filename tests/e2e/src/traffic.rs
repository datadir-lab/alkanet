// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What people send to relays and get back, counted as it is sealed on the wire.

/// Requests and answers, with their bytes. Frames of the simulated network are not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub requests: u64,
    pub request_bytes: u64,
    pub answers: u64,
    pub answer_bytes: u64,
}

impl Traffic {
    pub fn count_request(&mut self, bytes: &[u8]) {
        self.requests += 1;
        self.request_bytes += length(bytes);
    }

    pub fn count_answer(&mut self, bytes: &[u8]) {
        self.answers += 1;
        self.answer_bytes += length(bytes);
    }
}

fn length(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::Traffic;

    #[test]
    fn counts_requests_and_answers_apart() {
        let mut traffic = Traffic::default();
        traffic.count_request(&[0; 10]);
        traffic.count_request(&[0; 5]);
        traffic.count_answer(&[0; 7]);
        let expected = Traffic {
            requests: 2,
            request_bytes: 15,
            answers: 1,
            answer_bytes: 7,
        };
        assert_eq!(traffic, expected);
    }
}
