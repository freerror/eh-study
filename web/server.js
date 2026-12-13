import {fileURLToPath} from "node:url";

const assets = new Map([
  ["/", "index.html"], ["/style.css", "style.css"], ["/app.js", "app.js"],
  ["/dom.js", "dom.js"], ["/views.js", "views.js"], ["/outline.js", "outline.js"],
  ["/review.js", "review.js"], ["/keys.js", "keys.js"],
]);

const headers = {
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "no-referrer",
  "Content-Security-Policy": "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; form-action 'none'; frame-ancestors 'none'; base-uri 'none'",
};

function error(status, message) {
  return Response.json({error: message}, {status, headers});
}

async function study(request, executable, origin) {
  if (request.method !== "POST") return error(405, "Use POST for study requests.");
  if (request.headers.get("Origin") !== origin) return error(403, "Study requests must come from this app.");
  if (request.headers.get("Content-Type")?.split(";")[0] !== "application/json") {
    return error(415, "Expected a JSON study request.");
  }
  const input = await request.arrayBuffer();
  // One local writer: finish each disk operation before accepting another mutation.
  try {
    const result = Bun.spawnSync([executable], {stdin: input, stderr: "inherit"});
    if (!result.success) return error(500, "The study process could not finish the request.");
    const {status, data} = JSON.parse(result.stdout.toString());
    return Response.json(data, {status, headers});
  } catch (problem) {
    console.error(problem);
    return error(500, "The study process could not answer the request.");
  }
}

function serve(executable, port) {
  return Bun.serve({
    hostname: "127.0.0.1", port, maxRequestBodySize: 1024 * 1024,
    fetch(request, server) {
      if (request.headers.get("Host") !== server.url.host) return error(403, "Use the printed loopback URL.");
      const path = new URL(request.url).pathname;
      if (path === "/api") return study(request, executable, server.url.origin);
      if (request.method !== "GET" || !assets.has(path)) return error(404, "Page not found.");
      return new Response(Bun.file(new URL(assets.get(path), import.meta.url)), {headers});
    },
  });
}

function build() {
  const result = Bun.spawnSync([
    "cargo", "build", "--locked", "--no-default-features", "--features", "web",
    "--bin", "eh-study-web", "--message-format=json-render-diagnostics",
  ], {cwd: fileURLToPath(new URL("../", import.meta.url)), stderr: "inherit"});
  const messages = result.stdout.toString().trim().split("\n").filter(Boolean).map(line => JSON.parse(line));
  for (const {message} of messages) if (message?.rendered) console.error(message.rendered);
  const artifact = messages.find(item => item.target?.name === "eh-study-web" && item.executable);
  if (!result.success || !artifact) throw new Error("Could not build the eh-study web bridge.");
  return artifact.executable;
}

const port = Number(process.env.EH_STUDY_WEB_PORT ?? "4317");
if (!Number.isInteger(port) || port < 0 || port > 65535) throw new Error("Invalid EH_STUDY_WEB_PORT.");
const server = serve(process.env.EH_STUDY_WEB_BRIDGE ?? build(), port);
console.log(`eh-study → ${server.url.href}`);
