# Review one Terraform root at a time

During an incident, an operator needs to identify the declaration that owns
a resource before choosing a target. Two environments can both define
`local_file.notes`. The address alone cannot tell the operator which to use.

## v0.2.0 · Inspect before running

- Run `tfocus -n -p sample` without credentials or an installed Terraform binary.
  Each row pairs the relative file with an address. Input order must not change the output.
- Narrow the root with `--path` and select a target with `--operation plan`.
  Reject mixed roots. Leave approval of an apply to Terraform.
- Test the boundary with two roots declaring the same address, a hidden cache,
  and an attempted non-interactive apply. No case may start an apply.
- Parse HCL blocks, including single-line declarations. Ignore examples in
  comments and heredocs. Reject malformed files before emitting any rows.

## Next · Make discovery explainable

Compare discovery with Terraform for indexed modules and generated JSON
configurations. Show skipped declarations and line numbers
before claiming complete coverage. Keep state access optional so the offline
inventory remains useful during an outage.

## Later · Close the incident

After a targeted change, offer a full plan in the same root. Require a fresh
choice and report its exit status separately. Never run a follow-up apply.
