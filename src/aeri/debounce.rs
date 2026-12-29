//! Debounce and stale-result cancellation.
//!
//! Two jobs: decide when a fast typist's query is "settled" enough to search,
//! and make sure an older search's results can never overwrite a newer one.
//!
//! Pure and deterministic: the caller supplies `now` in milliseconds, so the
//! tests don't sleep.

/// A debouncer: the query is settled `delay_ms` after the last edit.
#[derive(Clone, Copy, Debug)]
pub struct Debouncer {
    delay_ms: u64,
    /// `None` until the first edit, so time 0 is a valid edit time.
    last_edit_ms: Option<u64>,
    /// The edit the caller was last told to fire for; avoids firing twice.
    last_fire_for: Option<u64>,
}

impl Debouncer {
    pub fn new(delay_ms: u64) -> Self {
        Self { delay_ms, last_edit_ms: None, last_fire_for: None }
    }

    /// Record an edit at `now_ms`.
    pub fn edit(&mut self, now_ms: u64) {
        self.last_edit_ms = Some(now_ms);
    }

    /// True when the query has been quiet for `delay_ms` and hasn't fired for
    /// this edit yet.
    pub fn should_fire(&mut self, now_ms: u64) -> bool {
        let Some(edit) = self.last_edit_ms else { return false };
        if now_ms < edit || now_ms - edit < self.delay_ms {
            return false;
        }
        if self.last_fire_for == Some(edit) {
            return false;
        }
        self.last_fire_for = Some(edit);
        true
    }

    /// Forget any pending edit (the bar was cleared or closed).
    pub fn reset(&mut self) {
        self.last_edit_ms = None;
        self.last_fire_for = None;
    }
}

/// A monotonic generation counter for a request/response pair. Each new request
/// bumps the generation; a response carries the generation it answers, and a
/// response whose generation is no longer current is stale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Generation(u64);

impl Generation {
    pub fn next(&mut self) -> Self {
        self.0 = self.0.wrapping_add(1);
        *self
    }
    pub fn get(&self) -> u64 {
        self.0
    }
}

/// Tracks the latest search generation and decides whether a result is current.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchGate {
    current: Generation,
    /// The generation the last issued search is answering.
    in_flight: Option<Generation>,
}

impl SearchGate {
    /// Start a new search: bumps the generation and returns the new token.
    pub fn begin(&mut self) -> Generation {
        let g = self.current.next();
        self.in_flight = Some(g);
        g
    }

    /// True when `g` is the newest search started.
    pub fn is_current(&self, g: Generation) -> bool {
        self.current == g
    }

    /// True when `g` is the newest and still unanswered.
    pub fn is_in_flight(&self, g: Generation) -> bool {
        self.in_flight == Some(g) && self.current == g
    }

    /// Mark `g` answered. An older generation is ignored.
    pub fn complete(&mut self, g: Generation) {
        if self.in_flight == Some(g) {
            self.in_flight = None;
        }
    }

    /// Cancel everything pending.
    pub fn cancel(&mut self) {
        self.in_flight = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounce_waits_for_quiet_and_fires_once() {
        let mut d = Debouncer::new(250);
        d.edit(0);
        assert!(!d.should_fire(100));
        assert!(!d.should_fire(249));
        assert!(d.should_fire(250));
        // Already fired for this edit.
        assert!(!d.should_fire(300));
        // A new edit needs a fresh quiet window.
        d.edit(400);
        assert!(!d.should_fire(400));
        assert!(d.should_fire(650));
    }

    #[test]
    fn debounce_reset_forgets_pending() {
        let mut d = Debouncer::new(100);
        d.edit(0);
        d.reset();
        assert!(!d.should_fire(10_000));
    }

    #[test]
    fn generations_increase_and_gate_rejects_stale() {
        let mut gate = SearchGate::default();
        let a = gate.begin();
        assert!(gate.is_current(a));
        let b = gate.begin();
        assert!(!gate.is_current(a), "the older search is stale");
        assert!(gate.is_current(b));
        assert!(gate.is_in_flight(b));
        // A late answer for the stale search must not clear the newer one.
        gate.complete(a);
        assert!(gate.is_in_flight(b));
        gate.complete(b);
        assert!(!gate.is_in_flight(b));
    }

    #[test]
    fn cancelling_drops_the_in_flight_search() {
        let mut gate = SearchGate::default();
        let a = gate.begin();
        gate.cancel();
        assert!(!gate.is_in_flight(a));
        let b = gate.begin();
        assert!(gate.is_in_flight(b));
    }
}
