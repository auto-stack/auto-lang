//! Liveness of block snapshots, only for over-budget local static graphs.
//! No dataflow facts are discarded inside a cycle. A predecessor's final
//! output remains accessible up to and including its last consumer SCC.

use super::OwnState;
use std::ops::{Index, IndexMut};

pub(super) struct Regions {
    id: Vec<usize>,
    members: Vec<Vec<u32>>,
    retire: Vec<Vec<u32>>,
    peak: usize,
    current: usize,
}

impl Regions {
    pub fn new(rpo: &[u32], preds: &[Vec<u32>], succs: &[Vec<u32>]) -> Self {
        // Kosaraju's second pass. preds contains reachable edges only.
        // The original RPO supplies the first pass and the intra-SCC seed.
        let mut id = vec![usize::MAX; preds.len()];
        let mut stack = Vec::new();
        let mut count = 0;
        for &start in rpo {
            if id[start as usize] != usize::MAX {
                continue;
            }
            id[start as usize] = count;
            stack.push(start);
            while let Some(b) = stack.pop() {
                for &p in &preds[b as usize] {
                    if id[p as usize] == usize::MAX {
                        id[p as usize] = count;
                        stack.push(p);
                    }
                }
            }
            count += 1;
        }
        let mut members = vec![Vec::new(); count];
        let mut retire = vec![Vec::new(); count];
        for &b in rpo {
            let region = id[b as usize];
            members[region].push(b);
            let mut last = region;
            for &s in &succs[b as usize] {
                let next = id[s as usize];
                debug_assert!(region <= next && next < count);
                last = last.max(next);
            }
            retire[last].push(b);
        }
        let mut peak = 0;
        let mut live = 0;
        for region in 0..count {
            live += members[region].len();
            peak = peak.max(live);
            live -= retire[region].len();
        }
        debug_assert_eq!(live, 0);
        Self { id, members, retire, peak, current: 0 }
    }

    pub fn bound(&self, state_bytes: usize, shared: usize, slots: usize, edges: usize) -> usize {
        // Keep the verifier's six-copy allowance for every live block,
        // plus one extra unit for the entry and top prototypes. Charge the
        // work queues, CFG, region index, empty slots and both side maps too.
        let state = state_bytes.saturating_add(std::mem::size_of::<OwnState>() + 256);
        state.saturating_mul(6).saturating_mul(self.peak + 1)
            .saturating_add(shared)
            .saturating_add(slots.saturating_mul(32))
            .saturating_add(self.id.len().saturating_mul(512))
            .saturating_add(edges.saturating_mul(48))
    }

    pub fn current(&self) -> &[u32] {
        &self.members[self.current]
    }

    pub fn internal(&self, target: u32) -> bool {
        self.id[target as usize] == self.current
    }

    pub fn advance(&mut self, inputs: &mut States, outputs: &mut States) -> bool {
        for &b in &self.retire[self.current] {
            inputs.release(b as usize);
            outputs.release(b as usize);
        }
        self.current += 1;
        self.current < self.members.len()
    }
}

#[derive(Clone)]
pub(super) enum States {
    Full(Vec<OwnState>),
    Live(Vec<Option<Box<OwnState>>>),
}

impl States {
    pub fn seed(&mut self, block: usize, initial: OwnState) {
        if let Self::Live(slots) = self {
            debug_assert!(slots[block].is_none());
            slots[block] = Some(Box::new(initial));
        }
    }

    fn release(&mut self, block: usize) {
        if let Self::Live(slots) = self {
            debug_assert!(slots[block].is_some());
            slots[block] = None;
        }
    }
}

impl Index<usize> for States {
    type Output = OwnState;
    fn index(&self, b: usize) -> &OwnState {
        match self {
            Self::Full(states) => &states[b],
            Self::Live(slots) => slots[b].as_deref().expect("live ownership predecessor"),
        }
    }
}

impl IndexMut<usize> for States {
    fn index_mut(&mut self, b: usize) -> &mut OwnState {
        match self {
            Self::Full(states) => &mut states[b],
            Self::Live(slots) => slots[b].as_deref_mut().expect("live ownership block"),
        }
    }
}
