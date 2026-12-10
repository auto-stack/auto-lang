use super::{typed_scene_fn, AgeSceneValueFn};
use crate::atom_text::Diagnostic;
use crate::source::age_component::{
    rename_expr, ComponentNode, ComponentSceneAttr, ComponentSceneInstance, FieldBinding,
};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_procedural_instancing_row, is_procedural_primitive_kind, AttrValueKind,
    CAP_AGE3D_LIGHTING_ENV, CAP_AGE3D_PROCEDURAL_INSTANCING,
};
use crate::source::ast::{
    Arg, Expr, ExprKind, FnItem, Ident, Param, ParamMode, TypeAnn, TypeRef, TypeWord,
};
use std::collections::BTreeSet;

pub(crate) fn procedural_scene_value_functions(
    node: &ComponentNode,
    node_index: usize,
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    kind: AttrValueKind,
    name: &str,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    match kind {
        AttrValueKind::ProceduralKind => Ok(Vec::new()),
        AttrValueKind::ProceduralFloat
        | AttrValueKind::ProceduralInt
        | AttrValueKind::ProceduralBool => {
            let ty = match kind {
                AttrValueKind::ProceduralFloat => TypeWord::Float,
                AttrValueKind::ProceduralInt => TypeWord::I32,
                AttrValueKind::ProceduralBool => TypeWord::Bool,
                _ => unreachable!(),
            };
            synthesize_scalar(node, node_index, instances, row, attr, name, ty)
        }
        AttrValueKind::ProceduralVec3 => synthesize_vec3(node, node_index, instances, row, attr, name),
        AttrValueKind::ProceduralColor => match &attr.value.kind {
            ExprKind::TupleLit(_) => synthesize_vec3(node, node_index, instances, row, attr, name),
            ExprKind::Var(_) | ExprKind::Field { .. } if row.kind == "instancedMesh" => {
                synthesize_fn_wrapper(instances, row, attr, name, "math3d.Vec3")
            }
            _ => Err(vec![text_diag(
                "source.age.procedural-value",
                format!("`{}` requires three Float expressions", attr.key),
                attr.value.span,
            )]),
        },
        AttrValueKind::ProceduralTransformFn => {
            synthesize_fn_wrapper(instances, row, attr, name, "math3d.Mat4")
        }
        _ => Ok(Vec::new()),
    }
}

pub(super) fn synthesize_scalar(
    node: &ComponentNode,
    node_index: usize,
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    name: &str,
    ty: TypeWord,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    let mut evaluators = Vec::with_capacity(instances);
    for instance in 0..instances {
        let binding = FieldBinding::state_at(node_index, instance, node);
        let value = rename_expr(&attr.value, binding, &node.fields)?;
        let fn_name = format!("{name}_proc_{instance}_0");
        let function = typed_scene_fn(
            &fn_name,
            &value,
            value.span,
            Vec::new(),
            TypeRef::Builtin(ty),
        );
        evaluators.push((
            AgeSceneValueFn {
                row: row.name.clone(),
                attr: attr.key.clone(),
                component: None,
                fn_name,
                params: 0,
                pbr_instance: Some(instance),
            },
            function,
        ));
    }
    Ok(evaluators)
}

pub(super) fn synthesize_vec3(
    node: &ComponentNode,
    node_index: usize,
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    name: &str,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    let ExprKind::TupleLit(parts) = &attr.value.kind else {
        return Err(vec![text_diag(
            "source.age.procedural-value",
            format!("`{}` requires three Float expressions", attr.key),
            attr.value.span,
        )]);
    };
    if parts.len() != 3 {
        return Err(vec![text_diag(
            "source.age.procedural-value",
            format!("`{}` requires three Float expressions", attr.key),
            attr.value.span,
        )]);
    }
    let mut evaluators = Vec::with_capacity(instances * 3);
    for instance in 0..instances {
        let binding = FieldBinding::state_at(node_index, instance, node);
        for (component, expr) in parts.iter().enumerate() {
            let value = rename_expr(expr, binding, &node.fields)?;
            let fn_name = format!("{name}_proc_{instance}_{component}");
            let function = typed_scene_fn(
                &fn_name,
                &value,
                value.span,
                Vec::new(),
                TypeRef::Builtin(TypeWord::Float),
            );
            evaluators.push((
                AgeSceneValueFn {
                    row: row.name.clone(),
                    attr: attr.key.clone(),
                    component: Some(component),
                    fn_name,
                    params: 0,
                    pbr_instance: Some(instance),
                },
                function,
            ));
        }
    }
    Ok(evaluators)
}

fn synthesize_fn_wrapper(
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    name: &str,
    ret_type_name: &str,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    let span = attr.value.span;
    let i_arg = Arg::Pos(Expr {
        span,
        kind: ExprKind::Var(Ident {
            name: "__i".into(),
            span,
        }),
    });
    let t_arg = Arg::Pos(Expr {
        span,
        kind: ExprKind::Var(Ident {
            name: "__t".into(),
            span,
        }),
    });
    let call_expr = match &attr.value.kind {
        ExprKind::Var(callee) => Expr {
            span,
            kind: ExprKind::Call {
                callee: callee.clone(),
                args: vec![i_arg, t_arg],
            },
        },
        ExprKind::Field { base, name: field } => Expr {
            span,
            kind: ExprKind::MethodCall {
                recv: base.clone(),
                name: field.clone(),
                args: vec![i_arg, t_arg],
                instance: None,
            },
        },
        _ => {
            return Err(vec![text_diag(
                "source.age.procedural-value",
                format!(
                    "`{}` requires a function reference `fn(int, float) -> {}`",
                    attr.key, ret_type_name
                ),
                span,
            )]);
        }
    };
    let mut evaluators = Vec::with_capacity(instances);
    for instance in 0..instances {
        let fn_name = format!("{name}_procfn_{instance}");
        let params = vec![
            Param {
                name: Ident {
                    name: "__i".into(),
                    span,
                },
                ty: TypeAnn {
                    kind: TypeRef::Builtin(TypeWord::I32),
                    span,
                },
                mode: ParamMode::Default,
                default: None,
                span,
            },
            Param {
                name: Ident {
                    name: "__t".into(),
                    span,
                },
                ty: TypeAnn {
                    kind: TypeRef::Builtin(TypeWord::Float),
                    span,
                },
                mode: ParamMode::Default,
                default: None,
                span,
            },
        ];
        let ret = TypeRef::Record(Ident {
            name: ret_type_name.to_string(),
            span,
        });
        let function = typed_scene_fn(&fn_name, &call_expr, span, params, ret);
        evaluators.push((
            AgeSceneValueFn {
                row: row.name.clone(),
                attr: attr.key.clone(),
                component: None,
                fn_name,
                params: 2,
                pbr_instance: Some(instance),
            },
            function,
        ));
    }
    Ok(evaluators)
}

/// Validate procedural primitive & instanced mesh rows before any host sees them.
pub(super) fn check_profile(
    rows: &[ComponentSceneInstance],
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    let Some(first) = rows.iter().find(|row| is_procedural_instancing_row(&row.kind)) else {
        return Ok(());
    };
    if !capabilities
        .iter()
        .any(|cap| cap == CAP_AGE3D_PROCEDURAL_INSTANCING)
    {
        return Err(text_diag(
            "source.age.procedural-capability",
            "primitive3d / instancedMesh require age3d.procedural-instancing.v1",
            first.span,
        ));
    }
    for row in rows {
        if !is_procedural_instancing_row(&row.kind) {
            continue;
        }
        if rows.iter().filter(|other| other.name == row.name).count() != 1 {
            return Err(text_diag(
                "source.age.procedural-row",
                format!("procedural scene row `{}` must be unique", row.name),
                row.span,
            ));
        }
        let mut attrs = BTreeSet::new();
        let mut kind_value = None;
        for attr in &row.attrs {
            if !attrs.insert(attr.key.as_str()) {
                return Err(text_diag(
                    "source.age.procedural-attr",
                    format!("duplicate `{}` attribute on `{}`", attr.key, row.name),
                    attr.span,
                ));
            }
            if attr.key == "kind" {
                kind_value = Some(attr);
            }
        }
        let Some(kind_attr) = kind_value else {
            return Err(text_diag(
                "source.age.procedural-field",
                format!("`{}` requires `kind`", row.name),
                row.span,
            ));
        };
        let ExprKind::StrLit(kind_str) = &kind_attr.value.kind else {
            return Err(text_diag(
                "source.age.procedural-kind",
                "`kind` requires a string literal (box/sphere/cylinder/cone/capsule/plane/torus)",
                kind_attr.value.span,
            ));
        };
        if !is_procedural_primitive_kind(kind_str) {
            return Err(text_diag(
                "source.age.procedural-kind",
                format!(
                    "unsupported primitive kind `{kind_str}` (expected box/sphere/cylinder/cone/capsule/plane/torus)"
                ),
                kind_attr.value.span,
            ));
        }
        if attrs.contains("metallic") || attrs.contains("roughness") || attrs.contains("emissive") {
            if !capabilities.iter().any(|cap| cap == CAP_AGE3D_LIGHTING_ENV) {
                return Err(text_diag(
                    "source.age.lighting-capability",
                    "metallic / roughness / emissive on procedural geometry require age3d.lighting-env.v1",
                    row.span,
                ));
            }
        }
        if row.kind == "instancedMesh" {
            for required in ["count", "transform"] {
                if !attrs.contains(required) {
                    return Err(text_diag(
                        "source.age.procedural-field",
                        format!("instancedMesh `{}` requires `{required}`", row.name),
                        row.span,
                    ));
                }
            }
            for attr in &row.attrs {
                match attr.key.as_str() {
                    "transform"
                        if !matches!(&attr.value.kind, ExprKind::Var(_) | ExprKind::Field { .. }) =>
                    {
                        return Err(text_diag(
                            "source.age.procedural-value",
                            "`transform` requires a function reference fn(int, float) -> Mat4",
                            attr.value.span,
                        ));
                    }
                    "color"
                        if !matches!(
                            &attr.value.kind,
                            ExprKind::Var(_) | ExprKind::Field { .. }
                        ) && !matches!(&attr.value.kind, ExprKind::TupleLit(parts) if parts.len() == 3) =>
                    {
                        return Err(text_diag(
                            "source.age.procedural-value",
                            "`color` requires three Float expressions or a fn(int, float) -> Vec3 reference",
                            attr.value.span,
                        ));
                    }
                    "emissive"
                        if !matches!(&attr.value.kind, ExprKind::TupleLit(parts) if parts.len() == 3) =>
                    {
                        return Err(text_diag(
                            "source.age.procedural-value",
                            "`emissive` requires three Float expressions",
                            attr.value.span,
                        ));
                    }
                    _ => {}
                }
            }
        } else {
            for attr in &row.attrs {
                if matches!(
                    attr.key.as_str(),
                    "position" | "rotation" | "scale" | "color" | "emissive"
                ) && !matches!(&attr.value.kind, ExprKind::TupleLit(parts) if parts.len() == 3)
                {
                    return Err(text_diag(
                        "source.age.procedural-value",
                        format!("`{}` requires three Float expressions", attr.key),
                        attr.value.span,
                    ));
                }
            }
        }
    }
    Ok(())
}
