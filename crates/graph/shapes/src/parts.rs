//! Checks a dataset part by part, on all cores. The parts come in a fixed order, so a check that ends early has the same
//! findings each time.

use rayon::prelude::*;

use crate::Watch;

/// The most parts between two looks at whether there is enough. Putting together what more of them find would keep a
/// caller who stops the check waiting.
const AT_ONCE: usize = 1 << 6;

/// Gives what a thread finds in each part to `take`, in the order of the parts, until that says that it is enough, or the
/// watch that it is over.
///
/// # Errors
///
/// The first error of a check, after what the parts before it have found.
pub fn in_order<P: Send + Sync, W, F: Send, E: Send>(
    parts: impl IntoIterator<Item = P>,
    watch: &Watch,
    worker: impl Fn() -> W + Send + Sync,
    check: impl Fn(&mut W, &P) -> Result<F, E> + Send + Sync,
    mut take: impl FnMut(F) -> bool,
) -> Result<(), E> {
    let mut parts = parts.into_iter();
    // The first ones show soon whether there is very much to find.
    let mut at_once = 1;
    loop {
        let some: Vec<_> = parts.by_ref().take(at_once).collect();
        if some.is_empty() {
            return Ok(());
        }
        let found: Vec<_> = some.par_iter().map_init(&worker, &check).collect();
        for found in found {
            if !take(found?) {
                return Ok(());
            }
        }
        if watch.look() {
            return Ok(());
        }
        at_once = (at_once * 2).min(AT_ONCE);
    }
}
