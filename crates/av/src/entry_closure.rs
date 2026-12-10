use ace_av_core::mir::{CalleeRef, MirInstr, MirModule};

/// Retain initializers, the selected entry, and functions they can call or capture.
pub(crate) fn retain_closures(mir: &mut MirModule, entries: &[u32]) -> Result<(), &'static str> {
    let mut retained = vec![false; mir.funcs.len()];
    let mut pending = mir.init.clone();
    pending.push(mir.entry);
    pending.extend_from_slice(entries);
    while let Some(index) = pending.pop() {
        let selected = retained
            .get_mut(index as usize)
            .ok_or("function index out of bounds")?;
        if *selected {
            continue;
        }
        *selected = true;
        pending.extend(
            mir.funcs[index as usize]
                .blocks
                .iter()
                .flat_map(|block| &block.instrs)
                .filter_map(|instruction| match instruction {
                    MirInstr::Call {
                        callee: CalleeRef::Func(target),
                        ..
                    }
                    | MirInstr::CreateClosure {
                        callee: CalleeRef::Func(target),
                        ..
                    } => Some(*target),
                    _ => None,
                }),
        );
    }
    let mut next = 0;
    let mapping: Vec<_> = retained
        .iter()
        .map(|&keep| {
            keep.then(|| {
                let index = next;
                next += 1;
                index
            })
        })
        .collect();
    let mut retained = retained.into_iter();
    mir.funcs.retain(|_| {
        retained
            .next()
            .expect("mapping matches original function table")
    });
    let remap = |index: &mut u32| {
        *index = mapping
            .get(*index as usize)
            .copied()
            .flatten()
            .ok_or("function target is outside its entry closure")?;
        Ok::<(), &'static str>(())
    };
    remap(&mut mir.entry)?;
    for index in &mut mir.init {
        remap(index)?;
    }
    for instruction in mir
        .funcs
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instrs)
    {
        match instruction {
            MirInstr::Call {
                callee: CalleeRef::Func(target),
                ..
            }
            | MirInstr::CreateClosure {
                callee: CalleeRef::Func(target),
                ..
            } => remap(target)?,
            _ => {}
        }
    }
    Ok(())
}
