"""A server like those of language models. It repeats what the notes say, and otherwise guesses badly."""
import json
import re
from http.server import BaseHTTPRequestHandler, HTTPServer


class Model(BaseHTTPRequestHandler):
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["messages"]
        level = re.search(r"Level: ([\d.]+)\. ", asked[1]["content"]).group(1)
        note = re.search(rf"at level {re.escape(level)} the best answer was (\{{.*?\}})", asked[0]["content"])
        text = "Sure! " + (note.group(1) if note else '{"degree": 0, "intensity": 0}')
        body = json.dumps({"choices": [{"message": {"content": text}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


server = HTTPServer(("127.0.0.1", 0), Model)
print(server.server_port, flush=True)
server.serve_forever()
