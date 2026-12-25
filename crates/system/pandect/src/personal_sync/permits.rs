//! The permissions a persona's machines have given, as its personal graph records them
//! (machine joining D3 and D13).
use std::collections::{BTreeMap, BTreeSet};

use notochord::permits::{Key, Permit};
use stickleback::Reject;

use super::{PersonalGraphEvent, PersonalGraphRecord};

/// Every permission here, by the key it was given to. Each one's signatures check;
/// whether it still counts is for the asker, who holds the lists and a clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphPermits {
    texts: BTreeSet<Vec<u8>>,
    by_holder: BTreeMap<Key, Vec<Permit>>,
}

impl GraphPermits {
    pub(super) fn read(texts: BTreeSet<Vec<u8>>) -> Self {
        let mut by_holder = BTreeMap::<Key, Vec<Permit>>::new();
        for permit in texts.iter().filter_map(|text| Permit::from_bytes(text).ok()) {
            by_holder.entry(permit.holder()).or_default().push(permit);
        }
        Self { texts, by_holder }
    }

    pub fn held_by(&self, holder: &Key) -> &[Permit] {
        self.by_holder.get(holder).map_or(&[], Vec::as_slice)
    }

    /// Every permission that passed through `key`, for a removal to list.
    pub fn through<'a>(&'a self, key: &'a Key) -> impl Iterator<Item = &'a Permit> + 'a {
        let all = self.by_holder.values().flatten();
        all.filter(move |permit| permit.holders().any(|holder| holder == *key))
    }

    pub fn holds(&self, permit: &Permit) -> bool {
        self.texts.contains(&permit.to_bytes())
    }
}

pub(super) fn validate(permit: &[u8]) -> Result<(), Reject> {
    Permit::from_bytes(permit)
        .map(|_| ())
        .map_err(|fault| Reject::new("invalid-permit", fault.to_string()))
}

/// A permission makes its whole operation travel in the clear, so nothing else may
/// ride with it.
pub(super) fn alone(events: &[PersonalGraphEvent]) -> Result<(), Reject> {
    let gives = |event| matches!(event, &PersonalGraphEvent::GivePermit { .. });
    if events.iter().any(gives) && !events.iter().all(gives) {
        return Err(Reject::new(
            "permit-not-alone",
            "an operation that gives a permission carries nothing else",
        ));
    }
    Ok(())
}

pub(super) fn given(record: &PersonalGraphRecord) -> impl Iterator<Item = &[u8]> {
    record.events.iter().filter_map(|event| match event {
        PersonalGraphEvent::GivePermit { permit } => Some(permit.as_slice()),
        _ => None,
    })
}
