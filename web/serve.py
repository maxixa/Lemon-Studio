import gzip, http.server, os, shutil, socketserver, subprocess

COMPRESS_EXTS = (".wasm", ".js", ".mjs", ".html", ".css")
BROTLI_BIN = shutil.which("brotli")
_gzip_cache = {}
_br_cache = {}

class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "application/javascript",
        ".mjs": "application/javascript",
        ".html": "text/html",
        ".webmanifest": "application/manifest+json",
        ".svg": "image/svg+xml",
        ".json": "application/json",
    }
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()
    def do_GET(self):
        path = self.translate_path(self.path)
        ae = self.headers.get("Accept-Encoding", "")
        if os.path.isfile(path) and path.endswith(COMPRESS_EXTS):
            st = os.stat(path)
            sig = (st.st_mtime_ns, st.st_size)
            if "br" in ae and BROTLI_BIN:
                cached = _br_cache.get(path)
                if not cached or cached[0] != sig:
                    with open(path, "rb") as f:
                        raw = f.read()
                    res = subprocess.run([BROTLI_BIN, "-q", "5", "-c"], input=raw, capture_output=True)
                    data = res.stdout if res.returncode == 0 else None
                    if data is not None:
                        _br_cache[path] = (sig, data)
                else:
                    data = cached[1]
                if data is not None:
                    self.send_response(200)
                    self.send_header("Content-Type", self.guess_type(path))
                    self.send_header("Content-Encoding", "br")
                    self.send_header("Vary", "Accept-Encoding")
                    self.send_header("Content-Length", str(len(data)))
                    self.end_headers()
                    self.wfile.write(data)
                    return
            if "gzip" in ae:
                cached = _gzip_cache.get(path)
                if not cached or cached[0] != sig:
                    with open(path, "rb") as f:
                        gz = gzip.compress(f.read(), compresslevel=6)
                    _gzip_cache[path] = (sig, gz)
                else:
                    gz = cached[1]
                self.send_response(200)
                self.send_header("Content-Type", self.guess_type(path))
                self.send_header("Content-Encoding", "gzip")
                self.send_header("Vary", "Accept-Encoding")
                self.send_header("Content-Length", str(len(gz)))
                self.end_headers()
                self.wfile.write(gz)
                return
        super().do_GET()
    def do_POST(self):
        if self.path == "/log":
            n = int(self.headers.get("Content-Length", 0))
            msg = self.rfile.read(n).decode("utf-8", "replace")
            print("\n[BROWSER]", msg, flush=True)
            self.send_response(204)
            self.end_headers()
            return
        self.send_response(404)
        self.end_headers()

class Server(socketserver.TCPServer):
    allow_reuse_address = True

os.chdir(os.path.dirname(os.path.abspath(__file__)))
with Server(("127.0.0.1", 8080), Handler) as httpd:
    print("Serving http://127.0.0.1:8080", flush=True)
    httpd.serve_forever()
