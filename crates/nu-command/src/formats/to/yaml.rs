use crate::formats::{
    SerializationMode, flag_conflict, relax_custom_values, resolve_serialization_mode,
    serialization_mode_signature, strict_check,
};
use nu_engine::command_prelude::*;
use nu_heavy_utils::yaml::{NonRoundtrip, SerializeOptions};

#[derive(Clone)]
pub struct ToYamlLike(&'static str);
pub const TO_YAML: ToYamlLike = ToYamlLike("to yaml");
pub const TO_YML: ToYamlLike = ToYamlLike("to yml");

impl Command for ToYamlLike {
    fn name(&self) -> &str {
        self.0
    }

    fn signature(&self) -> Signature {
        serialization_mode_signature(Signature::build(self.name()))
            .input_output_types(vec![(Type::Any, Type::String)])
            .switch(
                "serialize",
                "Serialize nushell types that cannot be deserialized (alias for --relaxed).",
                Some('s'),
            )
            .param(
                Flag::new("non-roundtrip")
                    .arg(SyntaxShape::OneOf(vec![
                        SyntaxShape::String,
                        SyntaxShape::Nothing,
                    ]))
                    .desc("How to handle values that are non-roundtrippable.")
                    .completion(Completion::new_list(&["error", "null", "lossy"])),
            )
            .param(
                Flag::new("spec")
                    .arg(SyntaxShape::String)
                    .desc("YAML spec version ('1.1' or '1.2' (default)).")
                    .completion(Completion::new_list(&["1.1", "1.2"])),
            )
            .switch("add-directives", "Add YAML document directives.", Some('d'))
            .switch(
                "multiple",
                "Given a list, serialize a multi document stream.",
                Some('m'),
            )
            .named(
                "indent",
                SyntaxShape::Int,
                "Configure the indent.",
                Some('i'),
            )
            .param(
                Flag::new("list-indent")
                    .arg(SyntaxShape::String)
                    .desc("Nested list indentation style ('compact' (default) or 'indented')")
                    .completion(Completion::new_list(&["compact", "indented"])),
            )
            .param(
                Flag::new("quote")
                    .short('q')
                    .arg(SyntaxShape::String)
                    .desc("String quote style ('auto' (default), 'single' or 'double')")
                    .completion(Completion::new_list(&["auto", "single", "double"])),
            )
            .category(Category::Formats)
    }

    fn description(&self) -> &str {
        "Convert table into .yaml/.yml text."
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![
            Example {
                description: "Outputs a YAML string representing the contents of this table.",
                example: match self.name() {
                    "to yaml" => r#"[[foo bar]; ["1" "2"]] | to yaml"#,
                    "to yml" => r#"[[foo bar]; ["1" "2"]] | to yml"#,
                    _ => unreachable!("only implemented for `yaml` and `yml`"),
                },
                result: Some(Value::test_string("- foo: \"1\"\n  bar: \"2\"\n")),
            },
            Example {
                description: "Convert a nushell specific type into YAML.",
                example: match self.name() {
                    "to yaml" => "$.1.abc | to yaml",
                    "to yml" => "$.1.abc | to yml",
                    _ => unreachable!("only implemented for `yaml` and `yml`"),
                },
                result: Some(Value::test_string("!cell-path $.1.abc\n")),
            },
        ]
    }

    fn run(
        &self,
        engine_state: &EngineState,
        stack: &mut Stack,
        call: &Call,
        mut input: PipelineData,
    ) -> Result<PipelineData, ShellError> {
        let metadata = input
            .take_metadata()
            .unwrap_or_default()
            .with_content_type(Some(String::from("application/yaml")));
        let mut value = input.into_value(call.head)?;
        let spec = call.get_flag(engine_state, stack, "spec")?;
        let add_directives = call.has_flag(engine_state, stack, "add-directives")?;
        let multiple = call.has_flag(engine_state, stack, "multiple")?;
        let indent = call.get_flag(engine_state, stack, "indent")?;
        let list_indent_style = call.get_flag(engine_state, stack, "list-indent")?;
        let quote_style = call.get_flag(engine_state, stack, "quote")?;
        let serialize_types = call.has_flag(engine_state, stack, "serialize")?;
        let mode = resolve_serialization_mode(engine_state, stack, call, serialize_types)?;
        let relaxed_flag = call.has_flag(engine_state, stack, "relaxed")?;
        let non_roundtrip_flag =
            call.get_flag::<Spanned<Option<String>>>(engine_state, stack, "non-roundtrip")?;
        let non_roundtrip = match (mode, non_roundtrip_flag.as_ref()) {
            (SerializationMode::Strict, Some(_)) => {
                return Err(flag_conflict(call, stack, "strict", "non-roundtrip"));
            }
            (SerializationMode::Strict, None) => NonRoundtrip::Error,
            (SerializationMode::Relaxed, None) => NonRoundtrip::Lossy {
                engine_state: Box::new(engine_state.clone()),
            },
            (SerializationMode::Relaxed, Some(nr)) if nr.item.as_deref() == Some("lossy") => {
                NonRoundtrip::Lossy {
                    engine_state: Box::new(engine_state.clone()),
                }
            }
            (SerializationMode::Relaxed, Some(_)) => {
                let left = if relaxed_flag { "relaxed" } else { "serialize" };
                return Err(flag_conflict(call, stack, left, "non-roundtrip"));
            }
            (SerializationMode::Default, None) => NonRoundtrip::Error,
            (SerializationMode::Default, Some(nr)) => match nr.item.as_deref() {
                Some("error") => NonRoundtrip::Error,
                Some("lossy") => NonRoundtrip::Lossy {
                    engine_state: Box::new(engine_state.clone()),
                },
                Some("null") | None => NonRoundtrip::Null,
                Some(_) => {
                    return Err(ShellError::IncompatibleParametersSingle {
                        msg: "expected `error`, `null` or `lossy`".into(),
                        span: nr.span,
                    });
                }
            },
        };
        if matches!(&non_roundtrip, NonRoundtrip::Lossy { .. }) {
            value = relax_custom_values(engine_state, value)?;
        }
        if mode.is_strict() {
            strict_check("YAML", &value, call.head, yaml_strict_value)?;
        }

        let defaults = SerializeOptions::default();
        let options = SerializeOptions::default()
            .with_spec(spec.unwrap_or(defaults.spec))
            .with_non_roundtrip(non_roundtrip)
            .with_add_directives(add_directives)
            .with_multiple(multiple)
            .with_indent(indent.unwrap_or(defaults.indent))
            .with_list_indent_style(list_indent_style.unwrap_or(defaults.list_indent_style))
            .with_quote_style(quote_style.unwrap_or(defaults.quote_style));

        nu_heavy_utils::yaml::serialize(&value, call.head, options)
            .map(|s| PipelineData::value(Value::string(s, call.head), metadata))
    }
}

fn yaml_strict_value(value: &Value) -> bool {
    match value {
        Value::Bool { .. }
        | Value::Int { .. }
        | Value::Float { .. }
        | Value::String { .. }
        | Value::Glob { .. }
        | Value::Filesize { .. }
        | Value::Duration { .. }
        | Value::Range { .. }
        | Value::Binary { .. }
        | Value::CellPath { .. }
        | Value::Record { .. }
        | Value::List { .. }
        | Value::Nothing { .. } => true,
        Value::Date { val, .. } => {
            (0..=9999).contains(&val.parts().year)
                && val.time_zone_name().is_none()
                && val.offset().seconds() % 60 == 0
        }
        Value::Closure { .. } | Value::Error { .. } | Value::Custom { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nu_test_support::prelude::{Result, *};

    #[test]
    fn test_examples() -> Result {
        test().examples(TO_YAML)?;
        test().examples(TO_YML)?;
        Ok(())
    }

    #[test]
    fn test_content_type_metadata() -> Result {
        let code = "
            {a: 1, b: 2}
            | to yaml
            | metadata
            | get content_type
        ";

        test().run(code).expect_value_eq("application/yaml")
    }

    #[test]
    fn test_non_roundtrip_lossy_without_serialize() -> Result {
        let lossy: String = test().run("{|| 1 } | to yaml --non-roundtrip lossy")?;
        let serialize: String = test().run("{|| 1 } | to yaml --serialize")?;
        assert_eq!(lossy, serialize);

        let yml_lossy: String = test().run("{|| 1 } | to yml --non-roundtrip lossy")?;
        assert_eq!(yml_lossy, serialize);
        Ok(())
    }
}
