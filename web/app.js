import {modes, rowKey, same} from "./dom.js";
import {bindKeys} from "./keys.js";
import {bulletAt, rows} from "./outline.js";
import {library, workspace} from "./views.js";

const main = document.getElementById("workspace");
const status = document.getElementById("status");
const error = document.getElementById("error");
const saved = location.protocol === "https:" ? "Saved on server" : "Saved on device";
const state = {targets: [], target: null, selection: null, draft: null, libraryIndex: 0, modePicker: false};
let busy = false;
let pendingNote = null;
let savingNotes = null;
let noteTimer;

function notice(text, problem = "") {
  status.textContent = text;
  status.dataset.state = problem ? "error" : text.startsWith("Saved") ? "saved" : "idle";
  error.textContent = problem;
  error.hidden = !problem;
}

function draw(focus) {
  const previous = document.activeElement?.dataset;
  const sourceOpen = state.target && main.querySelector(`[data-phase="${state.target.phase}"] .source[open]`);
  main.replaceChildren(state.target ? workspace(state, ui) : library(state, ui));
  const source = main.querySelector(".source");
  if (source && (sourceOpen || focus === "source")) source.open = true;
  const row = state.selection && rowKey(state.selection);
  const find = (kind, value) => value == null ? null : main.querySelector(`[data-${kind}="${CSS.escape(value)}"]`);
  const field = main.querySelector("[data-draft]");
  const selected = find("row", row) ?? find("focus", `question-${state.selection?.index}`);
  const next = field ?? (focus === "row" ? selected : find("focus", focus ?? previous?.focus) ?? find("row", previous?.row));
  next?.focus({preventScroll: focus == null && !field});
  if (field) field.selectionStart = field.selectionEnd = field.value.length;
}

async function request(message) {
  const response = await fetch("/api", {
    method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(message),
  });
  if (response.status === 401) throw new Error("Sign in again to access this study library.");
  const data = await response.json();
  if (!response.ok) throw new Error(data.error ?? "The study request failed.");
  return data;
}

function setTarget(target, selection) {
  state.target = target;
  const available = rows(target);
  state.selection = available.find(row => same(row, selection)) ?? available[0] ?? null;
  state.modePicker = false;
  const url = new URL(location.href);
  if (url.searchParams.get("target") !== target.name) {
    url.searchParams.set("target", target.name);
    history.replaceState(null, "", url);
  }
}

async function run(work) {
  if (busy) return;
  busy = true;
  const fields = main.querySelectorAll("[data-draft], #review-notes");
  for (const field of fields) field.readOnly = true;
  try {
    if (await flushNotes()) await work();
  } catch (problem) {
    notice("Action failed", problem.message);
  } finally {
    for (const field of fields) field.readOnly = false;
    busy = false;
    // If a save failed, show the draft and let the user correct or copy it.
    if (state.draft && !error.hidden) main.querySelector("[data-draft]")?.focus();
  }
}

function canLeave() {
  if (!state.draft) return true;
  notice("Draft not saved", "Save or cancel your draft first.");
  main.querySelector("[data-draft]")?.focus();
  return false;
}

function libraryPage() {
  if (!canLeave()) return;
  return run(async () => {
    notice("Loading library…");
    const {targets} = await request({kind: "library"});
    state.libraryIndex = Math.max(0, targets.findIndex(target => target.name === state.target?.name));
    state.targets = targets;
    const hadTarget = !!state.target;
    state.target = null;
    state.selection = null;
    const url = new URL(location.href);
    url.searchParams.delete("target");
    history.replaceState(null, "", url);
    notice("Study library");
    draw(hadTarget ? `target-${state.libraryIndex}` : undefined);
  });
}

function open(name) {
  if (!canLeave()) return;
  return run(async () => {
    notice("Opening target…");
    setTarget(await request({kind: "open", name}));
    notice(saved);
    draw("row");
    window.scrollTo(0, 0);
  });
}

function changeRequest(action) {
  const {name, revision} = state.target;
  return request({kind: "change", name, revision, action});
}

function change(action, options = {}) {
  if (!options.editor && !canLeave()) return;
  return run(async () => {
    const oldSelection = state.selection;
    const previousMode = state.target.phase;
    notice("Saving…");
    const target = await changeRequest(action);
    const sameMode = previousMode === target.phase;
    setTarget(target, nextSelection(target, {sameMode, oldSelection}, options));
    if (options.editor) state.draft = null;
    notice(saved);
    draw(options.focus ?? (options.editor || options.position != null ? "row" : undefined));
  });
}

function nextSelection(target, {sameMode, oldSelection}, {row, position}) {
  if (!sameMode) return null;
  if (position == null) return row ?? oldSelection;
  const available = rows(target);
  return available[clamp(position, available.length)];
}

function select(row, focus) {
  if (!canLeave()) return;
  return run(() => {
    state.selection = row;
    draw(focus);
  });
}

function step(direction) {
  if (!state.target) {
    state.libraryIndex = clamp(state.libraryIndex + direction, state.targets.length);
    draw(`target-${state.libraryIndex}`);
    return;
  }
  const list = rows(state.target);
  const position = list.findIndex(row => same(row, state.selection));
  if (list.length) select(list[clamp(position + direction, list.length)], "row");
}

function clamp(position, length) { return Math.max(0, Math.min(position, length - 1)); }

function create() {
  if (busy || !canLeave()) return;
  state.draft = {title: "", text: "", action: {type: "create"}};
  notice("Draft not saved");
  draw();
}

function editSource() {
  if (!canLeave()) return;
  return run(() => {
    state.draft = {action: {type: "source"}, text: state.target.source};
    notice("Draft not saved");
    draw();
  });
}

function edit(intent) {
  if (busy || !canLeave()) return;
  const selection = state.selection;
  const question = state.target.questions.find(q => q.index === selection?.index);
  const draft = state.target.phase === "survey" ? questionDraft(intent, question) : bulletDraft(intent, {question, selection});
  if (!draft) return;
  state.draft = draft;
  notice("Draft not saved");
  draw();
}

function questionDraft(intent, question) {
  if (intent === "add") {
    const after = question?.index ?? null;
    return {action: {type: "insert_question", after}, row: {index: (after ?? -1) + 1, path: []}, label: "New question", text: ""};
  }
  if (intent === "replace" && question) {
    const index = question.index;
    return {action: {type: "edit_question", index}, row: {index, path: []}, label: "Edit question", text: question.prompt};
  }
}

function bulletDraft(intent, {question, selection}) {
  if (!question || (intent !== "add" && !selection.path.length)) return;
  const {index, path} = selection;
  const bullet = bulletAt(question, path);
  if (intent === "replace") return {action: {type: "edit_bullet", index, path}, row: selection, label: "Edit bullet", text: bullet.text};
  const next = (intent === "child" || !path.length) ? [...path, 0] : [...path.slice(0, -1), path.at(-1) + 1];
  return {action: {type: "insert_bullet", index, path: next}, row: {index, path: next}, label: "New bullet", text: ""};
}

function toggleInsight() {
  if (state.target.phase !== "reciting" || !state.selection?.path.length) return;
  const {index, path} = state.selection;
  return change({type: "toggle_insight", index, path});
}

function remove() {
  if (busy || !canLeave() || !state.selection) return;
  const {index, path} = state.selection;
  const survey = state.target.phase === "survey";
  if (!survey && !path.length) return;
  const prompt = survey ? "Delete this question and remove it from study and review?" : "Delete this bullet and its children?";
  if (!confirm(prompt)) return;
  const position = rows(state.target).findIndex(row => same(row, state.selection));
  change(survey ? {type: "delete_question", index} : {type: "delete_bullet", index, path}, {position});
}

function save() {
  const draft = state.draft;
  if (!draft) return;
  if (draft.action.type !== "create") {
    const focus = draft.action.type === "source" ? "source" : "row";
    return change({...draft.action, text: draft.text}, {editor: true, row: draft.row, focus});
  }
  return run(async () => {
    notice("Saving…");
    setTarget(await request({kind: "create", title: draft.title, source: draft.text}));
    state.draft = null;
    notice(saved);
    draw("add");
  });
}

function cancel() {
  if (busy || !state.draft) return;
  const source = state.draft.action.type === "source";
  state.draft = null;
  notice(state.target ? saved : "Study library");
  draw(source ? "source" : state.selection ? "row" : state.target ? "add" : "new");
}

function mode(phase) {
  if (phase === state.target.phase) {
    if (state.modePicker) toggleModePicker();
    return;
  }
  return change({type: "mode", phase}, {focus: phase === "reading" ? "row" : `mode-${phase}`});
}

function stepMode(direction) {
  const index = modes.findIndex(mode => mode.id === state.target.phase);
  const next = modes[index + direction];
  if (next) mode(next.id);
}

function toggleModePicker() {
  if (busy || !canLeave()) return;
  state.modePicker = !state.modePicker;
  draw();
}

function note(index, text) {
  pendingNote = {type: "notes", index, text};
  clearTimeout(noteTimer);
  noteTimer = setTimeout(flushNotes, 350);
  notice("Notes not yet saved");
}

async function flushNotes() {
  clearTimeout(noteTimer);
  while (pendingNote) {
    savingNotes ??= persistNote(pendingNote).finally(() => { savingNotes = null; });
    if (!await savingNotes) return false;
  }
  return true;
}

async function persistNote(note) {
  notice("Saving notes…");
  try {
    state.target = await changeRequest(note);
    if (pendingNote === note) pendingNote = null;
    notice(pendingNote ? "Notes not yet saved" : saved);
    return true;
  } catch (problem) {
    notice("Notes not saved", problem.message);
    return false;
  }
}

const ui = {
  library: libraryPage, open, create, step, select, save, cancel, edit, editSource, toggleInsight, remove, change, mode, stepMode, toggleModePicker, note, flushNotes,
  openSelected: () => state.targets[state.libraryIndex] && open(state.targets[state.libraryIndex].name),
  rate: value => state.selection && change({type: "rate", index: state.selection.index, value}),
};

window.addEventListener("beforeunload", event => {
  if (!state.draft && !pendingNote) return;
  event.preventDefault();
  event.returnValue = true;
});
document.getElementById("library").addEventListener("click", libraryPage);
bindKeys(state, ui);
const restored = new URLSearchParams(location.search).get("target");
if (restored) await open(restored);
if (!state.target) {
  const failedOpen = restored && error.textContent;
  await libraryPage();
  if (failedOpen && error.hidden) notice("Could not reopen target", failedOpen);
  if (main.querySelector(".loading")) draw();
}
