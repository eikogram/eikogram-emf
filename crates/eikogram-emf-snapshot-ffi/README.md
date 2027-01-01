# Eikogram EMF snapshot ABI 1

Build the shared library and Rust library from the workspace root:

```sh
cargo build -p eikogram-emf-snapshot-ffi
cargo test -p eikogram-emf-snapshot-ffi
sh crates/eikogram-emf-snapshot-ffi/tests/run-c-smoke.sh
```

The last command checks the exported symbols against [include/emf.h](include/emf.h)
and runs both C clients on Linux and macOS. The separate `eikogram-emf-ffi`
record library has incompatible signatures for `emf_parse` and `emf_serialize`.

On Apple targets the build script gives the shared library the stable install
name `@rpath/libeikogram_emf_snapshot_ffi.dylib`, preventing the build directory from changing its
identity and signature. This applies only to the cdylib; consumers may still load
the library by its installed absolute path.

ABI version 1 provides format detection, EMF and WMF parsing, record descriptor
batches, owned raw record buffers, byte-preserving serialization and owned errors.
The buffer schemas are versioned independently of the C ABI. See the
[EMF v2](snapshot-v2.md), [EMF v3](snapshot-v3.md), [nested EMF+](emf-plus-snapshot-v1.md)
and [WMF](wmf-snapshot-v1.md) formats, [WMF views](wmf-views-v1.md) and
[WMF rejection evidence](wmf-rejection-v1.md).

Input bytes may be released after parsing returns. Each returned buffer owns its
bytes and survives freeing the document. A buffer view borrows from its buffer;
an error view borrows from its error. Free each handle once using its matching
free function. Independent handles may be used concurrently; serialize access to
the same handle and never free it during a call. Passing NULL to free is safe.

Initialize structure sizes and versions as directed in the header. NULL parse
limits select core defaults; explicit zero limits mean zero. Byte/count limit
ceilings must fit the platform's `usize`; work units use `u64`. Record counts and
indices exclude the header and include EOF. Batches expose source offsets and
full record sizes, including record headers. Parsing preserves malformed tails
as diagnostics when the core can recover, and serialization retains their bytes.

Fallible exports contain Rust unwinding panics and return `EMF_INTERNAL_ERROR`.
Valid aligned caller memory and live handles remain caller responsibilities;
invalid pointers, double frees, allocator aborts, and builds using `panic=abort`
cannot be recovered. Error messages are UTF-8, capped at 512 bytes, and need not
have a terminating NUL. Error handles are optional; a failed message allocation
can leave an error with an empty message. Large byte buffers use fallible
reservations; allocating the small owning handles can still abort on exhaustion.
