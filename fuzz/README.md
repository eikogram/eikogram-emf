# Fuzz targets

The engine's `parse`, `parse_records`, `parse_exact`, `parse_structured` and
`roundtrip` targets exercise the core parser. The gem's former
`emf-rs/fuzz` targets share this workspace under the following names.

| Gem target | Engine target | Coverage |
| --- | --- | --- |
| `parse` | `model_parse` | Format detection, EMF, WMF and EMF+ model parsing |
| `serialize` | `serialize` | Byte preservation and stable re-encoding |
| `ffi` | `ffi` | Snapshot ABI handles, errors and buffer lifetimes |
| `dib` | `dib` | Published DIB decoder and serializer |
| `png` | `png` | Published PNG decoder, pixel surface and encoder |

`seeds.json` preserves the gem's paths, target names and checksums.
`seeds.py` resolves `spec/fixtures/` under `crates/eikogram-emf/tests/`
and `emf-rs/fuzz/seeds/` under `fuzz/seeds/`. It checks the model's fixture
manifest and materializes all 263 inputs for each of the three metafile
targets. The bitmap targets use the DIB payloads and emitted or embedded
PNGs in `fuzz/seeds/capture/`.

Run the stable replay and Python checks from the repository root.
The replay also tests deterministic truncations and record-field mutations.

```sh
python3 -m unittest discover -s fuzz/tests -v
```

To run one migrated target with instrumentation, select nightly Rust and
run these commands from the repository root.

```sh
cargo install cargo-fuzz --locked
python3 fuzz/seeds.py --corpus fuzz/corpus
cargo fuzz build --fuzz-dir fuzz model_parse
python3 fuzz/run.py model_parse --seconds 30
```

The runner records the toolchain, seed count, limits and exit status in
`fuzz/reports/` and saves failures under `fuzz/artifacts/`.
