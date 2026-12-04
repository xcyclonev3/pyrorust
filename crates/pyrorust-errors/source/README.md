# RPC error tables

Copied verbatim from pyrofork `compiler/errors/` (commit `5e4788f8`): `source/*.tsv` (one file per
error code: id, description) and `class_names.tsv` (explicit names for ids that exist under several codes).
`build.rs` turns them into `RpcErrorKind` with pyrofork's class names.
