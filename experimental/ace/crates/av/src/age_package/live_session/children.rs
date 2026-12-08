use std::collections::{BTreeMap, BTreeSet};

use ace_av_core::owned_text::StrArena;
use ace_av_core::program_snapshot::SavedGlobalCells;
use ace_core::source::age_package::{
    AgePackageCompilation, AgeWidgetProperty, AgeWidgetRuntimeWatch, ForwardLiteral,
    WIDGET_FOCUS_FIELD, WIDGET_OUTBOUND_FIELD,
};

use super::{
    add_cell_call, add_scalar_setter, field_value_to_arg, find_function, fresh_context_token, live_view,
    ComponentFieldValue, ExecLimits, MirGlobal, MirModule, Value, WidgetChildTimer, WidgetFocusRequest,
    WidgetNavigationRequest, WidgetSession, WidgetViewItem, AGE_PACKAGE_HIDDEN_PREFIX,
};
use super::watch::{self, Watch, Watched};

pub(super) struct ChildrenProgram {
    pub(super) root: usize,
    pub(super) root_model: u32,
    pub(super) root_watches: Vec<Watch>,
    pub(super) components: BTreeMap<usize, Child>,
    pub(super) sites: BTreeMap<(usize, usize), Site>,
    pub(super) scratch: Vec<u32>,
    pub(super) entries: Vec<u32>,
    pub(super) host_messages: BTreeSet<String>,
}

pub(super) struct Child {
    pub(super) initialize: Option<String>,
    pub(super) inputs: Vec<u32>,
    pub(super) model: Option<u32>,
    pub(super) name: String,
    pub(super) field_names: Vec<(String, String)>,
    pub(super) view: String,
    pub(super) handlers: BTreeMap<String, String>,
    pub(super) context_handler: Option<String>,
    /// PLAN-1135: handler the host reports the visible item range to.
    pub(super) viewport_handler: Option<String>,
    pub(super) watches: Vec<Watch>,
    pub(super) timers: Vec<Timer>,
    pub(super) forwards: BTreeMap<String, (String, Vec<ForwardLiteral>)>,
    pub(super) outbound: Option<Outbound>,
    pub(super) focus_field: Option<usize>,
    pub(super) navigation_field: Option<usize>,
    pub(super) store: Vec<StoreFields>,
}

pub(super) struct StoreFields {
    pub(super) from_root: Vec<(usize, usize)>,
    pub(super) to_root: Vec<(usize, usize)>,
}

pub(super) struct Timer {
    pub(super) message: String,
    pub(super) every_ms: u32,
    pub(super) condition: Option<String>,
}

pub(super) struct Site {
    pub(super) node: usize,
    pub(super) props: Vec<Property>,
    pub(super) channels: BTreeMap<String, String>,
}

pub(super) enum Property {
    Evaluated(String),
    Scoped {
        name: String,
        setter: String,
        ty: &'static str,
    },
}

pub(super) struct Outbound {
    pub(super) field: usize,
    pub(super) messages: BTreeMap<String, Vec<String>>,
}

/// PLAN-120：一个已挂载的受检子件实例。`position` 是它在包面视图里的渲染
/// 位置（与帧动作的 `instance` 路径同一坐标），`instance` 是挂载代号——
/// 同一位置重挂后代号变化，宿主据此丢弃旧的子件会话状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildInstance {
    pub position: Vec<usize>,
    pub instance: u64,
    pub component: String,
    pub node: usize,
    /// PLAN-1135: the instance's `"widget:viewport"` handler, when it declares one.
    pub viewport_handler: Option<String>,
}

type MountPath = Vec<(usize, SiteKey)>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum SiteKey {
    Index(usize),
    Authored(String),
}

#[derive(Clone)]
struct Mount {
    site: (usize, usize),
    parent: MountPath,
    inputs: SavedGlobalCells,
    model: Option<SavedGlobalCells>,
    observed_model: Option<SavedGlobalCells>,
    context_token: Option<String>,
    timer_mount: Option<u64>,
    instance: u64,
}

#[derive(Clone, Default)]
pub(super) struct Children {
    mounts: BTreeMap<MountPath, Mount>,
    positions: BTreeMap<Vec<usize>, MountPath>,
    observed_root: Option<SavedGlobalCells>,
    focus: Vec<(MountPath, String)>,
    pub(super) navigation: Vec<WidgetNavigationRequest>,
    pub(super) timers: Vec<WidgetChildTimer>,
    next_timer_mount: u64,
    next_instance: u64,
    /// PLAN-110：子→父转发进来的**根消息**（桥排空后用 checked dispatch 重放，
    /// 使带 HTTP 的根过渡走 worker，而不是在会话内同步执行）。
    root_forwards: Vec<(String, Vec<ComponentFieldValue>)>,
}

impl Children {
    pub(super) fn collect_root_effects(&mut self, session: &WidgetSession) -> Result<(), String> {
        self.collect_effects(
            session, &[], session.program.model_cell as u32, session.program.focus_field, session.program.navigation_field,
        )
    }

    pub(super) fn take_root_forwards(&mut self) -> Vec<(String, Vec<ComponentFieldValue>)> {
        std::mem::take(&mut self.root_forwards)
    }

    fn collect_effects(
        &mut self,
        session: &WidgetSession,
        path: &[(usize, SiteKey)],
        model: u32,
        focus_field: Option<usize>,
        navigation_field: Option<usize>,
    ) -> Result<(), String> {
        let focus = session.text_queue(model, focus_field, WIDGET_FOCUS_FIELD, "ace.desktop.widget-focus")?;
        let navigation = session.navigation_requests(model, navigation_field)?;
        self.focus.extend(focus.into_iter().map(|target| (path.to_vec(), target)));
        self.navigation.extend(navigation);
        Ok(())
    }

    pub(super) fn take_focus_requests(&mut self) -> Vec<WidgetFocusRequest> {
        std::mem::take(&mut self.focus).into_iter().filter_map(|(path, target)| {
            let component = if path.is_empty() {
                Vec::new()
            } else {
                self.positions.iter().find_map(|(position, candidate)| (candidate == &path).then(|| position.clone()))?
            };
            Some(WidgetFocusRequest { component, target })
        }).collect()
    }
}

impl ChildrenProgram {
    pub(super) fn prepare(
        compiled: &AgePackageCompilation,
        mir: &mut MirModule,
        root: usize,
        root_model: u32,
    ) -> Result<Self, String> {
        let mut no_lazy = None;
        Self::prepare_with(compiled, mir, root, root_model, None, &mut no_lazy)
    }

    pub(super) fn prepare_with(
        compiled: &AgePackageCompilation,
        mir: &mut MirModule,
        root: usize,
        root_model: u32,
        lazy_closure_hashes: Option<&BTreeMap<(usize, String), String>>,
        lazy_specs: &mut Option<&mut BTreeMap<String, super::lazy::LazyHandlerSpec>>,
    ) -> Result<Self, String> {
        let mut program = Self {
            root,
            root_model,
            root_watches: Vec::new(),
            components: BTreeMap::new(),
            sites: BTreeMap::new(),
            scratch: Vec::new(),
            entries: Vec::new(),
            host_messages: compiled.description.components[root]
                .members
                .iter()
                .filter(|row| {
                    let name = row.name.trim_matches('"');
                    row.role == "bind"
                        && (name.starts_with("file:") || name.starts_with("storage:") || name == "service:todo")
                })
                .filter_map(|row| row.text.clone())
                .collect(),
        };
        let resolve = |module: &str, name: &str, mir: &MirModule| {
            let symbol = compiled
                .symbol_of_in(module, name)
                .ok_or_else(|| format!("missing checked widget entry {module}::{name}"))?;
            find_function(mir, &format!("d_{symbol}"))
        };
        let root_runtime = compiled.widget_runtime.iter().find(|runtime| runtime.node == root)
            .ok_or("missing checked root runtime")?;
        let root_module = &compiled.description.components[root].module;
        let root_component = &compiled.description.components[root];
        program.root_watches = program.watches(
            mir, &root_runtime.watches, &[root_model], Some(root_model),
            |name, mir| resolve(root_module, name, mir),
        )?;
        for runtime in compiled
            .widget_runtime
            .iter()
            .filter(|runtime| runtime.node != root)
        {
            let component = &compiled.description.components[runtime.node];
            let view = resolve(&component.module, &runtime.view, mir)?;
            let params = mir
                .sig_of(mir.funcs[view as usize].sig)
                .ok_or("missing checked child view signature")?
                .params
                .clone();
            let value_count = params
                .len()
                .checked_sub(usize::from(runtime.initialize.is_some()))
                .ok_or("checked child view is missing its model parameter")?;
            let inputs = params[..value_count]
                .iter()
                .map(|&ty| program.add_scratch(mir, ty))
                .collect::<Vec<_>>();
            let mut call_inputs = inputs.clone();
            let (initialize, model) = if let Some(initializer) = &runtime.initialize {
                let target = resolve(&component.module, initializer, mir)?;
                let signature = mir
                    .sig_of(mir.funcs[target as usize].sig)
                    .ok_or("missing checked child initializer signature")?;
                let model = program.add_scratch(mir, signature.result);
                call_inputs.push(model);
                let initialize = program.adapter(mir, target, &inputs, Some(model))?;
                (Some(initialize), Some(model))
            } else {
                (None, None)
            };
            let view = program.adapter(mir, view, &call_inputs, None)?;
            let mut handlers = BTreeMap::new();
            for handler in &runtime.handlers {
                let target = resolve(&component.module, &handler.function, mir)?;
                let entry = program.adapter(mir, target, &call_inputs, model)?;
                handlers.insert(handler.message.clone(), entry);
            }
            if let Some(specs_out) = lazy_specs.as_mut() {
                if let Some(child_model) = model {
                    for lh in &runtime.lazy_handlers {
                        let entry_name = format!(
                            "d_{AGE_PACKAGE_HIDDEN_PREFIX}lazy_child_{}_handler_{}",
                            runtime.node, lh.message
                        );
                        handlers.insert(lh.message.clone(), entry_name.clone());
                        let closure_hash = lazy_closure_hashes
                            .and_then(|m| m.get(&(runtime.node, lh.message.clone())))
                            .cloned()
                            .unwrap_or_else(|| lh.message.clone());
                        specs_out.insert(
                            entry_name.clone(),
                            super::lazy::LazyHandlerSpec {
                                node: runtime.node,
                                component_module: component.module.clone(),
                                component_name: component.name.clone(),
                                message: lh.message.clone(),
                                entry_name,
                                input_cells: call_inputs.clone(),
                                model_cell: child_model,
                                closure_hash,
                            },
                        );
                    }
                }
            }
            let outbound = runtime.outbound.then(|| Outbound {
                field: component.fields.len(),
                messages: {
                    let mut messages: BTreeMap<String, Vec<String>> = component
                        .messages
                        .iter()
                        .filter(|message| !component.handler_msgs.contains(&message.name))
                        .map(|message| (message.name.clone(), message.payload.clone()))
                        .collect();
                    // PLAN-110：带载荷通道（`on_select: msg`）的出站 tape 用**通道
                    // 参数名**作消息名；解码所需的载荷类型取站点绑定里记录的父消息
                    // payload（`AgeWidgetProperty::Message`）。
                    for sites in compiled.widget_refs.values() {
                        for site in sites {
                            if site.module != component.module || site.node != component.name {
                                continue;
                            }
                            for property in &site.properties {
                                if let AgeWidgetProperty::Message { name, payload, .. } = property {
                                    messages.entry(name.clone()).or_insert_with(|| payload.clone());
                                }
                            }
                        }
                    }
                    messages
                },
            });
            let watches = program.watches(mir, &runtime.watches, &call_inputs, model,
                |name, mir| resolve(&component.module, name, mir))?;
            let mut timers = Vec::new();
            for timer in &runtime.timers {
                let condition = timer.condition.as_ref().map(|name| {
                    let target = resolve(&component.module, name, mir)?;
                    program.adapter(mir, target, &call_inputs, None)
                }).transpose()?;
                timers.push(Timer {
                    message: timer.message.clone(),
                    every_ms: timer.interval_ms,
                    condition,
                });
            }
            // Each Store the child binds is mirrored from the root's copy of the
            // same Store (matched by module and name), one field map per Store.
            let store = component.imported_stores.iter().map(|imported| {
                let root = root_component.imported_stores.iter().find(|root| {
                    root.module == imported.module && root.name == imported.name
                }).ok_or(
                    "ace.desktop.shared-store: the root must own the imported Store",
                )?;
                if root.fields != imported.fields || model.is_none()
                {
                    return Err("ace.desktop.shared-store: incompatible root and child Store bindings");
                }
                let from_root = root.fields.iter().map(|name| {
                    let source = root_component.fields.iter().position(|(field, _)| field == name);
                    let destination = component.fields.iter().position(|(field, _)| field == name);
                    source.zip(destination).ok_or("ace.desktop.shared-store: missing model field")
                }).collect::<Result<Vec<_>, _>>()?;
                let to_root = from_root.iter().map(|&(source, destination)| (destination, source)).collect();
                Ok(StoreFields { from_root, to_root })
            }).collect::<Result<Vec<_>, &str>>()?;
            program.components.insert(
                runtime.node,
                Child {
                    initialize,
                    inputs,
                    model,
                    name: component.name.clone(),
                    field_names: component.fields.clone(),
                    view,
                    handlers,
                    context_handler: runtime.context_handler.clone(),
                    viewport_handler: runtime.viewport_handler.clone(),
                    watches,
                    timers,
                    outbound,
                    focus_field: runtime.focus.then_some(component.fields.len() + usize::from(runtime.outbound)),
                    navigation_field: runtime.navigation.then_some(
                        component.fields.len() + usize::from(runtime.outbound) + usize::from(runtime.focus),
                    ),
                    forwards: component.handler_forwards.clone(),
                    store,
                },
            );
        }

        for runtime in &compiled.widget_runtime {
            let owner = runtime.node;
            let component = &compiled.description.components[owner];
            let key = (component.module.clone(), component.name.clone());
            for site in compiled.widget_refs.get(&key).into_iter().flatten() {
                let node = compiled
                    .description
                    .components
                    .iter()
                    .position(|node| node.module == site.module && node.name == site.node)
                    .ok_or("unknown checked child component")?;
                let child_inputs = program
                    .components
                    .get(&node)
                    .ok_or("ace.desktop.widget-view: recursive widget composition")?
                    .inputs
                    .clone();
                let owner_inputs = if owner == root {
                    vec![root_model]
                } else {
                    let current = &program.components[&owner];
                    current
                        .inputs
                        .iter()
                        .copied()
                        .chain(current.model)
                        .collect()
                };
                let mut props = Vec::new();
                let mut channels = site
                    .events
                    .iter()
                    .map(|event| (event.name.clone(), event.target.clone()))
                    .collect::<BTreeMap<_, _>>();
                for property in &site.properties {
                    match property {
                        AgeWidgetProperty::Message { name, target, .. } => {
                            channels.insert(name.clone(), target.clone());
                        }
                        AgeWidgetProperty::Value {
                            module,
                            evaluators,
                            authored_default,
                            runtime_evaluator,
                            ..
                        } => {
                            let cell = *child_inputs
                                .get(props.len())
                                .ok_or("extra checked child property")?;
                            let (name, inputs) = if let Some(evaluator) = runtime_evaluator {
                                (evaluator, owner_inputs.as_slice())
                            } else {
                                let name = evaluators
                                    .first()
                                    .ok_or("missing checked child property evaluator")?;
                                // An authored value on a stateless parent still
                                // reads that parent's checked input parameters.
                                let inputs = if *authored_default { &[][..] } else { owner_inputs.as_slice() };
                                (name, inputs)
                            };
                            let entry = resolve(module, name, mir)?;
                            if *authored_default && !inputs.is_empty() {
                                return Err(
                                    "checked default property unexpectedly uses parent state"
                                        .into(),
                                );
                            }
                            let signature = mir
                                .sig_of(mir.funcs[entry as usize].sig)
                                .ok_or("missing checked child property signature")?;
                            if signature.params.len() != inputs.len() {
                                return Err(format!(
                                    "ace.desktop.widget-runtime-inputs: missing inputs for {name}"
                                ));
                            }
                            props.push(Property::Evaluated(program.adapter(
                                mir,
                                entry,
                                inputs,
                                Some(cell),
                            )?));
                        }
                        AgeWidgetProperty::ScopedValue { name, .. } => {
                            let cell = *child_inputs
                                .get(props.len())
                                .ok_or("extra checked child property")?;
                            program.entries.push(mir.funcs.len() as u32);
                            let (setter, ty) = add_scalar_setter(mir, cell)?;
                            props.push(Property::Scoped {
                                name: name.clone(),
                                setter,
                                ty,
                            });
                        }
                    }
                }
                if props.len() != child_inputs.len() {
                    return Err("missing checked child properties".into());
                }
                program.sites.insert(
                    (owner, site.span.start),
                    Site {
                        node,
                        props,
                        channels,
                    },
                );
            }
        }
        Ok(program)
    }

    fn add_scratch(&mut self, mir: &mut MirModule, ty: u32) -> u32 {
        let cell = mir.globals.len() as u32;
        mir.globals.push(MirGlobal {
            name: format!("{AGE_PACKAGE_HIDDEN_PREFIX}widget_cell_{cell}"),
            ty,
            mutable: true,
        });
        self.scratch.push(cell);
        cell
    }

    fn adapter(
        &mut self,
        mir: &mut MirModule,
        target: u32,
        inputs: &[u32],
        output: Option<u32>,
    ) -> Result<String, String> {
        self.entries.push(mir.funcs.len() as u32);
        add_cell_call(mir, target, inputs, output)
    }

    fn watches(
        &mut self, mir: &mut MirModule, watches: &[AgeWidgetRuntimeWatch],
        inputs: &[u32], model: Option<u32>, resolve: impl Fn(&str, &MirModule) -> Result<u32, String>,
    ) -> Result<Vec<Watch>, String> {
        watches.iter().map(|watch| {
            let target = resolve(&watch.function, mir)?;
            let model = model.ok_or("checked watch requires a model")?;
            let entry = self.adapter(mir, target, inputs, Some(model))?;
            Ok(Watch::new(entry, watch))
        }).collect()
    }

    pub(super) fn entries(&self) -> &[u32] {
        &self.entries
    }

    /// PLAN-120：当前组合视图里已挂载的子件实例。按渲染位置排序，调用方
    /// （宿主）据此按实例驱动自己的会话状态（FileDialog 的 `fd_command`
    /// 邮箱就是每实例一份）。
    pub(super) fn instances(&self, children: &Children) -> Vec<ChildInstance> {
        let mut instances = children
            .positions
            .iter()
            .filter_map(|(position, path)| {
                let mount = children.mounts.get(path)?;
                let node = self.sites.get(&mount.site)?.node;
                let child = self.components.get(&node)?;
                Some(ChildInstance {
                    position: position.clone(),
                    instance: mount.instance,
                    component: child.name.clone(),
                    node,
                    viewport_handler: child.viewport_handler.clone(),
                })
            })
            .collect::<Vec<_>>();
        instances.sort_by(|left, right| left.position.cmp(&right.position));
        instances
    }

    /// PLAN-120：读一个已挂载子件 model 里的标量字段（宿主读回面）。
    pub(super) fn child_scalars(
        &self,
        children: &Children,
        position: &[usize],
    ) -> Result<Vec<(String, ComponentFieldValue)>, String> {
        let path = children.positions.get(position).ok_or_else(|| {
            "ace.desktop.widget-state: child instance is no longer mounted".to_string()
        })?;
        let mount = children.mounts.get(path).ok_or_else(|| {
            "ace.desktop.widget-state: child instance is no longer mounted".to_string()
        })?;
        let node = self
            .sites
            .get(&mount.site)
            .ok_or_else(|| "ace.desktop.widget-state: child site is unknown".to_string())?
            .node;
        let child = self
            .components
            .get(&node)
            .ok_or_else(|| "ace.desktop.widget-state: child component is unknown".to_string())?;
        let model = mount.model.as_ref().ok_or_else(|| {
            "ace.desktop.widget-state: child instance has no model".to_string()
        })?;
        let Some(Value::Record(record)) = model.value_at(0) else {
            return Err("ace.desktop.widget-state: child model is not a record".into());
        };
        let mut fields = Vec::new();
        for (index, (name, ty)) in child.field_names.iter().enumerate() {
            let Some(value) = record.fields.get(index) else {
                continue;
            };
            let value = match (ty.as_str(), value) {
                ("int" | "i32", Value::I32(value)) => ComponentFieldValue::Int(*value),
                ("bool", Value::Bool(value)) => ComponentFieldValue::Bool(*value),
                ("float" | "f32", Value::F32(value)) => ComponentFieldValue::F32(*value),
                ("str" | "Str", Value::Str(text)) => ComponentFieldValue::Str(
                    String::from_utf8(text.bytes().to_vec()).map_err(|error| {
                        format!("ace.desktop.widget-state: `{name}` is not UTF-8: {error}")
                    })?,
                ),
                _ => continue,
            };
            fields.push((name.clone(), value));
        }
        Ok(fields)
    }

    /// PLAN-120：写一个已挂载子件 model 里的标量字段（宿主回写面）。只接受
    /// 与声明同型的标量；写回后把该实例的模型快照换新，下一次组合视图即读到。
    pub(super) fn set_child_scalar(
        &self,
        session: &WidgetSession,
        children: &mut Children,
        position: &[usize],
        name: &str,
        value: ComponentFieldValue,
    ) -> Result<(), String> {
        let path = children
            .positions
            .get(position)
            .cloned()
            .ok_or_else(|| {
                "ace.desktop.widget-state: child instance is no longer mounted".to_string()
            })?;
        let (node, slot, saved) = {
            let mount = children.mounts.get(&path).ok_or_else(|| {
                "ace.desktop.widget-state: child instance is no longer mounted".to_string()
            })?;
            let node = self
                .sites
                .get(&mount.site)
                .ok_or_else(|| "ace.desktop.widget-state: child site is unknown".to_string())?
                .node;
            let slot = self
                .components
                .get(&node)
                .and_then(|child| child.model)
                .ok_or_else(|| {
                    "ace.desktop.widget-state: child instance has no model".to_string()
                })?;
            let saved = mount.model.clone().ok_or_else(|| {
                "ace.desktop.widget-state: child instance has no model".to_string()
            })?;
            (node, slot, saved)
        };
        let index = self
            .components
            .get(&node)
            .and_then(|child| child.field_names.iter().position(|(field, _)| field == name))
            .ok_or_else(|| format!("ace.desktop.widget-state: unknown child field {name:?}"))?;
        session.snapshot.install_saved_global_cells(&saved)?;
        let value = match value {
            ComponentFieldValue::Int(value) => Value::I32(value),
            ComponentFieldValue::Bool(value) => Value::Bool(value),
            ComponentFieldValue::F32(value) => Value::F32(value),
            ComponentFieldValue::F64(value) => Value::F64(value),
            ComponentFieldValue::Str(text) => Value::Str(StrArena::new().alloc(text.as_bytes())),
        };
        session
            .snapshot
            .set_record_field(&session.program.mir, slot, index, value)?;
        let next = session.snapshot.save_global_cells(&[slot])?;
        children
            .mounts
            .get_mut(&path)
            .ok_or_else(|| {
                "ace.desktop.widget-state: child instance is no longer mounted".to_string()
            })?
            .model = Some(next);
        Ok(())
    }

    pub(super) fn model_cells(&self) -> impl Iterator<Item = u32> + '_ {
        self.components.values().filter_map(|child| child.model)
    }

    /// PLAN-110：实例路径当前挂载的子模型单元。
    pub(super) fn model_at(&self, position: &[usize], children: &Children) -> Result<u32, String> {
        let path = children
            .positions
            .get(position)
            .ok_or("ace.desktop.widget-event-stale: child instance is no longer mounted")?;
        let site = &self.sites[&children.mounts.get(path).ok_or("missing checked child instance")?.site];
        self.components[&site.node]
            .model
            .ok_or_else(|| "ace.desktop.widget-input: the checked child owns no model".to_owned())
    }

    pub(super) fn compose(
        &self,
        session: &WidgetSession,
        previous: &Children,
        limits: &ExecLimits,
    ) -> Result<(Vec<WidgetViewItem>, Children), String> {
        let scratch = session.snapshot.save_global_cells(&self.scratch)?;
        let mut next = Children {
            focus: previous.focus.clone(),
            navigation: previous.navigation.clone(),
            next_timer_mount: previous.next_timer_mount,
            next_instance: previous.next_instance,
            // Pending root forwards outlive a compose: only the bridge drains them.
            root_forwards: previous.root_forwards.clone(),
            ..Children::default()
        };
        let observed_root = if self.root_watches.is_empty() {
            None
        } else {
            let model = session.snapshot.save_global_cells(&[self.root_model])?;
            let previous = previous.observed_root.as_ref().map(|model| Watched { inputs: None, model });
            watch::run(&self.root_watches, previous, Watched { inputs: None, model: &model }, |entry| {
                session.execute(entry, &[], limits)?;
                next.collect_root_effects(session)
            })?;
            Some(session.snapshot.save_global_cells(&[self.root_model])?)
        };
        next.observed_root = observed_root;
        let mut items = session.view(limits)?;
        let mut draw = Draw {
            program: self,
            session,
            previous,
            next,
            limits,
            active: BTreeSet::from([self.root]),
            path: Vec::new(),
            position: Vec::new(),
            remaining: limits.max_slot_bytes,
        };
        draw.items(self.root, &Vec::new(), &mut items, None)?;
        session.snapshot.install_saved_global_cells(&scratch)?;
        Ok((items, draw.next))
    }

    pub(super) fn dispatch(
        &self,
        session: &WidgetSession,
        position: &[usize],
        message: &str,
        payload: &[ComponentFieldValue],
        children: &mut Children,
        limits: &ExecLimits,
        input: Option<(&str, &str)>,
    ) -> Result<(), String> {
        let path = children
            .positions
            .get(position)
            .cloned()
            .ok_or("ace.desktop.widget-event-stale: child instance is no longer mounted")?;
        let scratch = session.snapshot.save_global_cells(&self.scratch)?;
        let mut remaining = 4096;
        self.deliver(
            session,
            &path,
            message,
            payload,
            children,
            limits,
            &mut remaining,
            input,
        )?;
        session.snapshot.install_saved_global_cells(&scratch)?;
        Ok(())
    }

    fn deliver(
        &self,
        session: &WidgetSession,
        path: &MountPath,
        message: &str,
        payload: &[ComponentFieldValue],
        children: &mut Children,
        limits: &ExecLimits,
        remaining: &mut usize,
        // PLAN-110：宿主键入的（setter 入口, 全文），只在目标实例上执行一次。
        input: Option<(&str, &str)>,
    ) -> Result<(), String> {
        *remaining = remaining
            .checked_sub(1)
            .ok_or("ace.desktop.widget-outbound: transition limit exceeded")?;
        if path.is_empty() {
            if self.host_messages.contains(message) {
                return Err(
                    "ace.desktop.widget-outbound: a host binding owns the target message".into(),
                );
            }
            if session.queues_root_forwards() {
                // PLAN-110：带 HTTP 的根过渡需要宿主 worker，交给桥排空后重放。
                children
                    .root_forwards
                    .push((message.to_owned(), payload.to_vec()));
                return Ok(());
            }
            // 不带 HTTP 的包仍在同一事务内执行：父过渡拒绝时整个事件回滚。
            session.transition_root(message, payload, limits)?;
            children.collect_root_effects(session)?;
            return Ok(());
        }
        let mount = children
            .mounts
            .get_mut(path)
            .ok_or("missing checked child instance")?;
        let site = &self.sites[&mount.site];
        let child = &self.components[&site.node];
        if child.context_handler.as_deref() == Some(message) {
            return Err("ace.desktop.widget-context: only the host can deliver widget context".into());
        }
        if let Some((channel, literals)) = child.forwards.get(message) {
            let target = site
                .channels
                .get(channel)
                .ok_or("unbound checked child callback")?;
            // PLAN-110：常量载荷通道——把作者字面量转成派发载荷。字面量种类由
            // 解析期保留（`ForwardLiteral`），不按文本回推（`"42"` 仍是 Str）。
            let literals: Vec<ComponentFieldValue> = literals
                .iter()
                .map(|literal| match literal {
                    ForwardLiteral::Str(text) => ComponentFieldValue::Str(text.clone()),
                    ForwardLiteral::Int(value) => ComponentFieldValue::Int(*value),
                    ForwardLiteral::Bool(value) => ComponentFieldValue::Bool(*value),
                })
                .collect();
            // PLAN-110：纯转发 handler 上的键入绑定——转发本身不装模型，但
            // `value: .field` 的回写仍要落到这个实例的模型上。
            if let Some(((setter, text), model)) = input.zip(child.model) {
                session.snapshot.install_saved_global_cells(&mount.inputs)?;
                if let Some(saved) = &mount.model {
                    session.snapshot.install_saved_global_cells(saved)?;
                }
                session.execute(
                    setter,
                    &[field_value_to_arg(&ComponentFieldValue::Str(text.to_owned()))],
                    limits,
                )?;
                mount.model = Some(session.snapshot.save_global_cells(&[model])?);
            }
            let forwarded = if literals.is_empty() { payload } else { &literals };
            let parent = mount.parent.clone();
            return self.deliver(
                session, &parent, target, forwarded, children, limits, remaining, None,
            );
        }
        let entry = child.handlers.get(message).ok_or_else(|| {
            format!("source.age.component-event: unknown child message {message:?}")
        })?;
        session.snapshot.install_saved_global_cells(&mount.inputs)?;
        if let Some(model) = &mount.model {
            session.snapshot.install_saved_global_cells(model)?;
        }
if let Some((setter, text)) = input {
            // 绑定回写落在模型装入之后、handler 执行之前；收尾的保存把它带回挂载模型。
            session.execute(
                setter,
                &[field_value_to_arg(&ComponentFieldValue::Str(text.to_owned()))],
                limits,
            )?;
        }
        for fields in &child.store {
            let model = child.model.ok_or("missing checked child Store model")?;
            session.snapshot.copy_model_fields(&session.program.mir, self.root_model, model, &fields.from_root)?;
        }
        if let Some((handler, token)) = child.context_handler.as_ref().zip(mount.context_token.as_deref()) {
            session.apply_context(&child.handlers[handler], token, limits)?;
        }
        let payload = payload.iter().map(field_value_to_arg).collect::<Vec<_>>();
        session.execute(entry, &payload, limits)?;
        for fields in &child.store {
            let model = child.model.ok_or("missing checked child Store model")?;
            session.snapshot.copy_model_fields(&session.program.mir, model, self.root_model, &fields.to_root)?;
        }
        let events = outgoing(session, child)?;
        let parent = mount.parent.clone();
        if let Some(model) = child.model {
            mount.model = Some(session.snapshot.save_global_cells(&[model])?);
            children.collect_effects(session, path, model, child.focus_field, child.navigation_field)?;
        }
        for (name, payload) in events {
            if let Some(message) = site.channels.get(&name) {
                self.deliver(
                    session, &parent, message, &payload, children, limits, remaining, None,
                )?;
            }
        }
        Ok(())
    }
}

struct Draw<'a> {
    program: &'a ChildrenProgram,
    session: &'a WidgetSession,
    previous: &'a Children,
    next: Children,
    limits: &'a ExecLimits,
    active: BTreeSet<usize>,
    path: MountPath,
    position: Vec<usize>,
    remaining: usize,
}

struct SuppliedSlot<'a> {
    owner: usize,
    parent: &'a MountPath,
    default_items: Vec<WidgetViewItem>,
    named: BTreeMap<String, Vec<WidgetViewItem>>,
    outer: Option<&'a SuppliedSlot<'a>>,
}

fn slot_name_attr(properties: &[(String, String)]) -> Option<&str> {
    properties
        .iter()
        .rev()
        .find(|(key, _)| key == "name")
        .map(|(_, value)| value.as_str())
        .filter(|name| !name.is_empty())
}

fn partition_supplied_slots(children: Vec<WidgetViewItem>) -> (Vec<WidgetViewItem>, BTreeMap<String, Vec<WidgetViewItem>>, String) {
    let mut default_items = Vec::new();
    let mut named: BTreeMap<String, Vec<WidgetViewItem>> = BTreeMap::new();
    for item in children {
        match item {
            WidgetViewItem::Element(el) if el.tag == "slot" => {
                if let Some(name) = slot_name_attr(&el.properties) {
                    named.entry(name.to_owned()).or_default().extend(el.children);
                } else {
                    default_items.extend(el.children);
                }
            }
            other => default_items.push(other),
        }
    }
    let names: Vec<&str> = named.keys().map(String::as_str).collect();
    let supplied_json = serde_json::to_string(&names).unwrap_or_else(|_| "[]".to_string());
    (default_items, named, supplied_json)
}

impl Draw<'_> {
    fn items(
        &mut self,
        owner: usize,
        parent: &MountPath,
        items: &mut [WidgetViewItem],
        supplied_slot: Option<&SuppliedSlot<'_>>,
    ) -> Result<(), String> {
        let mut occurrences = BTreeMap::new();
        for (index, item) in items.iter_mut().enumerate() {
            let WidgetViewItem::Element(element) = item else {
                continue;
            };
            let occurrence = occurrences.entry(element.site).or_insert(0);
            let key = element.identity_key().map_or(SiteKey::Index(*occurrence), |key| {
                SiteKey::Authored(key.to_owned())
            });
            *occurrence += 1;
            self.path.push((element.site, key));
            self.position.push(index);
            let site_key = (owner, element.site);
            if let Some(slot) = supplied_slot.filter(|_| element.tag == "slot") {
                if let Some(name) = slot_name_attr(&element.properties) {
                    if let Some(items) = slot.named.get(name) {
                        element.children = items.clone();
                        element.projected_slot = true;
                        self.items(slot.owner, slot.parent, &mut element.children, slot.outer)?;
                    } else {
                        self.items(owner, parent, &mut element.children, supplied_slot)?;
                    }
                } else if !slot.default_items.is_empty() {
                    element.children = slot.default_items.clone();
                    element.projected_slot = true;
                    self.items(slot.owner, slot.parent, &mut element.children, slot.outer)?;
                } else {
                    self.items(owner, parent, &mut element.children, supplied_slot)?;
                }
            } else if let Some(site) = self.program.sites.get(&site_key) {
                if !self.active.insert(site.node) {
                    return Err("ace.desktop.widget-view: recursive widget composition".into());
                }
                let path = self.path.clone();
                let (default_items, named, supplied_slot_names) =
                    partition_supplied_slots(std::mem::take(&mut element.children));
                let provided = SuppliedSlot {
                    owner,
                    parent,
                    default_items,
                    named,
                    outer: supplied_slot,
                };
                let has_slot = !provided.default_items.is_empty() || !provided.named.is_empty();
                let slot = has_slot.then_some(&provided);
                element.children = self.child(
                    site_key,
                    site,
                    &path,
                    parent,
                    &element.properties,
                    &supplied_slot_names,
                )?;
                self.items(site.node, &path, &mut element.children, slot)?;
                self.active.remove(&site.node);
            } else {
                self.items(owner, parent, &mut element.children, supplied_slot)?;
            }
            self.position.pop();
            self.path.pop();
        }
        Ok(())
    }

    fn child(
        &mut self,
        key: (usize, usize),
        site: &Site,
        path: &MountPath,
        parent: &MountPath,
        properties: &[(String, String)],
        supplied_slot_names: &str,
    ) -> Result<Vec<WidgetViewItem>, String> {
        let child = &self.program.components[&site.node];
        if self.next.mounts.contains_key(path) {
            return Err("ace.desktop.widget-view: duplicate child instance key".into());
        }
        for property in &site.props {
            match property {
                Property::Evaluated(entry) => {
                    self.session.execute(entry, &[], self.limits)?;
                }
                Property::Scoped { name, setter, ty } => {
                    let (_, text) = properties.iter().rev().find(|(property, _)| property == name)
                        .ok_or_else(|| format!("ace.desktop.widget-runtime-inputs: missing scoped property {name:?}"))?;
                    let value = live_view::scalar(ty, text)?;
                    self.session
                        .execute(setter, &[field_value_to_arg(&value)], self.limits)?;
                }
            }
        }
        let previous = self.previous.mounts.get(path);
        let instance = previous.map_or_else(|| {
            let instance = self.next.next_instance;
            self.next.next_instance = instance.saturating_add(1);
            instance
        }, |mount| mount.instance);
        let context_token = child.context_handler.as_ref().map(|_| {
            previous.and_then(|mount| mount.context_token.clone()).unwrap_or_else(fresh_context_token)
        });
        if let Some(model) = previous.and_then(|mount| mount.model.as_ref()) {
            self.session.snapshot.install_saved_global_cells(model)?;
            if let Some(model) = child.model {
                self.session.snapshot.set_model_str_field(
                    &self.session.program.mir,
                    model,
                    "__supplied_slot_names",
                    supplied_slot_names,
                )?;
            }
        } else if let Some(initializer) = &child.initialize {
            self.session.execute(initializer, &[], self.limits)?;
            if let Some(model) = child.model {
                self.session.snapshot.set_model_str_field(
                    &self.session.program.mir,
                    model,
                    "__supplied_slot_names",
                    supplied_slot_names,
                )?;
            }
            if let Some((handler, token)) = child.context_handler.as_ref().zip(context_token.as_deref()) {
                self.session.apply_context(&child.handlers[handler], token, self.limits)?;
            }
            if let Some(init) = child.handlers.get("Init") {
                self.session.execute(init, &[], self.limits)?;
                if let Some(model) = child.model {
                    self.next.collect_effects(self.session, path, model, child.focus_field, child.navigation_field)?;
                }
                if outgoing(self.session, child)?
                    .iter()
                    .any(|(name, _)| site.channels.contains_key(name))
                {
                    return Err(
                        "ace.desktop.widget-init: outbound events require a mounted parent".into(),
                    );
                }
            }
        }
        for fields in &child.store {
            let model = child.model.ok_or("missing checked child Store model")?;
            self.session.snapshot.copy_model_fields(
                &self.session.program.mir, self.program.root_model, model, &fields.from_root,
            )?;
        }
        let inputs = self.session.snapshot.save_global_cells(&child.inputs)?;
        if !child.watches.is_empty() {
            let cell = child.model.ok_or("checked watch requires a model")?;
            let model = self.session.snapshot.save_global_cells(&[cell])?;
            let previous = previous.and_then(|mount| mount.observed_model.as_ref().map(|model| Watched {
                inputs: Some(&mount.inputs), model,
            }));
            watch::run(&child.watches, previous, Watched { inputs: Some(&inputs), model: &model }, |entry| {
                self.session.execute(entry, &[], self.limits)?;
                self.next.collect_effects(self.session, path, cell, child.focus_field, child.navigation_field)
            })?;
        }
        let model = child
            .model
            .map(|model| self.session.snapshot.save_global_cells(&[model]))
            .transpose()?;
        if !inputs.charge(&mut self.remaining)
            || model
                .as_ref()
                .is_some_and(|model| !model.charge(&mut self.remaining))
        {
            return Err(
                "ace.desktop.widget-view: child instance state exceeds the slot budget".into(),
            );
        }
        let view = self.session.execute(&child.view, &[], self.limits)?;
        let timer_mount = if child.timers.is_empty() {
            None
        } else {
            let mount = match previous.and_then(|mount| mount.timer_mount) {
                Some(mount) => mount,
                None => {
                    let mount = self.next.next_timer_mount;
                    self.next.next_timer_mount = mount.checked_add(1).ok_or("child timer mount limit reached")?;
                    mount
                }
            };
            let mut enabled = BTreeSet::new();
            for timer in &child.timers {
                if let Some(condition) = &timer.condition {
                    match self.session.execute(condition, &[], self.limits)? {
                        Value::Bool(false) => continue,
                        Value::Bool(true) => {}
                        _ => return Err("child widget timer did not return bool".into()),
                    }
                }
                if !enabled.insert((&timer.message, timer.every_ms)) {
                    return Err(format!("ace.desktop.widget-timer: duplicate '{}'", timer.message));
                }
                self.next.timers.push(WidgetChildTimer {
                    component: self.position.clone(),
                    node: site.node,
                    mount,
                    message: timer.message.clone(),
                    every_ms: timer.every_ms,
                });
            }
            Some(mount)
        };
        self.next
            .positions
            .insert(self.position.clone(), path.clone());
        self.next.mounts.insert(
            path.clone(),
            Mount {
                site: key,
                parent: parent.clone(),
                inputs,
                observed_model: (!child.watches.is_empty()).then(|| model.clone()).flatten(),
                model,
                context_token,
                timer_mount,
                instance,
            },
        );
        live_view::decode_view(view)
    }
}

type OutgoingEvent = (String, Vec<ComponentFieldValue>);

fn outgoing(session: &WidgetSession, child: &Child) -> Result<Vec<OutgoingEvent>, String> {
    let Some((model, outbound)) = child.model.zip(child.outbound.as_ref()) else {
        return Ok(Vec::new());
    };
    let cells = session.snapshot.global_cells();
    let Some(Value::Record(record)) = cells.get(model as usize) else {
        return Err("ace.desktop.widget-outbound: missing checked child model".into());
    };
    let Some(Value::List(queue)) = record.fields.get(outbound.field) else {
        return Err(format!(
            "ace.desktop.widget-outbound: invalid {WIDGET_OUTBOUND_FIELD}"
        ));
    };
    let queue = queue.rc.borrow();
    let mut cells = queue.elems.iter();
    let mut events = Vec::new();
    while let Some(value) = cells.next() {
        let name = live_view::text(value)?;
        let types = outbound
            .messages
            .get(name)
            .ok_or_else(|| format!("ace.desktop.widget-outbound: unknown message {name:?}"))?;
        let args = live_view::payload(&mut cells, types.iter().map(String::as_str))?;
        events.push((name.to_owned(), args));
    }
    Ok(events)
}