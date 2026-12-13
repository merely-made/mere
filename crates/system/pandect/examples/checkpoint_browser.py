# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0
"""Run with Python 3, a browser binary and the test output directory.

Use a new browser profile and two independent processes. A pending image
keeps page load open until the test has reported; no sleeps or keyboard input.
Only the first process can fetch the native store. The second can read
only the browser's own IndexedDB through the compiled Pandect receiver.
"""
import argparse
import http.server
import json
import pathlib
import subprocess
import tempfile
import threading

PAGE = r"""<!doctype html><meta charset="utf-8">
<style>
body {background:#f3f2ed; margin:48px; color:#16382b; font:17px system-ui}
article {max-width:760px; background:white; padding:32px; border-top:4px solid #277955}
label {font-weight:600; color:#277955} pre {font-size:15px; white-space:pre-wrap}
mark {background:#ddf0b2} small {color:#576960}
</style>
<img hidden src="/ready" alt="">
<article><label>Kept version · IndexedDB</label>
<h1></h1><p></p><img alt="Required clip image" id="leaf" hidden>
<h3>Relationships and attribution</h3><pre></pre><small></small></article>
<script type="module">
const status = document.querySelector('small');
try {
    const {default:init,receive,reopen,send_back} = await import('/checkpoint_receiver.js');
    await init();
    const first = location.pathname === '/receive';
    if (first) {
        const data = new Uint8Array(await (await fetch('/outgoing.json')).arrayBuffer());
        const root = await receive(data);
        if (await receive(data) !== root) throw Error('retry changed root');
        localStorage.setItem('root',root);
    }
    const root = localStorage.getItem('root');
    const item = JSON.parse(await reopen(root));
    const [title, line] = item.source.split('\r\n');
    document.querySelector('h1').textContent = title.slice(2);
    const [left, right] = line.split(item.quote);
    const target = document.createElement('mark');
    target.textContent = item.quote;
    document.querySelector('p').append(left,target,right);
    const leaf = document.querySelector('#leaf');
    leaf.src = URL.createObjectURL(new Blob([item.image], {type:'image/svg+xml'}));
    leaf.hidden = false;
    await leaf.decode();
    document.querySelector('pre').textContent = item.graph;
    status.textContent = (first?'Received · ':'Reopened offline · ') + item.identity;
    await fetch('/result', {method:'POST', body:JSON.stringify({
        returned:first?null:JSON.parse(await send_back(root)),
        root, identity:item.identity, source:item.source, quote:target.textContent,
        graph:item.graph, size:[leaf.naturalWidth,leaf.naturalHeight]})});
} catch(error) {
    status.textContent = String(error);
    await fetch('/result', {method:'POST', body: JSON.stringify({error:String(error)})});
}
</script>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def reply(self, mime, body):
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/" + self.server.phase:
            self.reply("text/html", PAGE.encode())
        elif self.path == "/ready":
            self.server.done.wait(60)
            self.reply("image/svg+xml", b'<svg xmlns="http://www.w3.org/2000/svg"/>')
        elif self.path in ("/checkpoint_receiver.js", "/checkpoint_receiver_bg.wasm"):
            mime = "text/javascript" if self.path.endswith(".js") else "application/wasm"
            self.reply(mime, (self.server.folder / self.path[1:]).read_bytes())
        elif self.path == "/outgoing.json" and self.server.phase == "receive":
            self.reply("application/json", (self.server.folder / "outgoing.json").read_bytes())
        else:
            if self.path != "/favicon.ico":
                self.server.unexpected.append(self.path)
            self.send_error(404)

    def do_POST(self):
        if self.path != "/result" or int(self.headers["Content-Length"]) > 131072:
            return self.send_error(400)
        self.server.result = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.reply("text/plain", b"received")
        self.server.done.set()


def run(server, profile, browser, phase):
    server.phase = phase
    server.done = threading.Event()
    server.result = None
    server.unexpected = []
    cmd = [browser, "--headless", "--no-first-run", "--disable-background-networking",
           "--disable-extensions", "--disable-sync", "--disable-gpu",
           "--user-data-dir=" + profile, "--window-size=960,600",
           "--screenshot=" + str(server.folder / (phase + ".png")),
           f"http://127.0.0.1:{server.server_port}/{phase}"]
    subprocess.run(cmd, check=True, timeout=90)
    item = server.result
    if not item or "error" in item or server.unexpected:
        raise RuntimeError((phase, item, server.unexpected))
    if item["size"] != [80, 46] or item["quote"] != "green leaf" or item["source"] != (
            "# Field note\r\nA green leaf in December.\r\n"):
        raise RuntimeError("wrong selector, source or picture")
    if not all(term in item["graph"] for term in (
            "<urn:writer>", "<urn:attributedTo>", "<urn:selection>", "<https://example.invalid/leaf>")):
        raise RuntimeError("missing graph member")
    print(phase, item["identity"], item["size"], "OK")
    return item


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("browser")
    parser.add_argument("folder", type=pathlib.Path)
    args = parser.parse_args()
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.folder = args.folder.resolve(strict=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with tempfile.TemporaryDirectory(dir=server.folder) as profile:
            before = run(server, profile, args.browser, "receive")
            after = run(server, profile, args.browser, "reopen")
            returned = after.pop("returned")
            original = json.loads((server.folder / "outgoing.json").read_bytes())
            if before.pop("returned") is not None or returned != original:
                raise RuntimeError("browser export changed or lost a public member")
            if before != after:
                raise RuntimeError("changed on browser restart")
            (server.folder / "returned.json").write_text(json.dumps(returned), encoding="utf-8")
        server.shutdown()
