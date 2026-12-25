//! The courier slots: a cap on couriers that run at once, a share for each session, an ordered wait
//! with a limit, and one slot kept for the update check (PD-69, PD-85, ADR 0050, SA 3.14).

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use spike_sys::now_ms;

/// Most requests of one session that wait or run (SA 4.9.1).
const SESSION_REQUESTS: usize = 8;
/// Most requests of all sessions that wait or run (SA 4.9.1).
const VAULT_REQUESTS: usize = 32;

/// One agent session.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SessionId(pub u32);

/// The candidate numbers of one run. Items (8) and (9) measure which of them to propose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Setting {
    agent_slots: usize,
    share: usize,
    waiting_limit_ms: u64,
}

impl Setting {
    /// `couriers` counts every courier that may run at once, the one for the update check included.
    ///
    /// Returns `None` unless the share is at least 1 and leaves another session at least one slot,
    /// so that no session can take every slot (PD-85), and the waiting limit is at least 1 ms.
    pub fn new(couriers: usize, share: usize, waiting_limit_ms: u64) -> Option<Self> {
        let agent_slots = couriers.checked_sub(1)?;
        ((1..agent_slots).contains(&share) && waiting_limit_ms > 0).then_some(Self {
            agent_slots,
            share,
            waiting_limit_ms,
        })
    }
}

/// Why a request gets no slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Busy {
    /// The session or the vault already has its most requests (`vault_busy`, SA 4.9.1).
    Requests,
    /// The request waited past the waiting limit (`courier_busy`, ADR 0050).
    Waited,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Ticket(u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Runs,
    WaitsUntil(u64),
    Expired,
}

struct Request {
    ticket: Ticket,
    session: SessionId,
    state: State,
}

/// The requests that wait or run, in order of arrival. Every scan is over at most
/// `VAULT_REQUESTS` entries.
struct Queue {
    setting: Setting,
    requests: Vec<Request>,
    next_ticket: u64,
    update_runs: bool,
}

impl Queue {
    fn new(setting: Setting) -> Self {
        Self {
            setting,
            requests: Vec::with_capacity(VAULT_REQUESTS),
            next_ticket: 0,
            update_runs: false,
        }
    }

    fn join(&mut self, session: SessionId, now_ms: u64) -> Result<Ticket, Busy> {
        let of_session = self.requests.iter().filter(|r| r.session == session);
        if self.requests.len() >= VAULT_REQUESTS || of_session.count() >= SESSION_REQUESTS {
            return Err(Busy::Requests);
        }
        let ticket = Ticket(self.next_ticket);
        self.next_ticket = self.next_ticket.wrapping_add(1);
        self.requests.push(Request {
            ticket,
            session,
            state: State::WaitsUntil(now_ms.saturating_add(self.setting.waiting_limit_ms)),
        });
        self.start_waiting(now_ms);
        Ok(ticket)
    }

    fn state(&mut self, ticket: Ticket, now_ms: u64) -> State {
        self.start_waiting(now_ms);
        self.requests
            .iter()
            .find(|r| r.ticket == ticket)
            .map_or(State::Expired, |r| r.state)
    }

    fn leave(&mut self, ticket: Ticket, now_ms: u64) {
        self.requests.retain(|r| r.ticket != ticket);
        self.start_waiting(now_ms);
    }

    /// Ends every wait that is past its limit, then gives each free slot to the oldest waiting
    /// request whose session is below its share.
    fn start_waiting(&mut self, now_ms: u64) {
        for request in &mut self.requests {
            if matches!(request.state, State::WaitsUntil(limit) if now_ms >= limit) {
                request.state = State::Expired;
            }
        }
        while self.running(|_| true) < self.setting.agent_slots {
            let next = self.requests.iter().position(|r| {
                matches!(r.state, State::WaitsUntil(_))
                    && self.running(|session| session == r.session) < self.setting.share
            });
            match next.and_then(|index| self.requests.get_mut(index)) {
                Some(request) => request.state = State::Runs,
                None => return,
            }
        }
    }

    fn running(&self, counts: impl Fn(SessionId) -> bool) -> usize {
        self.requests
            .iter()
            .filter(|r| r.state == State::Runs && counts(r.session))
            .count()
    }
}

/// The slots, shared by the threads of the spike core.
pub struct Slots {
    queue: Mutex<Queue>,
    changed: Condvar,
}

impl Slots {
    /// All slots start free.
    pub fn new(setting: Setting) -> Self {
        Self {
            queue: Mutex::new(Queue::new(setting)),
            changed: Condvar::new(),
        }
    }

    /// Waits for a slot for one request of `session`.
    ///
    /// # Errors
    ///
    /// [`Busy::Requests`] at once when the session or the vault has its most requests, and
    /// [`Busy::Waited`] when no slot came free within the waiting limit.
    pub fn take(&self, session: SessionId) -> Result<Slot<'_>, Busy> {
        let mut queue = self.lock();
        let ticket = queue.join(session, now_ms())?;
        // From here on the drop of `slot` takes the request out of the queue.
        let slot = Slot {
            slots: self,
            held: Held::Request(ticket),
        };
        loop {
            let now = now_ms();
            let left_ms = match queue.state(ticket, now) {
                State::Runs => return Ok(slot),
                State::Expired => {
                    drop(queue);
                    return Err(Busy::Waited);
                }
                State::WaitsUntil(limit) => limit.saturating_sub(now),
            };
            // The timeout only wakes this thread. `now_ms` alone decides that the wait is over.
            queue = self
                .changed
                .wait_timeout(queue, Duration::from_millis(left_ms))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Takes the slot that is kept for the update check, whatever the agents' requests do.
    /// Returns `None` while another update check runs.
    pub fn take_update(&self) -> Option<Slot<'_>> {
        let mut queue = self.lock();
        if queue.update_runs {
            return None;
        }
        queue.update_runs = true;
        Some(Slot {
            slots: self,
            held: Held::UpdateCheck,
        })
    }

    /// No code panics while it holds the lock, so a poisoned queue is still whole.
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

enum Held {
    Request(Ticket),
    UpdateCheck,
}

/// The right to run one courier. Its drop frees the slot.
pub struct Slot<'a> {
    slots: &'a Slots,
    held: Held,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut queue = self.slots.lock();
        match self.held {
            Held::Request(ticket) => queue.leave(ticket, now_ms()),
            Held::UpdateCheck => queue.update_runs = false,
        }
        drop(queue);
        self.slots.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::{Busy, Queue, SessionId, Setting, Slots, State, Ticket};

    const A: SessionId = SessionId(1);
    const B: SessionId = SessionId(2);
    const C: SessionId = SessionId(3);

    /// Four couriers: three for agents, at most two for one session, 1,000 ms of waiting.
    fn queue() -> Queue {
        Queue::new(Setting::new(4, 2, 1_000).unwrap())
    }

    fn join(queue: &mut Queue, session: SessionId, now_ms: u64) -> Ticket {
        queue.join(session, now_ms).unwrap()
    }

    #[test]
    fn a_setting_leaves_a_slot_to_other_sessions_and_some_time_to_wait() {
        for (couriers, share) in [(0, 0), (1, 0), (1, 1), (2, 1), (3, 0), (3, 2), (4, 3)] {
            assert_eq!(Setting::new(couriers, share, 1), None);
        }
        assert_eq!(Setting::new(4, 2, 0), None);
        assert!(Setting::new(3, 1, 1).is_some());
        assert!(Setting::new(4, 2, 1).is_some());
    }

    #[test]
    fn a_session_at_its_share_waits_while_another_one_starts() {
        let mut queue = queue();
        let first = join(&mut queue, A, 0);
        let second = join(&mut queue, A, 0);
        let third = join(&mut queue, A, 0);
        let other = join(&mut queue, B, 0);
        assert_eq!(queue.state(first, 0), State::Runs);
        assert_eq!(queue.state(second, 0), State::Runs);
        assert_eq!(queue.state(third, 0), State::WaitsUntil(1_000));
        assert_eq!(queue.state(other, 0), State::Runs);
    }

    #[test]
    fn a_free_slot_goes_to_the_oldest_request_whose_session_is_below_its_share() {
        let mut queue = queue();
        let first = join(&mut queue, A, 0);
        join(&mut queue, A, 0);
        let b = join(&mut queue, B, 0);
        let third_of_a = join(&mut queue, A, 1);
        let fourth_of_a = join(&mut queue, A, 2);
        let c = join(&mut queue, C, 3);

        // A stays at its share, so the younger request of C starts.
        queue.leave(b, 10);
        assert_eq!(queue.state(c, 10), State::Runs);
        assert_eq!(queue.state(third_of_a, 10), State::WaitsUntil(1_001));

        // Within A the older request starts first.
        queue.leave(first, 20);
        assert_eq!(queue.state(third_of_a, 20), State::Runs);
        assert_eq!(queue.state(fourth_of_a, 20), State::WaitsUntil(1_002));
    }

    #[test]
    fn the_waiting_limit_ends_a_wait_and_an_expired_request_never_starts() {
        let mut queue = queue();
        let first = join(&mut queue, A, 0);
        join(&mut queue, A, 0);
        let old = join(&mut queue, A, 0);
        let young = join(&mut queue, A, 500);
        assert_eq!(queue.state(old, 999), State::WaitsUntil(1_000));
        assert_eq!(queue.state(old, 1_000), State::Expired);
        queue.leave(first, 1_001);
        assert_eq!(queue.state(old, 1_001), State::Expired);
        assert_eq!(queue.state(young, 1_001), State::Runs);
    }

    #[test]
    fn a_slot_that_comes_free_at_the_limit_is_too_late() {
        let mut queue = queue();
        let first = join(&mut queue, A, 0);
        join(&mut queue, A, 0);
        let waits = join(&mut queue, A, 0);
        queue.leave(first, 1_000);
        assert_eq!(queue.state(waits, 1_000), State::Expired);
    }

    #[test]
    fn a_waiting_request_counts_toward_the_request_caps() {
        let mut one_session = queue();
        let first = join(&mut one_session, A, 0);
        for _ in 1..8 {
            join(&mut one_session, A, 0);
        }
        assert_eq!(one_session.join(A, 0), Err(Busy::Requests));
        assert!(one_session.join(B, 0).is_ok());
        one_session.leave(first, 0);
        assert!(one_session.join(A, 0).is_ok());

        let mut vault = queue();
        for number in 0..32 {
            join(&mut vault, SessionId(number), 0);
        }
        assert_eq!(vault.join(SessionId(99), 0), Err(Busy::Requests));
    }

    #[test]
    fn the_update_check_has_its_own_slot_under_a_full_cap() {
        let slots = Slots::new(Setting::new(4, 2, 10).unwrap());
        let running = [slots.take(A), slots.take(A), slots.take(B)].map(Result::unwrap);
        assert_eq!(slots.take(C).err(), Some(Busy::Waited));
        let update = slots.take_update().unwrap();
        assert!(slots.take_update().is_none());
        // The kept slot is never given to an agent, in use or free.
        drop(update);
        assert_eq!(slots.take(C).err(), Some(Busy::Waited));
        assert!(slots.take_update().is_some());
        drop(running);
        assert!(slots.take(C).is_ok());
    }

    #[test]
    fn a_dropped_slot_wakes_the_request_that_waits() {
        let slots = Slots::new(Setting::new(3, 1, 60_000).unwrap());
        let first = slots.take(A).unwrap();
        std::thread::scope(|scope| {
            let waits = scope.spawn(|| slots.take(A).map(drop));
            while slots.lock().requests.len() < 2 {
                std::thread::yield_now();
            }
            drop(first);
            assert_eq!(waits.join().unwrap(), Ok(()));
        });
    }

    #[test]
    fn a_request_that_waited_too_long_leaves_the_queue() {
        let slots = Slots::new(Setting::new(3, 1, 10).unwrap());
        let first = slots.take(A).unwrap();
        assert_eq!(slots.take(A).err(), Some(Busy::Waited));
        assert_eq!(slots.lock().requests.len(), 1);
        drop(first);
        assert_eq!(slots.lock().requests.len(), 0);
    }
}
