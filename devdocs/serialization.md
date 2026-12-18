# Serialization modes

Use `--strict` to reject unsupported types before conversion. Use `--relaxed` to allow approximations such as closure source without captured variables and custom values converted to their base representation. Commands that accept `--serialize` retain it as an alias for relaxed mode.

| Format | Strict input | Default conversions | Relaxed additions |
| --- | --- | --- | --- |
| JSON | Strings, booleans, integers, finite floats, null, lists and records | Durations and file sizes become integers, dates become strings, binary becomes an array | Closure source and custom values |
| NUON | Native values including binary, ranges and cell paths. Dates require years 0–9999 and whole-minute offsets | Globs become strings | Closure source and custom values |
| MessagePack and msgpackz | Strings, numbers, booleans, null, binary, records and lists | Timestamps lose zone information, ranges become lists | Closure source and custom values |
| TOML | Records containing strings, numbers, booleans, lists, records and fixed-offset dates with whole-minute offsets and years 1–9999 | Null and ranges become placeholders, binary becomes an array | Closure source and custom values |
| YAML and KDL | Native tagged values including globs, file sizes, durations, ranges, binary and cell paths. Dates require whole-minute offsets and no named zone | Tagged values preserve types | Equivalent to `--non-roundtrip lossy` |
| CSV and TSV | String cells with the same nonempty column list in every row | Scalars become text, missing cells become empty strings | Complex cells become expanded text |
| Markdown | Strings and lists or records containing strings | Renders values as text or tables | Closure source and custom values |
| dotenv | Records with valid keys and string values | Environment string conversions | Expanded text when conversion fails |
| XML | Element records that compare equal after parsing with default options | Accepts shorthand forms for text and elements | Converts other values to text |

Read the default KDL output with `from kdl --format jik`. Markdown input produces a syntax tree, so even strict Markdown rendering cannot reconstruct the original table. Match delimiter and header options when reading CSV or TSV.
