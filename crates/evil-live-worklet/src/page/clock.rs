//! The context's own time as the page's: the two run at one pace, but the page is told of the
//! context's late, by however long it was since the last block, and the context stands still while
//! it is suspended.

/// Later than a block is ever told of; the context stood still.
const STOOD_STILL_SECONDS: f64 = 0.25;

/// Both clocks as they were read at one moment, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub on_the_page: f64,
    pub in_the_context: f64,
    /// The context runs: suspended, it stands still at `in_the_context`.
    pub running: bool,
}

/// Where the context's time began on the page's clock, both in seconds: anew after every time it
/// stood still.
#[derive(Default)]
pub(super) struct Clock {
    began: Option<f64>,
    /// The context's time when it last stood still, and where its time began until then.
    before: Option<(f64, f64)>,
    stands_still: bool,
}

impl Clock {
    /// Compares the two as both are read, before anything heard of at that moment is placed. The
    /// earliest beginning seen is the least late one.
    pub fn compare(&mut self, now: Moment) {
        let seen = now.on_the_page - now.in_the_context;
        let Some(began) = self.began else {
            self.began = Some(seen);
            return;
        };
        if !now.running {
            if !std::mem::replace(&mut self.stands_still, true) {
                self.before = Some((now.in_the_context, began));
            }
            return;
        }
        if std::mem::take(&mut self.stands_still) {
            self.began = Some(seen);
        } else if seen < began + STOOD_STILL_SECONDS {
            self.began = Some(seen.min(began));
        } else {
            // It stood still and nobody looked: what sounded until now sounded before that, since
            // a held pad is let go as the context stops.
            self.before = Some((now.in_the_context, began));
            self.began = Some(seen);
        }
    }

    /// The page's time of this moment of the context's, by where its time began then.
    pub fn on_the_page(&self, context_seconds: f64) -> f64 {
        let began = match self.before {
            Some((until, began)) if context_seconds <= until => began,
            _ => self.began.unwrap_or_default(),
        };
        began + context_seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(on_the_page: f64, in_the_context: f64, running: bool) -> Moment {
        Moment {
            on_the_page,
            in_the_context,
            running,
        }
    }

    #[test]
    fn a_moment_is_placed_by_the_least_late_reading_and_anew_after_a_standstill() {
        let mut clock = Clock::default();
        for (page, context) in [(10.0, 0.0), (11.0, 1.015), (12.0, 1.99)] {
            clock.compare(read(page, context, true));
        }
        let placed = clock.on_the_page(3.0);
        assert!((placed - 12.985).abs() < 1e-9, "{placed}");
        clock.compare(read(20.0, 3.0, true));
        assert_eq!(clock.on_the_page(4.0), 21.0);
        let placed = clock.on_the_page(2.5);
        assert!((placed - 12.485).abs() < 1e-9, "{placed}");
    }

    #[test]
    fn a_standstill_that_was_seen_parts_the_two_beginnings_where_it_was() {
        let mut clock = Clock::default();
        clock.compare(read(10.0, 0.0, true));
        for page in [12.0, 13.0, 14.0] {
            clock.compare(read(page, 2.0, false));
        }
        clock.compare(read(15.5, 2.5, true));
        assert_eq!(clock.on_the_page(1.9), 11.9);
        assert_eq!(clock.on_the_page(2.1), 15.1);
    }
}
