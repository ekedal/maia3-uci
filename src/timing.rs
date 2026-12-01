// Copyright (C) 2026 Jan Roger Ekedal
// SPDX-License-Identifier: AGPL-3.0-only
//! Optional move pacing, independent of neural inference and move sampling.

use rand::{rngs::StdRng, Rng};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Clock {
    remaining: Option<u64>,
    inc: u64,
    movetime: Option<u64>,
    pub(crate) infinite: bool,
}

impl Clock {
    pub(crate) fn parse(line: &str, white: bool) -> Self {
        let words: Vec<_> = line.split_whitespace().collect();
        let get = |key: &str| {
            words
                .iter()
                .position(|word| *word == key)
                .and_then(|index| words.get(index + 1))
                .and_then(|value| value.parse::<u64>().ok())
        };
        Self {
            remaining: get(if white { "wtime" } else { "btime" }),
            inc: get(if white { "winc" } else { "binc" }).unwrap_or(0),
            movetime: get("movetime"),
            infinite: words.contains(&"infinite"),
        }
    }

    // A local heuristic, not Maia's learned ponder prediction. This changes
    // when bestmove is emitted, never which move is selected.
    pub(crate) fn delay(
        &self,
        human: bool,
        policy: &[(usize, String, f64)],
        fullmove: u32,
        rng: &mut StdRng,
    ) -> Duration {
        if !human
            || policy.len() <= 1
            || self.remaining.is_some_and(|remaining| remaining <= 1500)
            || self.movetime.is_some_and(|movetime| movetime <= 100)
        {
            return Duration::ZERO;
        }

        let (mut first, mut second) = (0.0_f64, 0.0_f64);
        for &(_, _, probability) in policy {
            if probability > first {
                second = first;
                first = probability;
            } else if probability > second {
                second = probability;
            }
        }

        // Several plausible moves generally lead to a longer pause.
        let uncertainty = (0.7 * (1.0 - first) + 0.3 * (1.0 - (first - second))).clamp(0.0, 1.0);
        let time_scale = self.remaining.map_or(0.9, |remaining| {
            let effective = remaining.saturating_add(self.inc.min(10_000) * 20);
            ((effective as f64 / 600_000.0).sqrt()).clamp(0.16, 1.8)
        });
        let opening_factor = if fullmove <= 5 { 0.55 } else { 1.0 };
        let extra = if fullmove > 5 && rng.gen_bool(0.08) { 1.5 } else { 1.0 };
        let mut ms = ((650.0 + 4300.0 * uncertainty)
            * time_scale * opening_factor * rng.gen_range(0.55..1.6) * extra) as u64;

        if let Some(remaining) = self.remaining {
            // Increment is credited only after the move. Reserve clock time
            // for inference, scheduling and the host's own timekeeping.
            let budget = remaining / 35 + (self.inc / 2).min(remaining / 50);
            ms = ms.min(12_000).min(budget).min(remaining.saturating_sub(500));
        } else {
            ms = ms.min(5_500);
        }
        if let Some(movetime) = self.movetime {
            ms = ms.min(movetime.saturating_sub(100));
        }
        Duration::from_millis(ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn policy(a: f64, b: f64) -> Vec<(usize, String, f64)> {
        vec![(0, "a".into(), a), (1, "b".into(), b)]
    }

    fn delay(clock: &Clock, policy: &[(usize, String, f64)], fullmove: u32, seed: u64) -> u64 {
        clock.delay(true, policy, fullmove, &mut StdRng::seed_from_u64(seed)).as_millis() as u64
    }

    #[test]
    fn pace_varies_with_clock_and_policy() {
        let rapid = Clock::parse("go wtime 600000 btime 600000 winc 5000", true);
        let bullet = Clock::parse("go wtime 60000 btime 60000", true);
        let uncertain = policy(0.5, 0.5);
        let obvious = policy(0.99, 0.01);
        for seed in 1..100 {
            assert!(delay(&rapid, &uncertain, 12, seed) > delay(&bullet, &uncertain, 12, seed));
            assert!(delay(&rapid, &uncertain, 12, seed) > delay(&rapid, &obvious, 12, seed));
        }
    }

    #[test]
    fn uses_correct_side_clock() {
        let line = "go wtime 2000 btime 300000 winc 1000 binc 5000";
        let white = Clock::parse(line, true);
        let black = Clock::parse(line, false);
        assert_eq!(white.remaining, Some(2000));
        assert_eq!(white.inc, 1000);
        assert_eq!(black.remaining, Some(300000));
        assert_eq!(black.inc, 5000);
        assert!(Clock::parse("go infinite", true).infinite);
    }

    #[test]
    fn clock_and_movetime_are_hard_caps() {
        let p = policy(0.5, 0.5);
        for remaining in [0_u64, 100, 1000, 1500, 1501, 2000, 10_000, 60_000, 600_000, 3_600_000] {
            for inc in [0_u64, 2000, 5000, 600_000] {
                let clock = Clock { remaining: Some(remaining), inc, ..Clock::default() };
                for seed in 1..20 {
                    let ms = delay(&clock, &p, 20, seed);
                    assert!(ms <= remaining.saturating_sub(500));
                    assert!(ms <= remaining / 35 + (inc / 2).min(remaining / 50));
                    assert!(ms <= 12_000);
                    if remaining <= 1500 {
                        assert_eq!(ms, 0);
                    }
                }
            }
        }
        for movetime in [50_u64, 100, 500, 2000, 6000] {
            let clock = Clock { movetime: Some(movetime), ..Clock::default() };
            assert!(delay(&clock, &p, 20, 42) <= movetime.saturating_sub(100));
        }
        let mut rng = StdRng::seed_from_u64(42);
        assert_eq!(Clock::default().delay(false, &p, 12, &mut rng), Duration::ZERO);
        assert_eq!(Clock::default().delay(true, &p[..1], 12, &mut rng), Duration::ZERO);
    }
}
