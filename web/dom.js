export const modes = [
  {id: "survey", name: "Survey", detail: "Frame the questions"},
  {id: "reading", name: "Read", detail: "Build the outline"},
  {id: "reciting", name: "Recite", detail: "Recall from memory"},
  {id: "reviewing", name: "Review", detail: "Compare and reflect"},
];

export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else if (value !== false && value != null) node.setAttribute(key, value === true ? "" : value);
  }
  node.append(...children.flat().filter(child => child != null));
  return node;
}

export function button(label, click, attrs = {}) {
  return el("button", {type: "button", onclick: click, ...attrs}, label);
}

export function pad(n) { return String(n).padStart(2, "0"); }
export function rowKey({index, path}) { return `${index}:${path.join(".")}`; }
export function same(a, b) { return a != null && b != null && rowKey(a) === rowKey(b); }

export function editor(draft, ui) {
  const multiline = draft.action.type.endsWith("bullet");
  const field = el(multiline ? "textarea" : "input", {
    "aria-label": draft.label, placeholder: draft.label, rows: multiline ? 2 : undefined,
    "data-draft": true, autocomplete: "off", oninput: event => { draft.text = event.target.value; },
  });
  field.value = draft.text;
  return el("form", {class: "inline-editor", onsubmit: event => { event.preventDefault(); ui.save(); }},
    field, el("div", {class: "editor-actions"},
      el("button", {class: "primary", type: "submit"}, "Save"),
      button("Cancel", ui.cancel),
    ));
}

// Match the terminal’s lightweight ATX headings without interpreting user text as HTML.
export function studyText(text) {
  return text.split("\n").map(line => {
    const heading = /^ {0,3}(#{1,6})(?:[ \t]+(.*)|$)/.exec(line);
    if (!heading) return el("span", {class: "text-line"}, line);
    const content = (heading[2] ?? "").replace(/(?:^|[ \t]+)#+[ \t]*$/, "").trim();
    return el("span", {class: "text-line", "data-heading": heading[1].length}, content);
  });
}

export function scoreLabel(score) {
  if (score == null) return "Not comparable (missing words)";
  const level = score >= 70 ? "High" : score >= 35 ? "Moderate" : "Low";
  return `${level} (${score}%)`;
}
