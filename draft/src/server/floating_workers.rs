//! Share a single concurrency budget across nested floating proof batches.

use super::super::cache_stats;
use super::{resume_solver, Result, ServerError, Solver};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread;

pub(super) struct Workers(AtomicUsize);

struct Lease<'a>(&'a AtomicUsize);

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Relaxed);
    }
}

impl Workers {
    pub(super) fn new() -> Self {
        let helpers = thread::available_parallelism().map_or(0, |n| n.get() - 1);
        Self(AtomicUsize::new(helpers))
    }

    fn lease(&self) -> Option<Lease<'_>> {
        self.0
            .fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1))
            .ok()?;
        Some(Lease(&self.0))
    }

    pub(super) fn map<T: Send>(
        &self,
        solver: &mut Solver,
        count: usize,
        operation: impl Fn(&mut Solver, usize) -> Result<T> + Sync,
    ) -> Result<Vec<T>> {
        let run = |solver: &mut Solver, index| {
            if solver.stopped() {
                resume_solver(solver)?;
            }
            operation(solver, index)
        };
        let leases: Vec<_> = (1..count)
            .map_while(|_| solver.fingerprint.as_ref().and_then(|_| self.lease()))
            .collect();
        if leases.is_empty() {
            return (0..count).map(|i| run(solver, i)).collect();
        }

        // Each lane starts with one task, then takes the next unclaimed task.
        let next = AtomicUsize::new(leases.len() + 1);
        let lane = |solver: &mut Solver, mut index: usize| {
            let mut rows = Vec::new();
            while index < count {
                let result = run(solver, index);
                let failed = result.is_err();
                rows.push((index, result));
                if failed {
                    break;
                }
                index = next.fetch_add(1, Relaxed);
            }
            rows
        };
        let version = solver.version.clone();
        let fingerprint = solver.fingerprint.clone();
        thread::scope(|scope| {
            let mut handles = Vec::new();
            for (i, lease) in leases.into_iter().enumerate() {
                let (version, fingerprint, lane) = (&version, &fingerprint, &lane);
                let worker = cache_stats::worker(move || {
                    let _lease = lease;
                    let mut sibling = Solver::spawn()?;
                    if sibling.version != *version || sibling.fingerprint != *fingerprint {
                        return Err(ServerError::new(
                            "ToolError",
                            "Z3 toolchain changed during verification",
                        ));
                    }
                    Ok(lane(&mut sibling, i + 1))
                });
                handles.push(thread::Builder::new().spawn_scoped(scope, worker)?);
            }
            let mut rows = lane(solver, 0);
            for handle in handles {
                let batch = handle.join().map_err(|_| {
                    ServerError::new("ToolError", "floating proof worker failed")
                })??;
                rows.extend(batch);
            }
            rows.sort_unstable_by_key(|r| r.0);
            rows.into_iter().map(|(_, result)| result).collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_leases_share_the_budget_and_return_it_on_drop() {
        let workers = Workers(AtomicUsize::new(2));
        let outer = workers.lease().unwrap();
        thread::scope(|scope| {
            scope.spawn(|| {
                let _inner = workers.lease().unwrap();
                assert!(workers.lease().is_none());
            });
        });
        assert_eq!(workers.0.load(Relaxed), 1);
        drop(outer);
        assert_eq!(workers.0.load(Relaxed), 2);
    }

    #[test]
    #[ignore = "requires Z3"]
    fn nested_batches_preserve_order_and_count_solver_checks() {
        use super::super::Outcome;

        let workers = Workers(AtomicUsize::new(1));
        let mut solver = Solver::spawn().unwrap();
        assert!(solver.fingerprint.is_some());
        let caller = thread::current().id();
        let stats = cache_stats::Scope::start();
        let rows = workers
            .map(&mut solver, 2, |solver, i| {
                assert_eq!(thread::current().id() == caller, i == 0);
                workers.map(solver, 3, |solver, j| {
                    let outcome = solver.check_floating("(assert false)", &[])?;
                    assert!(matches!(outcome, Outcome::Unsat(_)));
                    Ok(i * 3 + j)
                })
            })
            .unwrap();
        assert_eq!(rows, [[0, 1, 2], [3, 4, 5]]);
        let report = stats.report(&serde_json::Value::Null);
        assert_eq!(report["direct_z3_checks_started"], 6);
        assert_eq!(workers.0.load(Relaxed), 1);

        solver.fingerprint = None;
        let threads = workers
            .map(&mut solver, 3, |_, _| Ok(thread::current().id()))
            .unwrap();
        assert_eq!(threads, [caller; 3]);
    }
}
