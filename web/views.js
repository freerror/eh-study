import {button, el, modes, pad, studyText} from "./dom.js";
import {bulletAt, editableOutline, survey} from "./outline.js";
import {review} from "./review.js";

const guidance = {
  survey: "Write questions you’ll be able to test yourself on later.",
  reading: "Answer in your own words. Nest a bullet to connect a detail to its main idea.",
  reciting: "Rebuild the answer from memory. Your reading outline stays hidden.",
  reviewing: "Compare what you remembered with what you wrote. Record what to revisit.",
};

function shortcut(label, key, action, attrs) {
  return button([label, el("kbd", {"aria-hidden": "true"}, key)], action, attrs);
}

export function library(state, ui) {
  const count = state.targets.length;
  return el("div", {class: "page library-page"},
    el("div", {class: "hero"},
      el("p", {class: "eyebrow accent"}, "STUDY / LIBRARY"),
      el("h1", {}, "Study library"),
      el("p", {class: "lead"}, "Turn what you read into what you remember."),
    ),
    el("section", {class: "panel", "aria-labelledby": "targets-heading"},
      el("header", {class: "panel-head"},
        el("div", {class: "heading-group"}, el("h2", {id: "targets-heading"}, "Study targets"), el("span", {class: "chip"}, pad(count))),
        el("div", {class: "toolbar"},
          shortcut("Refresh", "R", ui.library, {"data-focus": "refresh"}),
          shortcut("New target", "N", ui.create, {class: "primary", "data-focus": "new"}),
        ),
      ),
      state.draft ? el("div", {class: "new-target"}, targetEditor(state.draft, ui)) : null,
      count ? el("ul", {class: "target-list"}, state.targets.map((target, index) => targetRow(target, index, {state, ui})))
        : el("p", {class: "empty library-empty"}, "No targets yet. Create one for a book, article, or idea you want to study."),
    ),
    el("div", {class: "method", "aria-label": "Four steps"}, modes.map((mode, index) =>
      el("div", {}, el("span", {class: "rank"}, pad(index + 1)), el("strong", {}, mode.name), el("span", {class: "muted"}, mode.detail)),
    )),
  );
}

function targetEditor(draft, ui) {
  const creating = draft.action.type === "create";
  const notes = el("textarea", {
    id: "source-notes", "data-draft": true, rows: creating ? 3 : 8,
    placeholder: "Author, link, pages or other Markdown", oninput: event => { draft.text = event.target.value; },
  });
  notes.value = draft.text;
  return el("form", {class: "inline-editor", onsubmit: event => { event.preventDefault(); ui.save(); }},
    creating ? el("input", {
      "aria-label": "Target title", placeholder: "Target title", autocomplete: "off", "data-draft": true,
      value: draft.title, oninput: event => { draft.title = event.target.value; },
    }) : null,
    el("label", {for: "source-notes"}, "Source notes (optional)"), notes,
    el("div", {class: "editor-actions"},
      el("button", {class: "primary", type: "submit"}, creating ? "Create target" : "Save source"),
      button("Cancel", ui.cancel),
    ),
  );
}

function sourceNotes(target, ui) {
  return el("details", {class: "source panel"},
    el("summary", {"data-focus": "source"}, "Source notes"),
    el("p", {}, target.source || "No source notes yet."),
    button("Edit source", ui.editSource, {class: "quiet"}),
  );
}

function targetRow(target, index, {state, ui}) {
  const date = /^(\d{4})(\d{2})(\d{2})T/.exec(target.name)?.slice(1).join("-") ?? "";
  return el("li", {}, button([
    el("span", {class: "rank", "aria-hidden": "true"}, pad(index + 1)),
    el("span", {class: "target-title"}, studyText(target.title ?? target.name)),
    el("span", {class: "target-date"}, date), el("span", {"aria-hidden": "true"}, "↗"),
  ], () => ui.open(target.name), {class: "target-row", "data-active": String(state.libraryIndex === index), "data-focus": `target-${index}`}));
}

export function workspace(state, ui) {
  const {target, selection} = state;
  if (state.draft?.action.type === "source") {
    return el("div", {class: "page library-page"}, el("h1", {}, studyText(target.title)), targetEditor(state.draft, ui));
  }
  const mode = modes.find(mode => mode.id === target.phase);
  const question = target.questions.find(question => question.index === selection?.index);
  const progress = target.session && ["reciting", "reviewing"].includes(mode.id);
  return el("div", {class: "page study-page", "data-phase": mode.id},
    el("div", {class: "study-hero"},
      el("div", {class: "heading-group"}, button("← Library", ui.library, {class: "quiet", "data-focus": "back"}), el("span", {class: "eyebrow"}, "STUDY TARGET")),
      el("h1", {}, studyText(target.title)),
      sourceNotes(target, ui),
      modeNav(state, ui),
    ),
    el("div", {class: "study-grid"}, questionRail(state, ui),
      el("section", {class: "panel study-panel", "aria-labelledby": "phase-title"},
        el("header", {class: "study-panel-head"},
          el("div", {class: "heading-group"}, el("h2", {id: "phase-title"}, mode.name),
            progress ? el("span", {class: "chip phase-chip"}, `Session ${target.session}`) : null),
          el("p", {class: "muted"}, guidance[mode.id]), toolbar(state, question, ui),
        ),
        el("div", {class: "panel-body"}, body(state, question, ui)),
      ),
    ),
    keyGuide(state),
  );
}

function modeNav(state, ui) {
  return el("nav", {class: "modes", "aria-label": "Study modes"}, modes.map((mode, index) =>
    button([el("span", {class: "mode-number"}, pad(index + 1)), el("span", {class: "mode-name"}, mode.name),
      el("span", {class: "mode-detail"}, mode.detail)], () => ui.mode(mode.id), {
      class: "mode-tab", "aria-current": state.target.phase === mode.id ? "step" : null,
      "data-focus": `mode-${mode.id}`, "aria-label": mode.name,
    }),
  ));
}

function questionRail(state, ui) {
  const questions = state.target.questions;
  return el("aside", {class: "panel question-rail", "aria-label": "Question index"},
    el("div", {class: "rail-head"}, el("span", {class: "eyebrow"}, "QUESTIONS"), el("span", {class: "chip"}, pad(questions.length))),
    questions.length ? el("ol", {}, questions.map((question, position) => railRow(question, position, {state, ui})))
      : el("p", {class: "muted rail-empty"}, "No questions yet."),
  );
}

function railRow(question, position, {state, ui}) {
  const index = question.index;
  return el("li", {}, button([el("span", {class: "rank", "aria-hidden": "true"}, pad(position + 1)), el("span", {}, studyText(question.prompt))],
    () => ui.select({index, path: []}), {
      "aria-current": state.selection?.index === index ? "true" : null, "data-focus": `question-${index}`,
    }));
}

function toolbar(state, question, ui) {
  const phase = state.target.phase;
  const selected = !!state.selection;
  const bullet = !!state.selection?.path.length;
  const surveyMode = phase === "survey";
  const outlines = phase === "reading" || phase === "reciting";
  const editing = [
    surveyMode || outlines ? shortcut(surveyMode ? "Add question" : "Add bullet", "A", () => ui.edit("add"), {disabled: outlines && !selected, "data-focus": "add"}) : null,
    outlines ? shortcut("Add child", "N", () => ui.edit("child"), {disabled: !bullet, "data-focus": "child"}) : null,
    surveyMode || outlines ? shortcut("Edit", "E", () => ui.edit("replace"), {disabled: surveyMode ? !selected : !bullet, "data-focus": "edit"}) : null,
    phase === "reciting" ? shortcut("Personal insight", "P", ui.toggleInsight, {
      disabled: !bullet, "data-focus": "insight", "aria-pressed": String(bullet && bulletAt(question, state.selection.path).insight),
      title: "Mark or unmark your own idea. This bullet is excluded from recall similarity.",
    }) : null,
    surveyMode || outlines ? shortcut("Delete", "D", ui.remove, {class: "delete", disabled: surveyMode ? !selected : !bullet, "data-focus": "delete"}) : null,
  ];
  return el("div", {class: "toolbar study-tools"}, editing, next(phase, ui));
}

function next(phase, ui) {
  const options = {
    survey: ["Begin reading", "R", () => ui.mode("reading")],
    reading: ["Start recall", "S", () => ui.change({type: "start"})],
    reciting: ["Finish recall", "F", () => ui.change({type: "finish"})],
    reviewing: ["Finish session", "S", () => ui.change({type: "start"})],
  };
  return shortcut(...options[phase], {class: "primary next", "data-focus": "next"});
}

function body(state, question, ui) {
  if (state.target.phase === "reviewing") return review(question, ui);
  if (state.target.phase === "survey") return survey(state, ui);
  return editableOutline(question, state, ui);
}

function keyGuide(state) {
  const modeHelp = state.modePicker ? "Choose 1–4: Survey / Read / Recite / Review. Escape cancels." : "↑ ↓ / J K · select   ← → / H L · modes   M then 1–4 · jump to mode   Esc · library";
  return el("p", {class: "key-guide", role: "status"}, modeHelp);
}
