# Architecture Decision Records

## Maintaining Decision Records

- *Decided*: Use short level-two headings as record IDs and plain, active-voice bullets.
- *Decided*: Prefix each bullet with `*Proposed*` for open choices, `*Decided*` for agreed rules, `*Done*` for rules verified in code, or `*Fact*` for facts.
- *Decided*: Record the rule, not the rollout or verification evidence. Leave routine decision edits for human review.

## Platforms

- *Proposed*: Choose supported platforms separately from the MVP framework.
- *Decided*: Build the MVP in Rust with a widely used terminal UI framework.
- *Decided*: Keep study operations and storage separate from the terminal UI so future web and native desktop clients can use the same core. The MVP needs no network API.

## Study content

- *Decided*: Support Markdown headings and nested bullets in the MVP. Exclude drawings and diagrams.
- *Decided*: Defer broader Markdown support and library selection until after the early MVP.

## Survey, question, and read

- *Decided*: Start with a study target. Prompt for questions while the learner surveys it, then let the learner move on when ready.
- *Decided*: Prompt for answer bullets for each question while the learner reads.
- *Decided*: Show a continuous, scrollable view of questions and entry answers with clear visual hierarchy.

## Recite

- *Decided*: Let the learner start reciting from the UI. Show each question prominently, hide all entry answers, and let the learner build a recall outline with the Reading mode’s bullet shortcuts. Older free-text answers appear as one editable bullet.

## Review

- *Decided*: Let the learner end recitation and review one question at a time.
- *Decided*: Show entry answers at lower contrast and recited answers below them. Keep both readable.
- *Decided*: Offer a slider-style rating from 1 to 5, where 5 means satisfied, and a clearly labeled field for mistakes or points to revisit.
- *Decided*: Show one color-coded advisory indicator for simple similarity between entry and recited answers. Similarity does not set the learner's rating.

## Plain-text storage

- *Decided*: Save study data as plain text. Debounce automatic saves and keep writes off the UI update path.
- *Decided*: Give each target its own directory with an independent creation timestamp and a short, human-readable slug, for example `20261130T1622_RadSecProxy_design_we_use`.
- *Decided*: Store all questions and entry answers in one Markdown file. Use its first-save timestamp and the target slug, for example `20261130T1625_Questions_Entry_RadSecProxy_design_we_use.md`.
- *Decided*: Store each recite session in its own Markdown file. Use that file's first-save timestamp and the target slug, for example `20261130T1722_Questions_Recite_RadSecProxy_design_we_use.md`. Keep earlier sessions when starting a new one.
