<h1 align="center">Training Provenance Verifier</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Checks every link of a model's provenance record against the thing the link names.</strong></p>

---

## What it does

A provenance record says which dataset, code, settings, container image and base model a machine learning model came from. This tool recomputes each of those from the real thing and gives one verdict per link.

| Role | What is re-checked | Digest form |
|---|---|---|
| the model | the file or folder is re-hashed | `sha256:` or `directory_sha256:` |
| `dataset`, `base_model` | the file or folder is re-hashed | `sha256:` or `directory_sha256:` |
| `code` | the git commit, its trees and its files are read and re-hashed | `git_commit:` (also file or folder forms) |
| `configuration` | the file is re-hashed | `sha256:` |
| `container` | the image manifest is re-hashed; in an image layout folder every blob too | `sha256:` |

It also reports required roles that have no link (by default `dataset`, `code`, `configuration`), and can check an optional hash chain.

**Honest limit:** a pass shows that the named inputs exist and match. It does **not** show that training used them. It does not sign anything or check signatures.

## The gap it fills

Tools such as [atlas-cli](https://github.com/IntelLabs/atlas-cli) and [toolkit-ml-provenance](https://github.com/akiva-ai/toolkit-ml-provenance) already re-hash listed files. This tool is limited to checking each link according to its role (including git commits and container images) and judging missing required roles. The recheck of 2026-12-24 is recorded in `docs/1_Definition_v1.txt`; its confidence is medium-low.

## Use

```bash
cargo build --release
training_provenance_verifier verify --model model.bin --record provenance.json
training_provenance_verifier verify --model model.bin --record provenance.json --root ./artifacts --policy required_roles.json --format json
training_provenance_verifier explain --record provenance.json
training_provenance_verifier check_schema --record provenance.json
training_provenance_verifier fingerprint --location ./data
```

A record:

```json
{"schema_version": 1,
 "subject": {"name": "model", "digest": "sha256:<64 hex>"},
 "links": [
  {"role": "dataset", "name": "data", "digest": "directory_sha256:<64 hex>", "location": "data"},
  {"role": "code", "name": "trainer", "digest": "git_commit:<40 or 64 hex>", "location": "code"},
  {"role": "configuration", "name": "settings", "digest": "sha256:<64 hex>", "location": "config.yaml"}]}
```

in-toto version 1 statements are read too, with this tool's predicate or SLSA provenance v1 (`resolvedDependencies`, role in `annotations.role`). A folder digest is the SHA-256 of the lines `<file sha256>  <relative path>`, sorted by path.

Exit codes: `0` every link verified, `1` a finding (mismatch, missing required role, broken chain), `2` configuration or schema error, `3` unreadable input or missing evidence, `4` internal error.

The `git` program must be installed for commit checks.

## Cloud locations (optional, tested against emulators only)

```bash
cargo build --release --features cloud_storage
```

Adds `gs://`, `s3://` and `abfss://` for records, policies, models, and file or folder digests, using each platform's standard credential search. Git and container checks need a local copy. The tool only reads.

| Platform | Status |
|---|---|
| Local files | tested on Linux |
| Amazon S3 | tested against the emulator moto only; real service untested |
| Google Cloud Storage | tested against the emulator fake-gcs-server only; real service untested |
| Azure Blob Storage | tested against the emulator Azurite only; real service untested |

`STORAGE_EMULATOR_HOST` is for local emulators only: it skips the credential search and allows plain http.

A record from a stranger can name cloud addresses that would be read with your credentials. Look at it with `explain` first.

## Tests

`cargo test` runs 30 tests. `EMULATOR_TESTS=1 cargo test --all-features` runs 34 (3 need local emulators: moto on 5001, fake-gcs-server on 4443, Azurite on 10000). All passed on one Linux machine. macOS and Windows are untested.

## Documents

The seven DSPARCD documents are in `docs/`, the paper in `paper/`, the JSON schemas in `schemas/`, and the conformance cases in `conformance/`. The rules of this family are linked from `CONSTITUTION.md`.

License: Apache-2.0.
