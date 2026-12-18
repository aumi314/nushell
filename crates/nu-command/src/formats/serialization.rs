use nu_engine::command_prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SerializationMode {
    Strict,
    #[default]
    Default,
    Relaxed,
}

impl SerializationMode {
    pub(crate) fn is_strict(self) -> bool {
        self == Self::Strict
    }

    pub(crate) fn is_relaxed(self) -> bool {
        self == Self::Relaxed
    }
}

pub(crate) fn serialization_mode_signature(signature: Signature) -> Signature {
    signature
        .switch(
            "strict",
            "Reject values that cannot round-trip losslessly through this format.",
            None,
        )
        .switch(
            "relaxed",
            "Serialize unsupported values using lossy approximations.",
            None,
        )
}

pub(crate) fn resolve_serialization_mode(
    engine_state: &EngineState,
    stack: &mut Stack,
    call: &Call,
    legacy_relaxed: bool,
) -> Result<SerializationMode, ShellError> {
    let strict = call.has_flag(engine_state, stack, "strict")?;
    let relaxed = call.has_flag(engine_state, stack, "relaxed")?;

    if strict && relaxed {
        return Err(flag_conflict(call, stack, "strict", "relaxed"));
    }
    if strict && legacy_relaxed {
        return Err(flag_conflict(call, stack, "strict", "serialize"));
    }

    Ok(if strict {
        SerializationMode::Strict
    } else if relaxed || legacy_relaxed {
        SerializationMode::Relaxed
    } else {
        SerializationMode::Default
    })
}

pub(crate) fn flag_conflict(call: &Call, stack: &Stack, left: &str, right: &str) -> ShellError {
    ShellError::IncompatibleParameters {
        left_message: format!("`--{left}` cannot be combined with"),
        left_span: call.get_flag_span(stack, left).unwrap_or(call.head),
        right_message: format!("`--{right}`"),
        right_span: call.get_flag_span(stack, right).unwrap_or(call.head),
    }
}

pub(crate) fn serialization_error(
    format_name: &str,
    value: &Value,
    call_span: Span,
    mode: SerializationMode,
) -> ShellError {
    let type_name = value.get_type_shallow().get_non_specified_string();
    let msg = match mode {
        SerializationMode::Strict => format!(
            "{format_name} cannot round-trip {type_name} losslessly (use --relaxed for a lossy representation)"
        ),
        SerializationMode::Default | SerializationMode::Relaxed => format!(
            "{format_name} cannot serialize {type_name} (use --relaxed for a lossy representation)"
        ),
    };

    ShellError::UnsupportedInput {
        msg,
        input: "value originates from here".into(),
        msg_span: call_span,
        input_span: value.span(),
    }
}

/// Replace values that have no direct representation in a format with their best-effort
/// string form. Used only by relaxed serialization.
pub(crate) fn relax_value(engine_state: &EngineState, value: Value) -> Result<Value, ShellError> {
    let span = value.span();
    match value {
        Value::Error { error, .. } => Err(*error),
        Value::Closure { val, .. } => Ok(Value::string(
            val.coerce_into_string(engine_state, span)?.into_owned(),
            span,
        )),
        Value::Custom { val, .. } => {
            let type_name = val.type_name().to_owned();
            match val.to_base_value(span) {
                Ok(base) => relax_value(engine_state, base.with_span(span)),
                Err(_) => Ok(Value::string(format!("<{type_name}>"), span)),
            }
        }
        Value::Record {
            val, internal_span, ..
        } => {
            let record = val
                .into_owned()
                .into_iter()
                .map(|(key, value)| relax_value(engine_state, value).map(|value| (key, value)))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::record(Record::from_iter(record), internal_span))
        }
        Value::List {
            vals,
            internal_span,
            ..
        } => {
            let vals = vals
                .into_owned()
                .into_iter()
                .map(|value| relax_value(engine_state, value))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::list(vals, internal_span))
        }
        value => Ok(value),
    }
}

/// Replace only custom values with their base value or best-effort string form.
pub(crate) fn relax_custom_values(
    engine_state: &EngineState,
    value: Value,
) -> Result<Value, ShellError> {
    let span = value.span();
    match value {
        Value::Custom { val, .. } => {
            let type_name = val.type_name().to_owned();
            match val.to_base_value(span) {
                Ok(base) => relax_custom_values(engine_state, base.with_span(span)),
                Err(_) => Ok(Value::string(format!("<{type_name}>"), span)),
            }
        }
        Value::Record {
            val, internal_span, ..
        } => {
            let record = val
                .into_owned()
                .into_iter()
                .map(|(key, value)| {
                    relax_custom_values(engine_state, value).map(|value| (key, value))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::record(Record::from_iter(record), internal_span))
        }
        Value::List {
            vals,
            internal_span,
            ..
        } => {
            let vals = vals
                .into_owned()
                .into_iter()
                .map(|value| relax_custom_values(engine_state, value))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::list(vals, internal_span))
        }
        value => Ok(value),
    }
}

pub(crate) fn strict_check(
    format_name: &str,
    value: &Value,
    call_span: Span,
    allowed: impl Fn(&Value) -> bool,
) -> Result<(), ShellError> {
    fn check(
        format_name: &str,
        value: &Value,
        call_span: Span,
        allowed: &dyn Fn(&Value) -> bool,
    ) -> Result<(), ShellError> {
        if let Value::Error { error, .. } = value {
            return Err((**error).clone());
        }

        if !allowed(value) {
            return Err(serialization_error(
                format_name,
                value,
                call_span,
                SerializationMode::Strict,
            ));
        }

        match value {
            Value::Record { val, .. } => {
                for (_, value) in &**val {
                    check(format_name, value, call_span, allowed)?;
                }
            }
            Value::List { vals, .. } => {
                for value in vals.iter() {
                    check(format_name, value, call_span, allowed)?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    check(format_name, value, call_span, &allowed)
}
