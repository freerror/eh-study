import {afterAll, beforeAll, expect, test} from "bun:test";
import {mkdtemp, readdir, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {chromium} from "playwright";

let root, server, browser, url;

beforeAll(async () => {
  root = await mkdtemp(join(tmpdir(), "eh-study-browser-"));
  const config = join(root, "eh-study.json");
  await writeFile(config, JSON.stringify({data_dir: "data", use_native_storage: true}));
  server = Bun.spawn([process.execPath, "web/server.js"], {
    env: {...process.env, EH_STUDY_WEB_PORT: "0", EH_STUDY_CONFIG: config, XDG_DATA_HOME: root, LOCALAPPDATA: root},
    stdout: "pipe", stderr: "inherit",
  });
  const reader = server.stdout.getReader();
  let output = "";
  while (!output.includes("\n")) {
    const {value, done} = await reader.read();
    if (done) throw new Error("The study server did not start.");
    output += new TextDecoder().decode(value);
  }
  reader.releaseLock();
  url = new URL(output.trim().split(" ").at(-1));
  browser = await chromium.launch({channel: "chromium"});
}, 40_000);

afterAll(async () => {
  await browser?.close();
  server?.kill();
  await server?.exited;
  if (root) await rm(root, {recursive: true, force: true});
});

async function waitSaved(page) {
  await page.getByRole("status").filter({hasText: "Saved on device"}).waitFor();
}

async function fill(page, label, value) {
  const field = page.getByRole("textbox", {name: label, exact: true});
  await field.fill(value);
  await field.press("Enter");
  await field.waitFor({state: "detached"});
  await waitSaved(page);
}

async function newTarget(page, name) {
  await page.goto(url.href);
  await page.getByRole("heading", {name: "Study library"}).waitFor();
  await page.keyboard.press("n");
  await fill(page, "Target title", name);
}

async function addQuestion(page, text) {
  await page.keyboard.press("a");
  await fill(page, "New question", text);
}

async function addBullet(page, key, text) {
  await page.keyboard.press(key);
  await fill(page, "New bullet", text);
}

async function mode(page, phase) {
  await page.getByRole("heading", {name: phase, exact: true}).waitFor();
  await waitSaved(page);
}

async function surveyFlow(page) {
  await newTarget(page, "Charge & current");
  await addQuestion(page, "What is current?");
  await addQuestion(page, "What is voltage?");
  await page.keyboard.press("k");
  await page.keyboard.press("a");
  const editor = page.getByRole("textbox", {name: "New question"});
  expect(await editor.locator("xpath=../..").innerText()).toStartWith("02");
  await editor.press("Escape");
  await editor.waitFor({state: "detached"});
  await page.keyboard.press("e");
  await fill(page, "Edit question", "How does current flow?");
  await addQuestion(page, "Temporary question");
  page.once("dialog", dialog => dialog.accept());
  await page.keyboard.press("d");
  await page.locator(".question-row").filter({hasText: "Temporary question"}).waitFor({state: "detached"});
  expect(await page.locator('.question-row [aria-pressed="true"]').innerText()).toBe("What is voltage?");
  await page.keyboard.press("r");
  await mode(page, "Read");
  expect(await page.locator('.question-rail [aria-current="true"]').innerText()).toContain("How does current flow?");
  expect(await page.locator('.prompt [aria-pressed="true"]:focus').count()).toBe(1);
}

async function readFlow(page) {
  await addBullet(page, "a", "Flow of charge");
  await addBullet(page, "n", "Through a circuit");
  const nested = page.locator(".answer-editor .bullets .bullets");
  expect(await nested.innerText()).toContain("Through a circuit");
  await page.keyboard.press("e");
  await fill(page, "Edit bullet", "Through a closed circuit");
  await addBullet(page, "a", "Temporary bullet");
  page.once("dialog", dialog => dialog.accept());
  await page.keyboard.press("d");
  await page.getByRole("button", {name: "Temporary bullet"}).waitFor({state: "detached"});
  await page.keyboard.press("s");
  await mode(page, "Recite");
  expect(await page.getByText("Flow of charge").count()).toBe(0);
}

async function reviewFlow(page) {
  await addBullet(page, "a", "Flow of charge");
  await addBullet(page, "n", "Through a closed circuit");
  await page.keyboard.press("f");
  await mode(page, "Review");
  expect(await page.getByText("High (100%)").count()).toBe(1);
  await page.keyboard.press("4");
  await page.locator('[aria-label="Rate 4 out of 5"][aria-pressed="true"]').waitFor();
  const notes = page.getByRole("textbox", {name: "Review notes"});
  await notes.fill("Revisit units.\nCompare with voltage.");
  await waitSaved(page);
  await page.keyboard.press("Escape");
  await page.keyboard.press("m");
  await page.keyboard.press("2");
  await mode(page, "Read");
  await page.getByRole("button", {name: "Review", exact: true}).click();
  await mode(page, "Review");
  expect(await page.getByText("Session 1").count()).toBe(1);
  await notes.fill("Revisit units.\nCompare with voltage.\nCheck the circuit.");
  await page.getByRole("button", {name: "← Library"}).click();
  await page.getByRole("heading", {name: "Study library"}).waitFor();
  await page.getByRole("button", {name: /Charge & current/}).click();
  await mode(page, "Review");
  await page.reload();
  await mode(page, "Review");
  expect(await notes.inputValue()).toBe("Revisit units.\nCompare with voltage.\nCheck the circuit.");
}

test("keyboard workflow, saved Markdown, and mobile review", async () => {
  const page = await browser.newPage({viewport: {width: 1300, height: 960}});
  const problems = [];
  page.on("pageerror", problem => problems.push(problem.message));
  page.on("console", message => { if (message.type() === "error") problems.push(message.text()); });
  try {
    await surveyFlow(page);
    await readFlow(page);
    await reviewFlow(page);
    await page.setViewportSize({width: 375, height: 812});
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
    expect(await page.locator(".answer-card").count()).toBe(2);
    if (process.env.EH_STUDY_SCREENSHOT) await page.screenshot({path: process.env.EH_STUDY_SCREENSHOT});
    await page.getByRole("button", {name: "Finish session", exact: true}).click();
    await mode(page, "Recite");
    await page.getByText("Session 2").waitFor();
    await page.keyboard.press("Escape");
    await page.getByRole("heading", {name: "Study library"}).waitFor();
    await page.getByRole("button", {name: /Charge & current/}).click();
    await mode(page, "Recite");
    expect(problems).toEqual([]);
    await checkMarkdown();
  } finally {
    await page.close();
  }
}, 30_000);

async function checkMarkdown() {
  const library = join(root, "eh-study");
  const target = (await readdir(library)).find(name => name.endsWith("_Charge_current"));
  const directory = join(library, target);
  const files = await readdir(directory);
  expect(files).toHaveLength(3);
  const entry = await readFile(join(directory, files.find(file => file.includes("_Entry_"))), "utf8");
  expect(entry).toContain("## How does current flow?\n\n- Flow of charge\n  - Through a closed circuit");
  const recalls = await Promise.all(files.filter(file => file.includes("_Recite_")).map(file => readFile(join(directory, file), "utf8")));
  expect(recalls.join("\n")).toContain("Revisit units.");
}

test("personal insights stay with their recall bullet and do not lower similarity", async () => {
  const page = await browser.newPage({viewport: {width: 375, height: 812}});
  const toggle = page.getByRole("button", {name: "Personal insight", exact: true});
  try {
    await newTarget(page, "Insight test");
    await addQuestion(page, "What flows?");
    await page.keyboard.press("r");
    await mode(page, "Read");
    await addBullet(page, "a", "Charge");
    expect(await toggle.count()).toBe(0);
    await page.keyboard.press("s");
    await mode(page, "Recite");
    expect(await toggle.isDisabled()).toBe(true);
    await addBullet(page, "a", "Charge");
    await addBullet(page, "n", "My analogy");
    await page.keyboard.press("p");
    await waitSaved(page);
    expect(await toggle.getAttribute("aria-pressed")).toBe("true");
    expect(await page.locator('.outline-row[aria-pressed="true"] .insight-label').innerText()).toBe("Personal insight");
    await toggle.click();
    await waitSaved(page);
    expect(await page.locator(".insight-label").count()).toBe(0);
    await toggle.click();
    await waitSaved(page);
    await page.keyboard.press("e");
    const editor = page.getByRole("textbox", {name: "Edit bullet"});
    expect(await editor.inputValue()).toBe("My analogy");
    await fill(page, "Edit bullet", "Like water");
    await page.keyboard.press("f");
    await mode(page, "Review");
    await page.reload();
    await mode(page, "Review");
    expect(await page.locator(".insight-label").count()).toBe(1);
    const insight = page.locator(".answer-card .bullet-text").filter({hasText: "Like water"});
    expect(await insight.locator(".insight-label").innerText()).toBe("Personal insight");
    expect(await page.getByText("High (100%)").count()).toBe(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
    await page.getByRole("button", {name: "Finish session"}).click();
    await mode(page, "Recite");
    expect(await page.locator(".insight-label").count()).toBe(0);
  } finally {
    await page.close();
  }
}, 30_000);

test("source notes are optional Markdown, available separately in every phase", async () => {
  const page = await browser.newPage({viewport: {width: 375, height: 812}});
  const field = page.getByRole("textbox", {name: "Source notes (optional)"});
  const source = page.locator("details").filter({hasText: "Source notes"});
  const summary = source.locator("summary");
  const text = "## Book\n- p. 10 <em>literal</em>";
  try {
    await page.goto(url.href);
    await page.getByRole("button", {name: "New target"}).click();
    await page.getByRole("textbox", {name: "Target title"}).fill("Reference test");
    await field.fill("## Book");
    await field.press("Enter");
    await field.pressSequentially("- p. 10 <em>literal</em>");
    await page.getByRole("button", {name: "Create target"}).click();
    await mode(page, "Survey");
    await addQuestion(page, "One real question?");
    for (const phase of ["Survey", "Read", "Recite", "Review"]) {
      await page.getByRole("button", {name: phase, exact: true}).click();
      await mode(page, phase);
      expect(await source.locator("p").isVisible()).toBe(false);
      await summary.click();
      expect(await source.locator("p").innerText()).toBe(text);
      expect(await page.locator(".question-rail li").count()).toBe(1);
    }
    const review = page.getByRole("textbox", {name: "Review notes"});
    await review.fill("Remember this");
    await source.getByRole("button", {name: "Edit source"}).click();
    expect(await field.inputValue()).toBe(text);
    await field.fill("Discard");
    await field.press("Escape");
    expect(await source.locator("p").innerText()).toBe(text);
    await source.getByRole("button", {name: "Edit source"}).click();
    await field.fill(text + " (revised)");
    await field.press("Control+s");
    await mode(page, "Review");
    await page.reload();
    await mode(page, "Review");
    await summary.click();
    expect(await source.locator("p").innerText()).toBe(text + " (revised)");
    expect(await review.inputValue()).toBe("Remember this");
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
  } finally {
    await page.close();
  }
}, 30_000);

async function api(message, options = {}) {
  return fetch(new URL("/api", url), {
    method: "POST", headers: {Origin: url.origin, "Content-Type": "application/json", ...options}, body: JSON.stringify(message),
  });
}

test("only the same origin can write; stale tabs cannot overwrite saved edits", async () => {
  const forbidden = await api({kind: "create", title: "Not allowed"}, {Origin: "https://example.org"});
  expect(forbidden.status).toBe(403);
  const created = await api({kind: "create", title: "Tab collision"});
  const {name, revision} = await created.json();
  const insert = text => api({kind: "change", name, revision, action: {type: "insert_question", text}});
  expect((await insert("First edit")).status).toBe(200);
  expect((await insert("Stale edit")).status).toBe(409);
  const target = await (await api({kind: "open", name})).json();
  expect(target.questions.map(q => q.prompt)).toEqual(["First edit"]);
});

test("reciting never sends reading answers to the browser", async () => {
  const create = await api({kind: "create", title: "Recall privacy"});
  let view = await create.json();
  const change = async action => {
    const response = await api({kind: "change", name: view.name, revision: view.revision, action});
    expect(response.status).toBe(200);
    view = await response.json();
  };
  await change({type: "insert_question", text: "What is the detail?"});
  await change({type: "mode", phase: "reading"});
  await change({type: "insert_bullet", index: 0, path: [0], text: "Reading only"});
  expect(view.questions[0].entry[0].text).toBe("Reading only");
  const invalid = await api({kind: "change", name: view.name, revision: view.revision,
    action: {type: "toggle_insight", index: 0, path: [0]}});
  expect(invalid.status).toBe(422);
  await change({type: "start"});
  expect(view.questions[0]).toEqual({index: 0, prompt: "What is the detail?", recall: []});
});
