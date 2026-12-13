// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The retention owner proposes releases. Replicas fold admitted releases,
//! never recomputing them from local clocks.
use super::*;
const DAY: u64 = 86_400_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Interval {
    Every,
    Hour,
    Day,
    Week,
    Month,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Thinning {
    /// Inclusive lower bound in milliseconds since capture, then sampling interval.
    pub bands: Vec<(u64, Interval)>,
}

impl Thinning {
    /// Age bands use elapsed milliseconds. Representatives use UTC calendar
    /// boundaries, including ISO Monday weeks (1970-01-01 was Thursday).
    pub fn releases(&self, now: u64, active: &[Claim]) -> Result<BTreeSet<String>, String> {
        if active.iter().any(|c| {
            time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(c.at_ms) * 1_000_000)
                .is_err()
        }) {
            return Err("invalid retention date".into());
        }
        self.redundant(
            now,
            active,
            |interval, at| match interval {
                Interval::Every => at,
                Interval::Hour => at / (DAY / 24),
                Interval::Day => at / DAY,
                Interval::Week => (at / DAY + 3) / 7,
                Interval::Month => {
                    let date =
                        time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(at) * 1_000_000)
                            .expect("validated retention date");
                    date.year() as u64 * 12 + u64::from(u8::from(date.month()))
                },
            },
            |c| (c.at_ms, c.event.clone()),
        )
    }
}

impl Default for Thinning {
    fn default() -> Self {
        use Interval::*;
        Self {
            bands: vec![
                (0, Every),
                (DAY, Hour),
                (7 * DAY, Day),
                (30 * DAY, Week),
                (365 * DAY, Month),
            ],
        }
    }
}
impl Thinning {
    pub fn interval(&self, age: u64) -> Result<Interval, String> {
        if self.bands.first().map(|b| b.0) != Some(0)
            || self.bands.windows(2).any(|b| b[0].0 >= b[1].0)
        {
            return Err("invalid history age bands".into());
        }
        Ok(self
            .bands
            .iter()
            .rev()
            .find(|b| b.0 <= age)
            .ok_or("missing retention interval")?
            .1)
    }
    /// One domain, document and claimant at a time; stable owner-provided
    /// bucket and order keys. Returned values name specific retention events.
    fn redundant<K: Ord, T: Ord>(
        &self,
        now: u64,
        active: &[Claim],
        bucket: impl Fn(Interval, u64) -> K,
        order: impl Fn(&Claim) -> T,
    ) -> Result<BTreeSet<String>, String> {
        let Some(first) = active.first() else {
            return Ok(BTreeSet::new());
        };
        let mut candidates = BTreeSet::new();
        let mut representatives = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for c in active {
            if c.domain != first.domain
                || c.document != first.document
                || c.claimant != first.claimant
                || !seen.insert(c.event.clone())
            {
                return Err("mixed or duplicate claims".into());
            }
            if c.trigger == Trigger::Manual {
                continue;
            }
            let interval = self.interval(now.saturating_sub(c.at_ms))?;
            if interval == Interval::Every {
                continue;
            }
            let key = (interval, bucket(interval, c.at_ms));
            let rank = order(c);
            let prior = representatives
                .entry(key)
                .or_insert_with(|| (&c.event, order(c)));
            if prior.1 < rank {
                candidates.insert(prior.0.clone());
                *prior = (&c.event, rank);
            } else if prior.1 == rank && prior.0 != &c.event {
                return Err("history order is not total".into());
            } else if prior.0 != &c.event {
                candidates.insert(c.event.clone());
            }
        }
        if let Some(latest) = active.iter().max_by_key(|c| order(c)) {
            candidates.remove(&latest.event);
        }
        Ok(candidates)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    pub domain: String,
    pub document: Uuid,
    pub claimant: String,
    pub event: String,
    pub root: ManifestId,
    pub at_ms: u64,
    pub trigger: Trigger,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub event: String,
    pub claimant: String,
    pub retained: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct History {
    claims: BTreeMap<String, Claim>,
    releases: BTreeMap<String, Release>,
}
impl History {
    /// Called only for signed domain events after deterministic authorization.
    pub fn retain(&mut self, claim: Claim) -> Result<(), String> {
        if claim.event.is_empty()
            || claim.claimant.is_empty()
            || self
                .claims
                .get(&claim.event)
                .is_some_and(|old| old != &claim)
        {
            return Err("conflicting retention event".into());
        }
        self.claims.insert(claim.event.clone(), claim);
        Ok(())
    }
    pub fn release(&mut self, release: Release, authorized_claimant: &str) -> Result<(), String> {
        let c = self
            .claims
            .get(&release.retained)
            .ok_or("missing causal claim")?;
        if release.event.is_empty()
            || c.claimant != release.claimant
            || c.claimant != authorized_claimant
            || self
                .releases
                .get(&release.event)
                .is_some_and(|old| old != &release)
        {
            return Err("refused claim release".into());
        }
        self.releases.insert(release.event.clone(), release);
        Ok(())
    }
    pub fn active(&self) -> impl Iterator<Item = &Claim> {
        let removed: BTreeSet<_> = self.releases.values().map(|r| &r.retained).collect();
        self.claims
            .values()
            .filter(move |c| !removed.contains(&c.event))
    }
}
