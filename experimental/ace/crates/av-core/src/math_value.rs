//! PLAN-1190 (T-04b): Checked pure `f64` rounding primitive (`auto.math.round.v1`).
//!
//! Mirrors the component-face `math.round(f64) -> f64` contract on the AGE
//! package face: pure value function, midpoint away from zero (`f64::round`),
//! preserves `-0.0`, full `f64` width, named rejection on wrong width/arity.

use crate::contract::Value;
use crate::host::{AdmissionError, HostError};
use crate::mir::{MirHostImport, MirModule, MirType};

pub const SYMBOL: &str = "auto.math.round.v1";
pub const CAPABILITY: &str = "math.value/1";
const MAX_CALL_BYTES: u32 = 0;

pub fn declaration(sig: u32) -> MirHostImport {
    MirHostImport {
        category: CAPABILITY.into(),
        symbol: SYMBOL.into(),
        sig,
        capability: CAPABILITY.into(),
        max_call_bytes: MAX_CALL_BYTES,
    }
}

pub fn validate_import(module: &MirModule, import: &MirHostImport) -> Result<(), AdmissionError> {
    if *import == declaration(import.sig)
        && module.capabilities.iter().any(|cap| cap == CAPABILITY)
        && module.sig_of(import.sig).is_some_and(|sig| {
            matches!(
                sig.params.as_slice(),
                [x] if module.types.get(*x as usize) == Some(&MirType::F64)
            ) && module.types.get(sig.result as usize) == Some(&MirType::F64)
        })
    {
        Ok(())
    } else {
        Err(AdmissionError {
            code: "math.value.signature",
            message: "math.round requires the declared capability and signature (f64) -> f64"
                .into(),
        })
    }
}

pub(crate) fn eval_round(args: &[Value]) -> Result<Value, HostError> {
    match args {
        [Value::F64(x)] => Ok(Value::F64(x.round())),
        _ => Err(HostError::Io(
            "auto.math.round.v1 expects a single f64 argument".into(),
        )),
    }
}
