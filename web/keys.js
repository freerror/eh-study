import {modes} from "./dom.js";

export function bindKeys(state, ui) {
  document.addEventListener("keydown", event => {
    if (event.defaultPrevented || event.isComposing || event.key === "Dead") return;
    const key = event.key.toLowerCase();
    const save = (event.ctrlKey || event.metaKey) && key === "s";
    const work = editingKey(event, {state, ui, key, save}) ?? commandKey(event, {state, ui, key});
    if (!work) return;
    event.preventDefault();
    work();
  });
}

function editingKey(event, {state, ui, key, save}) {
  const target = event.target;
  if (state.draft && target.matches?.("[data-draft]")) {
    if (key === "escape" || (event.ctrlKey && key === "g")) return ui.cancel;
    if (save || (key === "enter" && !event.shiftKey && target.id !== "source-notes")) return ui.save;
  }
  if (target.id === "review-notes") {
    if (key === "escape") return () => { target.blur(); ui.flushNotes(); };
    if (save) return ui.flushNotes;
  }
  return null;
}

function commandKey(event, {state, ui, key}) {
  if (event.target.matches?.("input, textarea, select, [contenteditable]")) return null;
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return null;
  if (state.draft) return key === "escape" ? ui.cancel : null;
  const step = {arrowup: -1, k: -1, arrowdown: 1, j: 1}[key];
  if (!state.target) {
    if (step) return () => ui.step(step);
    if (key === "enter" && !event.target.closest?.("button, a")) return ui.openSelected;
    return {n: ui.create, r: ui.library}[key];
  }
  if (state.modePicker) return pickerKey(key, ui);
  if (step) return () => ui.step(step);
  return studyKey(key, {state, ui});
}

function pickerKey(key, ui) {
  if (key === "escape" || key === "m") return ui.toggleModePicker;
  return /^[1-4]$/.test(key) ? () => ui.mode(modes[Number(key) - 1].id) : null;
}

function studyKey(key, {state, ui}) {
  const phase = state.target.phase;
  const common = {escape: ui.library, m: ui.toggleModePicker, arrowleft: () => ui.stepMode(-1), arrowright: () => ui.stepMode(1)};
  if (key === "h") return common.arrowleft;
  if (key === "l") return common.arrowright;
  if (common[key]) return common[key];
  if (phase === "reviewing") return reviewKey(key, ui);
  const edit = {a: () => ui.edit("add"), e: () => ui.edit("replace"), d: ui.remove, n: () => ui.edit("child")};
  if (phase === "survey" && key === "r") return () => ui.mode("reading");
  if (phase === "reading" && key === "s") return () => ui.change({type: "start"});
  if (phase === "reciting" && key === "p") return ui.toggleInsight;
  if (phase === "reciting" && key === "f") return () => ui.change({type: "finish"});
  return edit[key];
}

function reviewKey(key, ui) {
  if (/^[1-5]$/.test(key)) return () => ui.rate(Number(key));
  if (key === "s") return () => ui.change({type: "start"});
  if (key === "n") return () => document.getElementById("review-notes")?.focus();
  return null;
}
