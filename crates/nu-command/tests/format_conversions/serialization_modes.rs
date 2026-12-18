use nu_protocol::{ShellError, test_record};
use nu_test_support::prelude::*;
use rstest::rstest;

#[rstest]
#[case("json")]
#[case("nuon")]
#[case("toml")]
#[case("msgpack")]
#[case("msgpackz")]
#[case("yaml")]
#[case("yml")]
#[case("kdl")]
#[case("csv")]
#[case("tsv")]
#[case("md")]
#[case("dotenv")]
#[case("xml")]
fn strict_and_relaxed_conflict(#[case] format: &str) -> Result {
    let code = format!("{{}} | to {format} --strict --relaxed");
    let err = test().run(code).expect_shell_error()?;
    assert!(
        matches!(err, ShellError::IncompatibleParameters { .. }),
        "{err:?}"
    );
    Ok(())
}

#[rstest]
#[case("json")]
#[case("nuon")]
#[case("toml")]
#[case("msgpack")]
#[case("msgpackz")]
#[case("yaml")]
#[case("yml")]
#[case("kdl")]
fn strict_and_serialize_conflict(#[case] format: &str) -> Result {
    let code = format!("{{}} | to {format} --strict --serialize");
    let err = test().run(code).expect_shell_error()?;
    assert!(
        matches!(err, ShellError::IncompatibleParameters { .. }),
        "{err:?}"
    );
    Ok(())
}

#[rstest]
#[case("yaml", "error")]
#[case("yaml", "null")]
#[case("yml", "error")]
#[case("kdl", "error")]
#[case("kdl", "null")]
fn strict_and_non_roundtrip_conflict(#[case] format: &str, #[case] mode: &str) -> Result {
    let code = format!("{{|| 1}} | to {format} --strict --non-roundtrip {mode}");
    let err = test().run(code).expect_shell_error()?;
    assert!(
        matches!(err, ShellError::IncompatibleParameters { .. }),
        "{err:?}"
    );
    Ok(())
}

#[rstest]
#[case("yaml", "error")]
#[case("yaml", "null")]
#[case("yml", "error")]
#[case("kdl", "error")]
#[case("kdl", "null")]
fn relaxed_and_non_roundtrip_conflict(#[case] format: &str, #[case] mode: &str) -> Result {
    let code = format!("{{|| 1}} | to {format} --relaxed --non-roundtrip {mode}");
    let err = test().run(code).expect_shell_error()?;
    assert!(
        matches!(err, ShellError::IncompatibleParameters { .. }),
        "{err:?}"
    );
    Ok(())
}

#[rstest]
#[case("json")]
#[case("nuon")]
#[case("toml")]
#[case("msgpack")]
#[case("msgpackz")]
#[case("yaml")]
#[case("yml")]
#[case("kdl")]
fn legacy_serialize_matches_relaxed_for_closures(#[case] format: &str) -> Result {
    let legacy: Value = test().run(format!("{{c: {{|| 1}}}} | to {format} --serialize"))?;
    let relaxed: Value = test().run(format!("{{c: {{|| 1}}}} | to {format} --relaxed"))?;
    assert_eq!(legacy, relaxed);
    Ok(())
}

#[test]
fn json_default_keeps_existing_lossy_mappings() -> Result {
    test()
        .run("1kb | to json | from json")
        .expect_value_eq(1000)?;
    test()
        .run("1sec | to json | from json")
        .expect_value_eq(1_000_000_000i64)?;
    test()
        .run("2020-01-01 | to json | from json")
        .expect_value_eq("2020-01-01T00:00:00+00:00")?;
    test()
        .run("0x[01] | to json | from json")
        .expect_value_eq(test_value!([1]))?;
    test()
        .run("($.a) | to json | from json")
        .expect_value_eq("$.a")
}

#[test]
fn toml_default_keeps_existing_lossy_mappings() -> Result {
    test()
        .run("{a: 1kb} | to toml | from toml | get a")
        .expect_value_eq(1000)?;
    test()
        .run("{a: 1sec} | to toml | from toml | get a")
        .expect_value_eq("1000000000")?;
    test()
        .run("{a: null} | to toml | from toml | get a")
        .expect_value_eq("<Nothing>")?;
    test()
        .run("{a: 1..3} | to toml | from toml | get a")
        .expect_value_eq("<Range>")?;
    test()
        .run("{a: 0x[01]} | to toml | from toml | get a")
        .expect_value_eq(test_value!([1]))?;
    test()
        .run("{a: ($.x)} | to toml | from toml | get a")
        .expect_value_eq(test_value!(["x"]))?;
    test()
        .run("{a: ('*.rs' | into glob)} | to toml | from toml | get a")
        .expect_value_eq("*.rs")?;

    let closure: String = test().run("{a: {|| 1}} | to toml")?;
    assert_contains("closure_", closure);
    Ok(())
}

#[test]
fn yaml_and_kdl_legacy_flags_still_work() -> Result {
    let yaml_serialize: String = test().run("{|| 1} | to yaml --serialize")?;
    let yaml_relaxed: String = test().run("{|| 1} | to yaml --relaxed")?;
    let yaml_lossy: String = test().run("{|| 1} | to yaml --non-roundtrip lossy")?;
    assert_eq!(yaml_serialize, yaml_relaxed);
    assert_eq!(yaml_serialize, yaml_lossy);
    test()
        .run("{|| 1} | to yaml --non-roundtrip null")
        .expect_value_eq("null\n")?;
    test()
        .run("{|| 1} | to yaml --non-roundtrip error")
        .expect_shell_error()?;

    let kdl_serialize: String = test().run("{|| 1} | to kdl --serialize")?;
    let kdl_relaxed: String = test().run("{|| 1} | to kdl --relaxed")?;
    let kdl_lossy: String = test().run("{|| 1} | to kdl --non-roundtrip lossy")?;
    assert_eq!(kdl_serialize, kdl_relaxed);
    assert_eq!(kdl_serialize, kdl_lossy);
    test()
        .run("{|| 1} | to kdl --non-roundtrip null")
        .expect_value_eq("- #null\n")?;
    test()
        .run("{|| 1} | to kdl --non-roundtrip error")
        .expect_shell_error()?;
    Ok(())
}

#[test]
fn strict_accepts_lossless_native_values() -> Result {
    test()
        .run(
            "{a: 1, b: 2.5, c: true, d: null, e: [1, 'x']} \
             | to json --strict | from json \
             | $in == {a: 1, b: 2.5, c: true, d: null, e: [1, 'x']}",
        )
        .expect_value_eq(true)?;

    test()
        .run(
            "{a: 1, b: 1kb, c: 1sec, d: 2020-01-01, e: 1..3, f: 0x[01], g: $.a} \
             | to nuon --strict | from nuon \
             | $in == {a: 1, b: 1kb, c: 1sec, d: 2020-01-01, e: 1..3, f: 0x[01], g: $.a}",
        )
        .expect_value_eq(true)?;

    test()
        .run(
            "{a: 1, b: 2.5, c: true, d: null, e: [1, 'x'], f: 0x[01]} \
             | to msgpack --strict | from msgpack \
             | $in == {a: 1, b: 2.5, c: true, d: null, e: [1, 'x'], f: 0x[01]}",
        )
        .expect_value_eq(true)?;

    test()
        .run(
            "{a: 1, b: 2.5, c: true, d: 2020-01-01, e: [1, 2], f: {g: 'x'}} \
             | to toml --strict | from toml \
             | $in == {a: 1, b: 2.5, c: true, d: 2020-01-01, e: [1, 2], f: {g: 'x'}}",
        )
        .expect_value_eq(true)?;

    test()
        .run(
            "{a: 1, b: 1kb, c: 1sec, d: 2020-01-01, e: 1..3, f: 0x[01], g: $.a} \
             | to yaml --strict | from yaml \
             | $in == {a: 1, b: 1kb, c: 1sec, d: 2020-01-01, e: 1..3, f: 0x[01], g: $.a}",
        )
        .expect_value_eq(true)?;

    test()
        .run(
            "{a: 1, b: 1kb, c: 1sec, d: 2020-01-01, e: 1..3, f: 0x[01], g: $.a} \
             | to kdl --strict | from kdl --format jik \
             | $in == {a: 1, b: 1kb, c: 1sec, d: 2020-01-01, e: 1..3, f: 0x[01], g: $.a}",
        )
        .expect_value_eq(true)?;

    test()
        .run("[[a b]; ['x' 'y']] | to csv --strict | from csv | $in == [[a b]; ['x' 'y']]")
        .expect_value_eq(true)?;
    test()
        .run("[[a b]; ['x' 'y']] | to tsv --strict | from tsv | $in == [[a b]; ['x' 'y']]")
        .expect_value_eq(true)?;
    test()
        .run("[[a]; [x]] | to md --strict")
        .expect_value_eq("| a |\n| --- |\n| x |")?;
    test()
        .run("{A: x, B: 'two words'} | to dotenv --strict | from dotenv | $in == {A: x, B: 'two words'}")
        .expect_value_eq(true)?;
    test()
        .run(r#"'<a id="1">x</a>' | from xml | to xml --strict"#)
        .expect_value_eq(r#"<a id="1">x</a>"#)
}

#[rstest]
#[case::json_date("{d: 2020-01-01} | to json --strict")]
#[case::json_filesize("1kb | to json --strict")]
#[case::json_duration("1sec | to json --strict")]
#[case::json_range("1..3 | to json --strict")]
#[case::json_glob("('*.rs' | into glob) | to json --strict")]
#[case::json_binary("0x[01] | to json --strict")]
#[case::json_cell_path("($.a) | to json --strict")]
#[case::json_closure("{|| 1} | to json --strict")]
#[case::json_custom("('1.2.3' | into semver) | to json --strict")]
#[case::json_nonfinite("NaN | to json --strict")]
#[case::nuon_offset_seconds(
    "{d: ('2020-01-01T00:00:00+05:30:15' | into datetime)} | to nuon --strict"
)]
#[case::nuon_bc(
    "{d: ({year: -1, month: 1, day: 1, timezone: '+00:00'} | into datetime)} | to nuon --strict"
)]
#[case::nuon_glob("('*.rs' | into glob) | to nuon --strict")]
#[case::nuon_closure("{|| 1} | to nuon --strict")]
#[case::nuon_custom("('1.2.3' | into semver) | to nuon --strict")]
#[case::msgpack_date("2020-01-01 | to msgpack --strict")]
#[case::msgpack_filesize("1kb | to msgpack --strict")]
#[case::msgpack_duration("1sec | to msgpack --strict")]
#[case::msgpack_range("1..3 | to msgpack --strict")]
#[case::msgpack_glob("('*.rs' | into glob) | to msgpack --strict")]
#[case::msgpack_cell_path("($.a) | to msgpack --strict")]
#[case::msgpack_closure("{|| 1} | to msgpack --strict")]
#[case::msgpack_custom("('1.2.3' | into semver) | to msgpack --strict")]
#[case::msgpackz_date("2020-01-01 | to msgpackz --strict")]
#[case::msgpackz_closure("{|| 1} | to msgpackz --strict")]
#[case::msgpackz_custom("('1.2.3' | into semver) | to msgpackz --strict")]
#[case::toml_filesize("{a: 1kb} | to toml --strict")]
#[case::toml_duration("{a: 1sec} | to toml --strict")]
#[case::toml_nothing("{a: null} | to toml --strict")]
#[case::toml_range("{a: 1..3} | to toml --strict")]
#[case::toml_glob("{a: ('*.rs' | into glob)} | to toml --strict")]
#[case::toml_binary("{a: 0x[01]} | to toml --strict")]
#[case::toml_cell_path("{a: ($.x)} | to toml --strict")]
#[case::toml_closure("{a: {|| 1}} | to toml --strict")]
#[case::toml_custom("{a: ('1.2.3' | into semver)} | to toml --strict")]
#[case::toml_zoned_date(
    "{a: ('2025-03-29T12:33:00-04:00[America/New_York]' | into datetime)} | to toml --strict"
)]
#[case::toml_offset_seconds_date(
    "{a: ('1850-06-01T07:03:58-04:56:02' | into datetime)} | to toml --strict"
)]
#[case::toml_bc_date(
    "{a: ({year: -100, timezone: \"+02:00\"} | into datetime)} | to toml --strict"
)]
#[case::csv_missing_column(r#"[{a: "a"}, {b: "b"}] | to csv --strict"#)]
#[case::tsv_missing_column(r#"[{a: "a"}, {b: "b"}] | to tsv --strict"#)]
#[case::xml_whitespace(r#"{tag: r, attributes: {}, content: ["  "]} | to xml --strict"#)]
#[case::csv_int("[[a]; [1]] | to csv --strict")]
#[case::csv_closure("[[a]; [{|| 1}]] | to csv --strict")]
#[case::csv_custom("[[a]; [('1.2.3' | into semver)]] | to csv --strict")]
#[case::tsv_int("[[a]; [1]] | to tsv --strict")]
#[case::tsv_closure("[[a]; [{|| 1}]] | to tsv --strict")]
#[case::tsv_custom("[[a]; [('1.2.3' | into semver)]] | to tsv --strict")]
#[case::md_int("3 | to md --strict")]
#[case::md_record_int("{a: 1} | to md --strict")]
#[case::md_closure("{|| 1} | to md --strict")]
#[case::md_custom("('1.2.3' | into semver) | to md --strict")]
#[case::dotenv_int("{A: 1} | to dotenv --strict")]
#[case::dotenv_record("{A: {b: 1}} | to dotenv --strict")]
#[case::dotenv_closure("{A: {|| 1}} | to dotenv --strict")]
#[case::dotenv_custom("{A: ('1.2.3' | into semver)} | to dotenv --strict")]
#[case::xml_int_content("{tag: a content: [1]} | to xml --strict")]
#[case::xml_int_attribute("{tag: a attributes: {id: 1}} | to xml --strict")]
#[case::xml_closure("{tag: a content: [{|| 1}]} | to xml --strict")]
#[case::xml_custom("{tag: a content: [('1.2.3' | into semver)]} | to xml --strict")]
fn strict_rejects_values_that_cannot_round_trip(#[case] code: &str) -> Result {
    let err = test().run(code).expect_shell_error()?;
    assert!(
        matches!(
            err,
            ShellError::UnsupportedInput { .. } | ShellError::CantConvert { .. }
        ),
        "{err:?}"
    );
    Ok(())
}

#[test]
fn yaml_and_kdl_strict_reject_non_round_trippable_values() -> Result {
    test()
        .run("{a: {|| 1}} | to yaml --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ('1.2.3' | into semver)} | to yaml --strict")
        .expect_shell_error()?;
    test()
        .run("{a: {|| 1}} | to kdl --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ('1.2.3' | into semver)} | to kdl --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ('2025-03-29T12:33:00-04:00[America/New_York]' | into datetime)} | to kdl --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ('1850-06-01T07:03:58-04:56:02' | into datetime)} | to kdl --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ('2025-03-29T12:33:00-04:00[America/New_York]' | into datetime)} | to yaml --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ('1850-06-01T07:03:58-04:56:02' | into datetime)} | to yaml --strict")
        .expect_shell_error()?;
    test()
        .run("{a: ({year: 10000, timezone: \"+02:00\"} | into datetime)} | to yaml --strict")
        .expect_shell_error()?;
    Ok(())
}

#[test]
fn relaxed_serializes_closures_and_custom_values() -> Result {
    let expected = test_record! {
        "c" => "{|| 1}",
        "s" => "1.2.3",
    };

    test()
        .run("{c: {|| 1}, s: ('1.2.3' | into semver)} | to json --relaxed | from json")
        .expect_value_eq(expected.clone())?;
    test()
        .run("{c: {|| 1}, s: ('1.2.3' | into semver)} | to nuon --relaxed | from nuon")
        .expect_value_eq(expected.clone())?;
    test()
        .run("{c: {|| 1}, s: ('1.2.3' | into semver)} | to msgpack --relaxed | from msgpack")
        .expect_value_eq(expected.clone())?;
    test()
        .run("{c: {|| 1}, s: ('1.2.3' | into semver)} | to msgpackz --relaxed | from msgpackz")
        .expect_value_eq(expected.clone())?;
    test()
        .run("{c: {|| 1}, s: ('1.2.3' | into semver)} | to toml --relaxed | from toml")
        .expect_value_eq(expected.clone())?;
    test()
        .run("{c: {|| 1}, s: ('1.2.3' | into semver)} | to kdl --relaxed | from kdl --format jik")
        .expect_value_eq(expected.clone())?;

    test()
        .run("[[c s]; [{|| 1} ('1.2.3' | into semver)]] | to csv --relaxed | from csv | get 0")
        .expect_value_eq(expected.clone())?;
    test()
        .run("[[c s]; [{|| 1} ('1.2.3' | into semver)]] | to tsv --relaxed | from tsv | get 0")
        .expect_value_eq(expected.clone())?;
    let expected_dotenv = test_record! {
        "C" => "{|| 1}",
        "S" => "1.2.3",
    };
    test()
        .run("{C: {|| 1}, S: ('1.2.3' | into semver)} | to dotenv --relaxed | from dotenv")
        .expect_value_eq(expected_dotenv)?;

    test()
        .run("[{|| 1} ('1.2.3' | into semver)] | to md --relaxed")
        .expect_value_eq("* {|| 1}\n* 1.2.3")?;
    test()
        .run("{tag: a content: [{|| 1}, ('1.2.3' | into semver)]} | to xml --relaxed")
        .expect_value_eq("<a>{|| 1}1.2.3</a>")?;

    let yaml_custom: String = test().run("'1.2.3' | into semver | to yaml --relaxed")?;
    let yaml_string: String = test().run("'1.2.3' | to yaml")?;
    assert_eq!(yaml_custom, yaml_string);
    Ok(())
}
