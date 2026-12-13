import {button, editor, el, pad, rowKey, same, studyText} from "./dom.js";

export function roots(question) { return question.entry ?? question.recall ?? []; }

export function rows(target) {
  const includeBullets = ["reading", "reciting"].includes(target.phase);
  return target.questions.flatMap(question => {
    const row = {index: question.index, path: []};
    return includeBullets ? [row, ...flatten(roots(question), row)] : [row];
  });
}

function flatten(bullets, parent) {
  return bullets.flatMap((bullet, position) => {
    const row = {index: parent.index, path: [...parent.path, position]};
    return [row, ...flatten(bullet.children, row)];
  });
}

export function bulletAt(question, path) {
  let siblings = roots(question);
  let bullet;
  for (const index of path) {
    bullet = siblings[index];
    if (!bullet) return;
    siblings = bullet.children;
  }
  return bullet;
}

export function survey(state, ui) {
  const list = el("div", {class: "questions"});
  const questions = state.target.questions;
  const draft = state.draft;
  for (let position = 0; position <= questions.length; position++) {
    if (draft?.action.type === "insert_question" && draft.row.index === position) {
      list.append(questionRow(position, editor(draft, ui)));
    }
    const question = questions[position];
    if (!question) break;
    const row = {index: question.index, path: []};
    const editing = draft?.action.type === "edit_question" && same(draft.row, row);
    const renumber = draft?.action.type === "insert_question" && draft.row.index <= position;
    list.append(questionRow(position + Number(renumber), editing ? editor(draft, ui) : selectRow(question.prompt, row, state, ui)));
  }
  if (!list.childElementCount) list.append(el("p", {class: "empty"}, "Start with one question you want to be able to answer from memory."));
  return list;
}

export function editableOutline(question, state, ui) {
  if (!question) return el("p", {class: "empty"}, "No questions in this session. Go to Read to start a fresh session.");
  const row = {index: question.index, path: []};
  const bullets = roots(question);
  return el("div", {class: "answer-editor"},
    el("h2", {class: "prompt"}, selectRow(question.prompt, row, state, ui)),
    listOutline(bullets, row, {state, ui}),
    !bullets.length && !state.draft ? el("p", {class: "empty"}, "No bullets yet. Add a bullet to start your answer.") : null,
  );
}

export function readOnlyOutline(bullets) {
  return bullets.length ? listOutline(bullets, {index: 0, path: []}) : el("p", {class: "muted"}, "No answer yet.");
}

function listOutline(bullets, parent, editing) {
  const list = el("ul", {class: "bullets"});
  const draft = editing?.state.draft;
  for (let position = 0; position <= bullets.length; position++) {
    const row = {index: parent.index, path: [...parent.path, position]};
    const here = same(draft?.row, row);
    if (here && draft.action.type === "insert_bullet") list.append(el("li", {}, editor(draft, editing.ui)));
    const bullet = bullets[position];
    if (!bullet) break;
    const content = bulletContent(bullet, row, {editing, replaces: here && draft.action.type === "edit_bullet"});
    if (bullet.insight) content.prepend(el("strong", {class: "insight-label"}, "Personal insight"));
    const children = listOutline(bullet.children, row, editing);
    list.append(el("li", {}, content, children.childElementCount ? children : null));
  }
  return list;
}

function bulletContent(bullet, row, {editing, replaces}) {
  if (!editing) return el("span", {class: "bullet-text"}, studyText(bullet.text));
  if (replaces) return editor(editing.state.draft, editing.ui);
  return selectRow(bullet.text, row, editing.state, editing.ui);
}

function questionRow(position, content) {
  return el("div", {class: "question-row"}, el("span", {class: "rank", "aria-hidden": "true"}, pad(position + 1)), content);
}

function selectRow(text, row, state, ui) {
  return button(studyText(text), () => ui.select(row), {
    class: "outline-row", "data-row": rowKey(row), "aria-pressed": String(same(row, state.selection)),
  });
}
