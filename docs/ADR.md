# Architecture Decision Records

## Maintaining Decision Records

- *Decided*: ADRs use short level-two headings as record IDs and state decisions in plain, active-voice, present-tense declarative bullets.
- *Decided*: Each bullet starts with `*Proposed*` for an open choice, `*Decided*` for an agreed rule, `*Done*` for a rule verified in code, or `*Fact*` for a fact.
- *Decided*: ADRs state the rule, not the rollout or verification evidence. Humans review routine decision edits.

## Platforms

- *Proposed*: The project chooses supported platforms separately from the MVP framework.
- *Decided*: The MVP uses Rust and a widely used terminal UI framework.
- *Decided*: The app separates study operations and storage from the terminal UI so additional clients can use the same core.
- *Done*: The browser client uses a loopback-only Bun server to call the Rust study core and read and write the same Markdown library as the terminal client.

## Study content

- *Decided*: The MVP supports Markdown headings and nested bullets and excludes drawings and diagrams.
- *Decided*: The project defers broader Markdown support and library selection until after the early MVP.

## Survey, question, and read

- *Decided*: The learner starts with a study target. The app prompts the learner for questions during survey and lets the learner move on when ready.
- *Decided*: The app prompts the learner for answer bullets for each question during reading.
- *Decided*: The terminal app shows questions and entry answers in a continuous, scrollable view. The browser app keeps a question index beside the selected answer.

## Revisiting study phases

- *Decided*: The learner can revisit any phase of a study session on the same target, including returning to survey to add questions or to reading to continue taking notes.

## Recite

- *Decided*: The learner can start recitation from the UI. The app shows each question prominently and hides all entry answers. The learner builds a recall outline below each question using the same bullet shortcuts as in Reading. The app displays each legacy free-text recall as one editable bullet.

## Review

- *Decided*: The learner can end recitation and review one question at a time.
- *Decided*: The app distinguishes entry answers from recited answers. The browser app places them side by side when space allows.
- *Decided*: The app offers a slider-style rating from 1 to 5, where 5 means satisfied, and a clearly labeled field for mistakes or points to revisit.
- *Decided*: The app shows one color-coded advisory indicator for simple similarity between entry and recited answers. The learner sets the rating independently of the indicator.

## Plain-text storage

- *Decided*: The app saves study data as plain text, debounces automatic saves, and keeps writes off the UI update path.
- *Decided*: The app gives each target its own directory with an independent creation timestamp and a short, human-readable slug, for example `20261130T1622_RadSecProxy_design_we_use`.
- *Decided*: The app stores all questions and entry answers in one Markdown file. The filename uses its first-save timestamp and the target slug, for example `20261130T1625_Questions_Entry_RadSecProxy_design_we_use.md`.
- *Decided*: The app stores each recite session in its own Markdown file. The filename uses its first-save timestamp and the target slug, for example `20261130T1722_Questions_Recite_RadSecProxy_design_we_use.md`. The app keeps earlier sessions when the learner starts a new one.
