# AVID Core audit loop

Use this sequence when an owner requests both Gemini and Copilot for a code
change or release. Codex runs the two audits separately so Copilot sees the
source after Codex has assessed Gemini's findings. Each audit is diagnostic.
The [release procedure](RELEASING.md) governs publication.

## Review scope

| Area | Evidence to examine |
| --- | --- |
| Security | Trace untrusted media, paths and model bytes through validation and file operations. Check native codec isolation, cancellation, release inputs, dependency provenance and preservation of authenticated update checks. |
| Memory safety | Check Rust `unsafe` blocks and C, Swift and JNI boundaries for pointer lifetimes, lengths, integer conversion, ownership, concurrent access, unwind handling and cleanup. Account for early failures and cancellation. |
| Performance | Look for repeated I/O and allocations, unbounded buffers, retained frames and unnecessary copies. Use representative inputs to measure elapsed time and peak memory against a baseline when making performance claims. |
| Platform fit and finish | Check target ABI, OS and SDK minima, Unicode and locale behavior, error and cancellation behavior, library linkage, decoded output and package contents on the target. Record physical-device, simulator and cross-build results individually. |

## Sequence

1. **Codex prepares the candidate.** Capture the starting HEAD, a unique task
   ID, the original requirements and pre-existing working-tree changes before
   editing. Keep that record outside the repository. Review the code and run
   the applicable [verification commands](TESTING.md). Keep unrelated local
   files, credentials, build output and private reports out of the candidate.
2. **Gemini reviews the code.** Use the installed runner with a fresh
   Antigravity session, the `gemini` profile and cross-provider fallback
   disabled. Gemini 4 Neon High is selected first. The runner may try Gemini 4
   Hydrogen High once after a confirmed model-specific access, quota or
   capacity rejection. Preserve inherited CLI permissions and use the runner's
   read-only review controls.
3. **Codex assesses and fixes.** Read `result.json` and `review.md` in the
   returned run directory. Check the baseline, task ID, tested snapshot hash,
   coverage, actual tests, selected model and any provider-reported identity.
   Preserve findings even if the report is incomplete. Verify each finding
   against the code, fix substantiated issues, record the disposition of the
   others and rerun affected checks.
4. **Copilot reviews the updated code.** Use the same baseline, task ID,
   requirements and state directory with a fresh snapshot. The installed
   policy orders Copilot Fusion Standard, MAI Code 2 Max, Claude Sonnet 5.5 and
   Grok 4.7. Fusion submits source only with verified exclusion of Gemini 3.8
   Flash. Otherwise the runner starts with MAI Code 2 Max. Further model
   fallback requires an explicit model rejection. Record the actual model
   from the required backend attribution.
5. **Codex finishes verification.** Assess the Copilot report as in step 3.
   Recheck the final diff, build and test the exact release candidate, and
   record the final source identity separately from each audited hash. A
   follow-up audit needs a concrete reason, such as a complex fix or an
   unresolved concern. Keep all attempts within the installed task-wide
   completed-review budget. Reports that the runner records as completed
   count toward it, including any completed partial reports.

Use code-only review paths and include the source context necessary to evaluate
the change. The scoped inline profile accepts a JSON array of exact
repository-relative paths with a 64,000-byte inline payload limit. Record the scope and any
coverage gaps. Freeze the reviewed source during each invocation. Repeat
`--test` for self-contained commands that work in the scoped copy. Run checks
that need workspace dependencies, SDKs, signing or native hardware separately.
Tests recorded as `not_run` and source-only analysis do not establish a
functional or target-platform pass.

Only the primary Codex agent invokes the runner. In this example the shell
variables point to the same repository, baseline, task record and review paths
through both stages. Change the path selection when the next review needs different context.
Use a separate audit objective file when the local requirements record contains
private context that should stay on the review host. Include the original
requirements, baseline and task ID in the reviewer-facing objective.

```sh
# Step 2
codex-review review --repo "$repo" --base "$baseline" --task-id "$task_id" \
  --requirements-file "$requirements_file" --audit-objective-file "$objective_file" \
  --review-paths-file "$review_paths_file" --inline-evidence \
  --reviewer antigravity --fallback-reviewer none --model-profile gemini

# Step 4, after Codex has assessed the Gemini findings and rerun affected checks
codex-review review --repo "$repo" --base "$baseline" --task-id "$task_id" \
  --requirements-file "$requirements_file" --audit-objective-file "$objective_file" \
  --review-paths-file "$review_paths_file" --inline-evidence \
  --reviewer copilot --fallback-reviewer none
```

Report unavailable reviews, failed checks and unresolved findings with their
scope. A successful process exit still requires an accepted report. A model
selection or backend identity that conflicts with policy invalidates the audit.
Where Gemini exposes only CLI selection, state that attribution limit. Never
use Gemini 3.8 Flash for code audits. Continue Codex verification if a provider
is unavailable, and keep commits and pushes available under repository policy.

## Tagged release

When publication is requested, prepare an unused stable tag that matches the
workspace release version. Verify the tagged workspace archive and each
attached artifact against the committed source, checksum, dependency and target
evidence. A source release can ship with verified platform packages where
available. Call out other platforms and checks in the release notes, and omit
unqualified binaries. Keep the authenticated runtime and independent FFmpeg
direct-download contracts intact. Confirm the remote tag resolves to the
verified commit and retrieve the published asset inventory.
