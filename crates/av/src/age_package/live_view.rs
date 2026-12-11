use std::collections::BTreeMap;

use ace_core::source::age_package::{
    AgePackageDescription, AgeWidgetRef, AgeWidgetRefs, ImageSurfaceEventPayload,
};

use super::{
    execute_bound_widget, widget_component, widget_view_fn_name_at, AgePackageCompilation,
    CalleeRef, ComponentFieldValue, ExecLimits, MirInstr, MirModule, Value,
};

#[derive(Clone, Debug, PartialEq)]
pub enum WidgetViewItem {
    Text(String),
    Element(WidgetElement),
    Timer(WidgetTimer),
}

#[derive(Clone, Debug, PartialEq)]
pub struct WidgetTimer {
    pub message: String,
    pub every_ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WidgetElement {
    pub tag: String,
    pub site: usize,
    pub loop_key: Option<String>,
    pub projected_slot: bool,
    pub label: Option<String>,
    pub properties: Vec<(String, String)>,
    /// PLAN-110：`input (value: .field)` 绑定的模型字段。
    pub value_field: Option<String>,
    pub events: Vec<WidgetEvent>,
    pub children: Vec<WidgetViewItem>,
}

impl WidgetElement {
    pub fn identity_key(&self) -> Option<&str> {
        self.loop_key.as_deref().or_else(|| {
            self.properties.iter().rev()
                .find_map(|(name, value)| (name == "key").then_some(value.as_str()))
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WidgetEvent {
    pub key: String,
    pub message: String,
    pub args: Vec<ComponentFieldValue>,
    /// A payload evaluated from the checked view's model or loop scope.
    pub captures_view: bool,
    pub input_text: Option<usize>,
    pub image_surface_payload: Option<ImageSurfaceEventPayload>,
}

// A widget value is invoked through one entry. Sibling projections can carry
// independent copies of large authored models and need not be packaged again
// for this invocation. Retain initializer roots and closure constructor targets
// alongside normal callees. The resulting module still goes through admission.
pub(super) fn retain_entry_closure(mir: &mut MirModule) -> Result<(), String> {
    retain_closures(mir, &[])
}

pub(super) fn retain_closures(mir: &mut MirModule, entries: &[u32]) -> Result<(), String> {
    let mut retained = vec![false; mir.funcs.len()];
    let mut pending = mir.init.clone();
    pending.push(mir.entry);
    pending.extend_from_slice(entries);
    while let Some(index) = pending.pop() {
        let selected = retained
            .get_mut(index as usize)
            .ok_or_else(|| invalid("widget function index out of bounds"))?;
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
            .ok_or_else(|| invalid("widget function target is outside its entry closure"))?;
        Ok::<(), String>(())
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

#[cfg(test)]
#[test]
fn entry_closure_retains_initializers_and_remaps_closure_bodies() {
    use ace_av_core::mir::{MirBlock, MirFunction, OwnerScope, Terminator};

    let owner = OwnerScope {
        schema: "mir".into(),
        module: "widget".into(),
    };
    let function = |name: &str, instrs| MirFunction {
        owner: owner.clone(),
        name: name.into(),
        sig: 0,
        slots: Vec::new(),
        blocks: vec![MirBlock {
            instrs,
            term: Terminator::Return { value: 0 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: Vec::new(),
        env: None,
    };
    let call = |target| MirInstr::Call {
        callee: CalleeRef::Func(target),
        dst: 0,
        args: Vec::new(),
    };
    let mut mir = MirModule::new(owner.clone());
    mir.funcs = vec![
        function("discard", vec![]),
        function("first", vec![]),
        function("discard", vec![]),
        function("second", vec![call(1)]),
        function("closure", vec![]),
        function("discard", vec![]),
        function(
            "helper",
            vec![MirInstr::CreateClosure {
                dst: 0,
                callee: CalleeRef::Func(4),
                captures: Vec::new(),
            }],
        ),
        function("entry", vec![call(6)]),
    ];
    mir.entry = 7;
    mir.init = vec![3, 1];

    retain_entry_closure(&mut mir).unwrap();

    let names: Vec<_> = mir.funcs.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["first", "second", "closure", "helper", "entry"]);
    assert_eq!(mir.entry, 4);
    assert_eq!(mir.init, [1, 0]);
    assert!(matches!(
        mir.funcs[1].blocks[0].instrs[0],
        MirInstr::Call {
            callee: CalleeRef::Func(0),
            ..
        }
    ));
    assert!(matches!(
        mir.funcs[3].blocks[0].instrs[0],
        MirInstr::CreateClosure {
            callee: CalleeRef::Func(2),
            ..
        }
    ));
    assert!(matches!(
        mir.funcs[4].blocks[0].instrs[0],
        MirInstr::Call {
            callee: CalleeRef::Func(3),
            ..
        }
    ));
}

/// The wrapper elements retain the author's child sites. Consumers can use
/// those boundaries to route events through the same checked bindings.
pub(super) fn compose(
    compiled: &AgePackageCompilation,
    mir: &MirModule,
    instance: usize,
    limits: &ExecLimits,
    items: Vec<WidgetViewItem>,
) -> Result<Vec<WidgetViewItem>, String> {
    compose_with(&compiled.description, &compiled.widget_refs, items, |site, properties| {
        let (node, _) = widget_component(compiled, site)?;
        let name = widget_view_fn_name_at(node, instance);
        let symbol = compiled.symbol_of_in(&site.module, &name)
            .ok_or_else(|| invalid("missing checked child view"))?;
        let def_id = format!("d_{symbol}");
        let entry = mir.funcs.iter().position(|function| function.name == def_id)
            .ok_or_else(|| invalid("missing lowered child view"))?;
        let mut mir = mir.clone();
        mir.entry = entry as u32;
        decode_view(execute_bound_widget(compiled, site, instance, properties, limits, mir, &def_id)?)
    })
}

pub(super) fn compose_with<F>(
    description: &AgePackageDescription,
    widget_refs: &AgeWidgetRefs,
    mut items: Vec<WidgetViewItem>,
    child_view: F,
) -> Result<Vec<WidgetViewItem>, String>
where
    F: FnMut(&AgeWidgetRef, &[(String, String)]) -> Result<Vec<WidgetViewItem>, String>,
{
    let root = description
        .components
        .iter()
        .find(|component| component.module == description.entry)
        .ok_or_else(|| invalid("entry component is missing"))?;
    let owner = (root.module.clone(), root.name.clone());
    let mut view = Composition {
        widget_refs,
        child_view,
        active: vec![owner.clone()],
        scoped: BTreeMap::new(),
    };
    view.expand(&owner, &mut items, None)?;
    Ok(items)
}

struct Composition<'a, F> {
    widget_refs: &'a AgeWidgetRefs,
    child_view: F,
    active: Vec<(String, String)>,
    scoped: BTreeMap<ScopedSite, Vec<WidgetViewItem>>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ScopedSite {
    owner: (String, String),
    site: usize,
    properties: Vec<(String, String)>,
}

struct SuppliedSlot<'a> {
    owner: &'a (String, String),
    items: Vec<WidgetViewItem>,
    outer: Option<&'a SuppliedSlot<'a>>,
}

impl<F> Composition<'_, F>
where
    F: FnMut(&AgeWidgetRef, &[(String, String)]) -> Result<Vec<WidgetViewItem>, String>,
{
    fn expand(
        &mut self,
        owner: &(String, String),
        items: &mut [WidgetViewItem],
        supplied_slot: Option<&SuppliedSlot<'_>>,
    ) -> Result<(), String> {
        for item in items {
            let WidgetViewItem::Element(element) = item else {
                continue;
            };
            if let Some(slot) = supplied_slot.filter(|_| element.tag == "slot") {
                element.children = slot.items.clone();
                element.projected_slot = true;
                self.expand(slot.owner, &mut element.children, slot.outer)?;
                continue;
            }
            let site = self
                .widget_refs
                .get(owner)
                .into_iter()
                .flatten()
                .find(|site| site.span.start == element.site && site.authored_node == element.tag);
            let Some(site) = site else {
                self.expand(owner, &mut element.children, supplied_slot)?;
                continue;
            };
            let target = (site.module.clone(), site.node.clone());
            if self.active.contains(&target) {
                return Err(invalid("recursive widget composition"));
            }
            let key = ScopedSite {
                owner: owner.clone(),
                site: element.site,
                properties: element.properties.clone(),
            };
            if element.children.is_empty() {
                if let Some(items) = self.scoped.get(&key) {
                    element.children = items.clone();
                    continue;
                }
            }
            let mut items = (self.child_view)(site, &element.properties)?;
            let provided = SuppliedSlot {
                owner,
                items: std::mem::take(&mut element.children),
                outer: supplied_slot,
            };
            let slot = (!provided.items.is_empty()).then_some(&provided);
            self.active.push(target.clone());
            self.expand(&target, &mut items, slot)?;
            self.active.pop();
            if slot.is_none() {
                self.scoped.insert(key, items.clone());
            }
            element.children = items;
        }
        Ok(())
    }
}

pub(super) fn decode_view(result: Value) -> Result<Vec<WidgetViewItem>, String> {
    let Value::List(list) = result else {
        return Err(invalid("expected a list"));
    };
    let list = list.rc.borrow();
    let mut cells = list.elems.iter();
    let mut frames: Vec<WidgetElement> = Vec::new();
    let mut root = Vec::new();
    while let Some(cell) = cells.next() {
        let operation = text(cell)?;
        match operation {
            op if op.starts_with("\u{1f}E\u{1f}") => {
                let mut parts = op["\u{1f}E\u{1f}".len()..].splitn(2, '\u{1f}');
                let tag = parts.next().ok_or_else(|| invalid("missing element tag"))?.to_owned();
                let site = parts
                    .next()
                    .ok_or_else(|| invalid("missing element site"))?
                    .parse::<usize>()
                    .map_err(|_| invalid("invalid element site"))?;
                frames.push(WidgetElement {
                    tag,
                    site,
                    loop_key: None,
                    projected_slot: false,
                    label: None,
                    properties: Vec::new(),
                    value_field: None,
                    events: Vec::new(),
                    children: Vec::new(),
                });
            }
            op if op.starts_with("\u{1f}X\u{1f}") => {
                let tag = &op["\u{1f}X\u{1f}".len()..];
                let element = frames.pop().ok_or_else(|| invalid("unexpected end"))?;
                if element.tag != tag {
                    return Err(invalid("unbalanced elements"));
                }
                children(&mut root, &mut frames).push(WidgetViewItem::Element(element));
            }
            op if op.starts_with("\u{1f}P\u{1f}") => {
                let name = &op["\u{1f}P\u{1f}".len()..];
                let current = frames
                    .last_mut()
                    .ok_or_else(|| invalid("attribute without an element"))?;
                current
                    .properties
                    .push((name.to_owned(), next(&mut cells)?.to_owned()));
            }
            "element" => {
                let tag = next(&mut cells)?.to_owned();
                let site = number(next(&mut cells)?)?;
                frames.push(WidgetElement {
                    tag,
                    site,
                    loop_key: None,
                    projected_slot: false,
                    label: None,
                    properties: Vec::new(),
                    value_field: None,
                    events: Vec::new(),
                    children: Vec::new(),
                });
            }
            "end" => {
                let element = frames.pop().ok_or_else(|| invalid("unexpected end"))?;
                if element.tag != next(&mut cells)? {
                    return Err(invalid("unbalanced elements"));
                }
                children(&mut root, &mut frames).push(WidgetViewItem::Element(element));
            }
            "text" => {
                children(&mut root, &mut frames)
                    .push(WidgetViewItem::Text(next(&mut cells)?.to_owned()));
            }
            "timer" if frames.is_empty() => {
                let message = next(&mut cells)?.to_owned();
                let every_ms = next(&mut cells)?.parse::<u32>().ok()
                    .filter(|ms| (1..=i32::MAX as u32).contains(ms))
                    .ok_or_else(|| invalid("invalid timer interval"))?;
                root.push(WidgetViewItem::Timer(WidgetTimer { message, every_ms }));
            }
            "label" | "loop-key" | "property" | "value-field" | "event" | "view-event" | "image-surface-event" => {
                let current = frames
                    .last_mut()
                    .ok_or_else(|| invalid("attribute without an element"))?;
                match operation {
                    "label" => current.label = Some(next(&mut cells)?.to_owned()),
                    "loop-key" => current.loop_key = Some(next(&mut cells)?.to_owned()),
                    "value-field" => current.value_field = Some(next(&mut cells)?.to_owned()),
                    "property" => current
                        .properties
                        .push((next(&mut cells)?.to_owned(), next(&mut cells)?.to_owned())),
                    "event" | "view-event" => current.events.push(event(&current.tag, &mut cells, operation == "view-event")?),
                    "image-surface-event" => {
                        let key = next(&mut cells)?.to_owned();
                        let message = next(&mut cells)?.to_owned();
                        let payload = ImageSurfaceEventPayload::from_binding(&current.tag, &key)
                            .ok_or_else(|| invalid("invalid image surface event"))?;
                        current.events.push(WidgetEvent {
                            key,
                            message,
                            args: Vec::new(),
                            captures_view: false,
                            input_text: None,
                            image_surface_payload: Some(payload),
                        });
                    }
                    _ => unreachable!(),
                }
            }
            _ => return Err(invalid("unknown operation")),
        }
    }
    if !frames.is_empty() {
        return Err(invalid("missing element end"));
    }
    Ok(root)
}

fn children<'a>(
    root: &'a mut Vec<WidgetViewItem>,
    frames: &'a mut [WidgetElement],
) -> &'a mut Vec<WidgetViewItem> {
    frames
        .last_mut()
        .map_or(root, |element| &mut element.children)
}

fn event<'a>(tag: &str, cells: &mut impl Iterator<Item = &'a Value>, captures_view: bool) -> Result<WidgetEvent, String> {
    let key = next(cells)?.to_owned();
    let message = next(cells)?.to_owned();
    let count = number(next(cells)?)?;
    let mut args = Vec::new();
    let mut input_text = None;
    for _ in 0..count {
        let ty = next(cells)?;
        let value = next(cells)?;
        if ty == "input-text" {
            if input_text.replace(args.len()).is_some() || !value.is_empty()
                || !matches!(tag, "input" | "textarea") || key != "oninput"
            {
                return Err(invalid("invalid input event placeholder"));
            }
            args.push(ComponentFieldValue::Str(String::new()));
        } else if ty == "event-arg-0" {
            if value == "onseek" {
                args.push(ComponentFieldValue::F32(0.0));
            } else {
                args.push(ComponentFieldValue::Str(String::new()));
            }
        } else {
            args.push(scalar(ty, value)?);
        }
    }
    Ok(WidgetEvent { key, message, args, captures_view, input_text, image_surface_payload: None })
}

pub(super) fn payload<'a, 'b>(
    cells: &mut impl Iterator<Item = &'a Value>,
    types: impl Iterator<Item = &'b str>,
) -> Result<Vec<ComponentFieldValue>, String> {
    types.map(|ty| scalar(ty, next(cells)?)).collect()
}

pub(super) fn scalar(ty: &str, value: &str) -> Result<ComponentFieldValue, String> {
    Ok(match ty {
            "str" | "Str" => ComponentFieldValue::Str(value.to_owned()),
            "bool" => ComponentFieldValue::Bool(
                value
                    .parse()
                    .map_err(|_| invalid("invalid boolean payload"))?,
            ),
            "int" | "i32" => ComponentFieldValue::Int(
                value
                    .parse()
                    .map_err(|_| invalid("invalid integer payload"))?,
            ),
            "float" | "f32" => ComponentFieldValue::F32(
                value
                    .parse()
                    .map_err(|_| invalid("invalid float payload"))?,
            ),
            "double" | "f64" => ComponentFieldValue::F64(
                value
                    .parse()
                    .map_err(|_| invalid("invalid double payload"))?,
            ),
            _ => return Err(invalid("unknown payload type")),
    })
}

pub(super) fn text(cell: &Value) -> Result<&str, String> {
    let Value::Str(value) = cell else {
        return Err(invalid("expected text"));
    };
    std::str::from_utf8(value.bytes()).map_err(|_| invalid("invalid UTF-8"))
}

fn next<'a>(cells: &mut impl Iterator<Item = &'a Value>) -> Result<&'a str, String> {
    text(cells.next().ok_or_else(|| invalid("truncated output"))?)
}

fn number(value: &str) -> Result<usize, String> {
    value.parse().map_err(|_| invalid("invalid integer"))
}

fn invalid(why: &str) -> String {
    format!("source.age.widget-view-output: {why}")
}
