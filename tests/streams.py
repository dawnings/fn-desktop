"""Loopback-only range server for generated test streams."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re

class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def do_HEAD(self):
        if self.path not in ("/one.ts", "/two.ts"):
            self.send_error(404)
            return
        file = Path("streams") / self.path[1:]
        size = file.stat().st_size
        match = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        start, end = 0, size-1
        if match:
            start = int(match[1])
            if match[2]:
                end = min(end, int(match[2]))
        if start > end:
            self.send_error(416)
            return
        self.send_response(206 if match else 200)
        if match:
            self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.send_header("Content-Type", "video/mp2t")
        self.send_header("Content-Length", str(end-start+1))
        self.send_header("Accept-Ranges", "bytes")
        self.end_headers()
        if self.command == "GET":
            with file.open("rb") as src:
                src.seek(start)
                try:
                    self.wfile.write(src.read(end-start+1))
                except (BrokenPipeError,ConnectionResetError):
                    pass
    def do_GET(self):
        if self.path.startswith("/v/") or self.path=="/access_code_verify":
            import film_fixture
            return film_fixture.respond(self)
        self.do_HEAD()
    do_POST=do_GET

ThreadingHTTPServer(("127.0.0.1",18092),Handler).serve_forever()
