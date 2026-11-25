use super::{PackagedAgeComponent, AGE_PACKAGE_HIDDEN_PREFIX};
use crate::source::age_component::{
    ComponentAssign, ComponentEntryValue, ComponentHandler, ComponentMsgVariant, ComponentStmt,
    ComponentViewItem,
};
use crate::source::ast::{Arg, Expr, ExprKind, Ident};

/// Lower a bound text control's unit callback to a checked write followed by
/// the authored callback. Explicit payloads keep their authored behavior.
pub(crate) fn bind(components: &mut [PackagedAgeComponent]) {
    for component in components {
        let node = &mut component.node;
        let fields = node
            .fields
            .iter()
            .filter(|field| field.mutable && matches!(field.ty.as_str(), "str" | "Str"))
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>();
        if fields.is_empty() {
            continue;
        }
        let callbacks = node
            .messages
            .iter()
            .filter(|message| !message.outbound && message.payload.is_empty())
            .filter(|message| {
                node.handlers.iter().any(|handler| {
                    handler.msg == message.name
                        && !handler.body_foreign
                        && !handler.unprojected_body
                        && handler.channel_calls.is_empty()
                })
            })
            .map(|message| message.name.as_str())
            .collect::<Vec<_>>();
        let mut bindings = Bindings {
            fields,
            callbacks,
            messages: Vec::new(),
            handlers: Vec::new(),
        };
        bindings.visit(&mut node.view.tree);
        for (_, items) in &mut node.view.named_trees {
            bindings.visit(items);
        }
        let Bindings {
            messages, handlers, ..
        } = bindings;
        node.messages.extend(messages);
        node.handlers.extend(handlers);
    }
}

struct Bindings<'a> {
    fields: Vec<&'a str>,
    callbacks: Vec<&'a str>,
    messages: Vec<ComponentMsgVariant>,
    handlers: Vec<ComponentHandler>,
}

impl Bindings<'_> {
    fn visit(&mut self, items: &mut [ComponentViewItem]) {
        for item in items {
            match item {
                ComponentViewItem::Element(element) => {
                    if matches!(element.tag.as_str(), "input" | "textarea") {
                        self.bind_control(&mut element.items);
                    }
                    self.visit(&mut element.items);
                }
                ComponentViewItem::Cond(cond) => {
                    self.visit(&mut cond.then_items);
                    self.visit(&mut cond.else_items);
                }
                ComponentViewItem::For(loop_) => self.visit(&mut loop_.items),
                _ => {}
            }
        }
    }

    fn bind_control(&mut self, items: &mut [ComponentViewItem]) {
        let Some(field) = items
            .iter()
            .rev()
            .find_map(|item| match item {
                ComponentViewItem::Entry(entry) if !entry.is_event && entry.key == "value" => {
                    Some(&entry.value)
                }
                _ => None,
            })
            .and_then(model_member)
            .filter(|field| self.fields.contains(field))
            .map(str::to_owned)
        else {
            return;
        };
        for item in items {
            let ComponentViewItem::Entry(entry) = item else {
                continue;
            };
            if !entry.is_event || entry.key != "oninput" {
                continue;
            }
            let Some(callback) =
                model_member(&entry.value).filter(|name| self.callbacks.contains(name))
            else {
                continue;
            };
            let span = entry.span;
            let name = format!(
                "{AGE_PACKAGE_HIDDEN_PREFIX}text_input_{}",
                self.messages.len()
            );
            let param = format!("{AGE_PACKAGE_HIDDEN_PREFIX}text_input_value");
            let ident = |name: &str| Ident {
                name: name.to_owned(),
                span,
            };
            let var = |name: &str| Expr {
                kind: ExprKind::Var(ident(name)),
                span,
            };
            let assign = ComponentAssign {
                field: field.clone(),
                path: Vec::new(),
                bare: false,
                rhs: var(&param),
                span,
            };
            self.messages.push(ComponentMsgVariant {
                name: name.clone(),
                outbound: false,
                payload: vec!["str".into()],
                span,
            });
            self.handlers.push(ComponentHandler {
                msg: name.clone(),
                params: vec![(param, span)],
                param_annotations: vec![None],
                empty_params: false,
                from_widget: true,
                body_foreign: false,
                unprojected_body: false,
                channel_calls: Vec::new(),
                stmts: vec![
                    ComponentStmt::Assign(assign.clone()),
                    ComponentStmt::Send {
                        message: callback.to_owned(),
                        args: Vec::new(),
                        span,
                    },
                ],
                assigns: vec![assign],
                span,
            });
            entry.value = ComponentEntryValue::Expr(Expr {
                kind: ExprKind::MethodCall {
                    recv: Box::new(var("self")),
                    name: ident(&name),
                    args: vec![Arg::Pos(var("$event"))],
                    instance: None,
                },
                span,
            });
        }
    }
}

fn model_member(value: &ComponentEntryValue) -> Option<&str> {
    let ComponentEntryValue::Expr(Expr {
        kind: ExprKind::Field { base, name },
        ..
    }) = value
    else {
        return None;
    };
    matches!(&base.kind, ExprKind::Var(id) if id.name == "self").then_some(name.name.as_str())
}
