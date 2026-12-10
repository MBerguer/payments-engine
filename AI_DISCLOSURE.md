# AI Usage Disclosure

This solution was developed with AI assistance from Kiro (powered by Claude)
and OpenAI Codex. Kiro helped with the initial design and implementation.
Codex reviewed the implementation and, at my request, corrected the locked
account chargeback edge case, guarded the derived account total against
overflow, and updated the README and tests. I am responsible for understanding
and explaining the final code and its trade-offs in the interview.

## Transcript status

The Kiro material in `sessions_transcript.md` is a summary I made with
“summarize our conversation so far,” not a complete raw transcript. The
original prompts and outputs are not available to include. The bracketed
entries mark omitted Kiro outputs; they are not presented as verbatim text.
The Codex review and correction work is summarized there. The assessment asks for full
prompts and outputs, so the available Kiro summary does not meet that
requirement.

## How the work was split

- **Me:** the constraints (simplicity first, minimal comments), the final
  call on design decisions, and responsibility for understanding the code.
- **Kiro:** proposing design options, drafting the initial implementation and
  tests, and auditing that draft for spec ambiguities and bugs.
- **OpenAI Codex:** reviewing the submitted code, finding two edge cases,
  applying the requested fixes, updating the tests and documentation, and
  running the final checks recorded in the transcript.

## Design decisions and who made them

| Decision | How it came up | Final call |
|---|---|---|
| `rust_decimal` for money | Assistant proposed over f64 and hand-rolled fixed-point | Me |
| Disputes apply to deposits only | Assistant argued: chargeback decreases `total`; reversing a withdrawal would increase it | Me |
| Locked account ignores all activity | Assistant proposed, matching frozen bank account behavior | Me |
| Client record created by any valid deposit/withdrawal | Assistant flagged the ambiguity in "If a client doesn't exist create a new record" | Me — literal spec reading |
| Duplicate tx IDs ignored | Assistant's audit finding: `insert` was overwriting, allowing double-credit | Me |
| Minimal comments, three flat modules, no abstractions | My constraint from the start | Me |
| Non-positive amounts rejected; balance arithmetic checked against overflow | Assistant found via adversarial sweep with hostile inputs | Me |
| Locked accounts ignore later chargebacks for other pending disputes | Codex found the missing locked check | Me — requested the correction |
| Deposits that overflow `available + held` are ignored | Codex found the unchecked derived total | Me — requested the correction |

The assumptions are documented in the README. Before submission, I will review
the final changes and make sure I can explain the code and trade-offs.
