"""Local fnOS ACL fixture, limited to the generated test media."""
import json
import socketserver
from http.server import BaseHTTPRequestHandler
from pathlib import Path

class Handler(BaseHTTPRequestHandler):
    def address_string(self):
        return "local"
    def do_POST(self):
        q=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert self.path=="/api/v1/trimapp"
        assert self.headers["Authorization"]=="Bearer fixture"
        assert q["req"]=="trim.file.checkUserACL"
        files={str(Path("external",name).absolute()) for name in ["test.mp4","again.mp4","one.wav","two.wav","one.jpg","two.jpg","fake.pdf","symlink.mp4"]}
        raw=json.dumps({"code":0,"data":[{"path":p,"readable":q["data"]["uid"]==1000 and p in files} for p in q["data"]["path"]]}).encode()
        self.send_response(200)
        self.send_header("Content-Length",str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

socketserver.UnixStreamServer("acl.sock",Handler).serve_forever()
