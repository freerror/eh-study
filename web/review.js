import {button, el, scoreLabel, studyText} from "./dom.js";
import {readOnlyOutline} from "./outline.js";

export function review(question, ui) {
  if (!question) return el("p", {class: "empty"}, "No questions in this session. Start a fresh recall to review them.");
  const saved = question.review;
  return el("div", {class: "review"},
    el("h2", {class: "review-prompt"}, studyText(question.prompt)),
    el("div", {class: "comparison"},
      answer("01 / REFERENCE", "Reading outline", question.entry),
      answer("02 / FROM MEMORY", "Your recall", question.recall),
    ),
    el("div", {class: "advisory"},
      el("span", {}, "Advisory similarity"), el("strong", {}, scoreLabel(saved.similarity)),
      el("span", {class: "muted"}, "Word overlap, not a grade."),
    ),
    el("div", {class: "reflection"}, rating(saved.rating, ui), notes(question, ui)),
  );
}

function answer(kicker, heading, bullets) {
  return el("section", {class: "answer-card"},
    el("p", {class: "eyebrow"}, kicker), el("h3", {}, heading), readOnlyOutline(bullets));
}

function rating(value, ui) {
  return el("section", {class: "rating"},
    el("h3", {}, "Self-rating"),
    el("div", {class: "rating-buttons", role: "group", "aria-label": "Self-rating"},
      [1, 2, 3, 4, 5].map(n => button(String(n), () => ui.rate(n), {
        "aria-label": `Rate ${n} out of 5`, "aria-pressed": String(value === n), "data-focus": `rate-${n}`,
      })),
    ),
    el("p", {class: "muted rating-caption"}, value ? `${value}/5 saved · 5 = satisfied` : "Not rated · 5 = satisfied"),
  );
}

function notes(question, ui) {
  const field = el("textarea", {
    id: "review-notes", rows: 4, placeholder: "What did you miss? What will you revisit?",
    oninput: event => ui.note(question.index, event.target.value),
  });
  field.value = question.review.notes;
  return el("div", {class: "notes"},
    el("label", {for: "review-notes"}, "Review notes"),
    field, el("p", {class: "muted note-caption"}, "Saved as you type."),
  );
}
