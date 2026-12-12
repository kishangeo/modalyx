"""Serve the web bundle for screenshots: keeps the WebGL buffer readable and saves POSTed PNGs.

Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
"""
import base64
import http.server
import os
import sys

DIST, OUT, PORT = sys.argv[1], sys.argv[2], int(sys.argv[3])
HOOK = b"""<script>
const g = HTMLCanvasElement.prototype.getContext;
HTMLCanvasElement.prototype.getContext = function (t, a) { return g.call(this, t, Object.assign({}, a, { preserveDrawingBuffer: true })); };
window.shot = (name) => fetch('/shot/' + name, { method: 'POST', body: document.getElementById('the_canvas_id').toDataURL('image/png') }).then(r => r.text());
</script>"""


class H(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a, **k):
        super().__init__(*a, directory=DIST, **k)

    def do_GET(self):
        if self.path.split('?')[0] in ('/', '/index.html'):
            body = open(os.path.join(DIST, 'index.html'), 'rb').read().replace(b'<head>', b'<head>' + HOOK, 1)
            self.send_response(200)
            self.send_header('Content-Type', 'text/html')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            super().do_GET()

    def do_POST(self):
        name = os.path.basename(self.path)
        data = self.rfile.read(int(self.headers['Content-Length'])).split(b',', 1)[1]
        open(os.path.join(OUT, name + '.png'), 'wb').write(base64.b64decode(data))
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'saved ' + name.encode())


http.server.ThreadingHTTPServer(('127.0.0.1', PORT), H).serve_forever()
