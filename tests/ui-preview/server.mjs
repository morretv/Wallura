// Vorschau-Server für app/ui (PC-Oberfläche) mit Tauri-Attrappe.
// Start: node tools/ui-preview/server.mjs [port]
// Danach http://127.0.0.1:<port>/ im Browser öffnen.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../app/ui/", import.meta.url));
const mockFile = fileURLToPath(new URL("./mock-tauri.js", import.meta.url));
const port = Number(process.argv[2] || process.env.PORT || 3000);

const types = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".json": "application/json; charset=utf-8",
};

const server = createServer(async (req, res) => {
  try {
    const url = new URL(req.url, "http://localhost");
    let pathname = decodeURIComponent(url.pathname);
    if (pathname === "/mock-tauri.js") {
      res.writeHead(200, { "content-type": types[".js"], "cache-control": "no-store" });
      res.end(await readFile(mockFile));
      return;
    }
    if (pathname === "/") pathname = "/index.html";
    const file = normalize(join(root, pathname));
    if (!file.startsWith(root)) {
      res.writeHead(403); res.end("forbidden"); return;
    }
    let body = await readFile(file);
    if (pathname === "/index.html") {
      const html = body.toString("utf8").replace(
        '<script src="app.js"></script>',
        '<script src="/mock-tauri.js"></script>\n  <script src="app.js"></script>'
      );
      body = Buffer.from(html, "utf8");
    }
    res.writeHead(200, {
      "content-type": types[extname(file)] || "application/octet-stream",
      "cache-control": "no-store",
    });
    res.end(body);
  } catch (error) {
    res.writeHead(404, { "content-type": "text/plain; charset=utf-8" });
    res.end("nicht gefunden: " + error.message);
  }
});

server.listen(port, "0.0.0.0", () => {
  console.log("Wallura Testoberfläche: http://127.0.0.1:" + port + "/");
});
