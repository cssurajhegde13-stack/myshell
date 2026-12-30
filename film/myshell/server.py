# Serves this folder and takes files back: POST /save?name=...
import http.server,sys,os,urllib.parse
os.chdir(os.path.dirname(os.path.abspath(__file__)))
class H(http.server.SimpleHTTPRequestHandler):
    def do_POST(s):
        q=urllib.parse.parse_qs(urllib.parse.urlparse(s.path).query); n=os.path.normpath(q['name'][0])
        if os.path.isabs(n) or n.startswith('..'): s.send_error(403); return
        d=os.path.dirname(n); d and os.makedirs(d,exist_ok=True)
        l=int(s.headers['Content-Length'])
        with open(n,'ab' if 'add' in q else 'wb') as f:
            while l: b=s.rfile.read(min(l,1<<20)); l-=len(b); f.write(b)
        s.send_response(200); s.end_headers()
    def end_headers(s): s.send_header('Cache-Control','no-store'); super().end_headers()
    def log_message(s,*a): pass
class Z(http.server.ThreadingHTTPServer): request_queue_size=256; daemon_threads=True
Z(('127.0.0.1',8377),H).serve_forever()
