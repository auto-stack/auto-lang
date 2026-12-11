//! Checked argument shapes for Wave 2 scene events.

use crate::source::age_resources::{
    is_raycast_message, CAP_AGE3D_PARTICLES_SKINNING, CAP_AGE3D_RAPIER_PHYSICS,
};

/// A value carried across a host-to-scene event boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneEventArg<'a> {
    Bool(bool),
    Text(&'a str),
    Int(i32),
    Float(f32),
}

/// Pointer handlers declare ten logical arguments. Text uses two native call
/// words, while the booleans, instance id and coordinates each use one.
pub fn raycast_args(
    hit: bool,
    node: &str,
    instance: i32,
    point: [f32; 3],
    normal: [f32; 3],
    distance: f32,
) -> [SceneEventArg<'_>; 10] {
    use SceneEventArg::{Bool, Float, Int, Text};
    [
        Bool(hit),
        Text(node),
        Int(instance),
        Float(point[0]),
        Float(point[1]),
        Float(point[2]),
        Float(normal[0]),
        Float(normal[1]),
        Float(normal[2]),
        Float(distance),
    ]
}

fn event_payload(message: &str) -> Option<&'static [&'static str]> {
    match message {
        "CollisionStart" | "CollisionEnd" | "TriggerEnter" | "TriggerExit" => {
            Some(&["str", "int", "str", "int"])
        }
        "EmitBurst" => Some(&["str", "int"]),
        "SetEmitterPlaying" => Some(&["str", "bool"]),
        name if is_raycast_message(name) => Some(&[
            "bool", "str", "int", "float", "float", "float", "float", "float", "float", "float",
        ]),
        _ => None,
    }
}

pub fn is_scene_event(message: &str) -> bool {
    event_payload(message).is_some()
}

pub fn matches_event_payload(message: &str, actual: &[String]) -> bool {
    event_payload(message).is_some_and(|expected| {
        expected
            .iter()
            .copied()
            .eq(actual.iter().map(|ty| match ty.as_str() {
                "Str" => "str",
                "i32" => "int",
                "f32" => "float",
                other => other,
            }))
    })
}

/// The temporary frame loans UTF-8 bytes to the entry call. Both native
/// compilers unpack the same integer carriers, while AV reads typed values.
pub fn with_event_words<T>(
    message: &str,
    args: &[SceneEventArg<'_>],
    call: impl FnOnce(&[i64]) -> T,
) -> Result<T, &'static str> {
    let expected = event_payload(message).ok_or("unknown Wave 2 scene event")?;
    let kinds = args.iter().map(|arg| match arg {
        SceneEventArg::Bool(_) => "bool",
        SceneEventArg::Text(_) => "str",
        SceneEventArg::Int(_) => "int",
        SceneEventArg::Float(_) => "float",
    });
    if !expected.iter().copied().eq(kinds) {
        return Err("invalid Wave 2 scene event argument types");
    }

    let mut words = [0; 11];
    let mut count = 0;
    for arg in args {
        match *arg {
            SceneEventArg::Bool(value) => words[count] = i64::from(value),
            SceneEventArg::Int(value) => words[count] = i64::from(value),
            SceneEventArg::Float(value) => words[count] = i64::from(value.to_bits()),
            SceneEventArg::Text(value) => {
                words[count] = value.as_ptr() as i64;
                count += 1;
                words[count] = i64::from(
                    i32::try_from(value.len()).map_err(|_| "Wave 2 scene text is too long")?,
                );
            }
        }
        count += 1;
    }
    Ok(call(&words[..count]))
}

pub fn supports_wave2(capabilities: &[String]) -> bool {
    capabilities
        .iter()
        .any(|cap| cap == CAP_AGE3D_RAPIER_PHYSICS)
        && capabilities
            .iter()
            .any(|cap| cap == CAP_AGE3D_PARTICLES_SKINNING)
}
