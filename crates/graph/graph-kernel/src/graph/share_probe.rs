//! DROPPABLE probe (edit-sharing lane, engine split D164): what cloning and
//! dropping each store costs, the walk between two untouched clones, and
//! `to_snapshot_at`. Never for main.
use super::Graph;
use std::hint::black_box;
use std::time::Instant;

fn med(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn time<T: Clone>(rows: &mut Vec<(String, f64, f64)>, name: &str, value: &T) {
    let (mut c, mut d) = (vec![], vec![]);
    for _ in 0..7 {
        let t = Instant::now();
        let copy = black_box(value.clone());
        c.push(t.elapsed().as_secs_f64() * 1e3);
        let t = Instant::now();
        drop(copy);
        d.push(t.elapsed().as_secs_f64() * 1e3);
    }
    rows.push((name.to_string(), med(c), med(d)));
}

impl Graph {
    #[doc(hidden)]
    pub fn share_probe(&self) -> Vec<(String, f64, f64)> {
        let mut rows = Vec::new();
        time(&mut rows, "whole_graph", self);
        time(&mut rows, "inner", &self.inner);
        time(&mut rows, "resources", &self.resources);
        time(&mut rows, "resources.facets", self.resources.facets());
        time(&mut rows, "facets", &self.facets);
        time(&mut rows, "url_to_nodes", &self.url_to_nodes);
        time(&mut rows, "shown_resources", &self.shown_resources);
        time(&mut rows, "resource_surfaces", &self.resource_surfaces);
        time(&mut rows, "surface_node_lifetimes", &self.surface_node_lifetimes);
        time(&mut rows, "handle_index", &self.handle_index);
        time(&mut rows, "fields+couplings", &(self.fields.clone(), self.couplings.clone()));
        time(&mut rows, "pending_link_state", &self.pending_link_state);
        let copy = self.clone();
        let mut w = vec![];
        for _ in 0..7 {
            let t = Instant::now();
            let u = black_box(self.unshared_state(&copy));
            w.push(t.elapsed().as_secs_f64() * 1e3);
            drop(u);
        }
        rows.push(("walk_untouched".into(), med(w), 0.0));
        let mut f = vec![];
        for _ in 0..7 {
            let t = Instant::now();
            black_box(self.facets.unshared_nodes(&copy.facets));
            f.push(t.elapsed().as_secs_f64() * 1e3);
        }
        rows.push(("walk_facets_only".into(), med(f), 0.0));
        let mut s = vec![];
        for _ in 0..3 {
            let t = Instant::now();
            black_box(self.to_snapshot_at(0));
            s.push(t.elapsed().as_secs_f64() * 1e3);
        }
        rows.push(("to_snapshot_at".into(), med(s), 0.0));
        rows
    }
}

/// Median ms of `reps` runs of `f`.
fn ms(reps: usize, mut f: impl FnMut()) -> f64 {
    med((0..reps)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect())
}

impl Graph {
    /// DROPPABLE: the read paths' parts, to find what the persistent maps slow.
    #[doc(hidden)]
    pub fn read_probe(&self) -> Vec<(String, f64)> {
        let reps = 3;
        let mut rows = Vec::new();
        rows.push(("to_snapshot_at".into(), ms(reps, || drop(black_box(self.to_snapshot_at(0))))));
        rows.push(("snap_resource_records".into(), ms(reps, || {
            let r: Vec<_> = self
                .resources
                .nodes()
                .filter_map(|(_, r)| self.resources.resource_record(r.id()))
                .collect();
            black_box(r);
        })));
        rows.push(("snap_nodes".into(), ms(reps, || {
            let r: Vec<_> = self.nodes().map(|(_, n)| super::snapshot::to::persisted_node(n)).collect();
            black_box(r);
        })));
        rows.push(("ser_facets".into(), ms(reps, || drop(black_box(serde_json::to_vec(&self.facets))))));
        rows.push(("ser_resource_facets".into(), ms(reps, || {
            drop(black_box(serde_json::to_vec(self.resources.facets())))
        })));
        rows.push(("iter_facets".into(), ms(reps, || drop(black_box(self.facets.iter().count())))));
        rows.push(("lookup_facets_each_node".into(), ms(reps, || {
            let n = self.nodes().filter(|(_, n)| self.facets.facets_of(&n.id).is_some()).count();
            black_box(n);
        })));
        let snapshot = self.to_snapshot_at(0);
        let facets_json = serde_json::to_vec(&self.facets).unwrap();
        rows.push(("de_facets".into(), ms(reps, || {
            drop(black_box(serde_json::from_slice::<super::NodeFacetStore>(&facets_json).unwrap()))
        })));
        rows.push(("load_try_from_snapshot".into(), ms(reps, || {
            drop(black_box(Graph::try_from_snapshot(&snapshot).unwrap()))
        })));
        let mut loaded = Graph::try_from_snapshot(&snapshot).unwrap();
        rows.push(("load_install_facets".into(), ms(1, || {
            loaded.install_facets(self.facets.clone()).unwrap();
        })));
        rows.push(("handle_index_build".into(), ms(reps, || {
            loaded.clear_handle_index();
            loaded.validate_active_resource_assertion_handles().unwrap();
        })));
        rows.push(("drop_loaded".into(), ms(1, || drop(std::mem::take(&mut loaded)))));
        rows
    }
}
