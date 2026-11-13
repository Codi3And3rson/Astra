"""Temporary physical Pi HTTPS fixture. Deployment requires separate owner approval."""
import argparse
import datetime
import hashlib
import hmac
import http.server
import ipaddress
import json
import pathlib
import signal
import ssl
import threading
import time
import uuid


class State:
    def __init__(self):
        self.lock = threading.RLock()
        self.nonce = str(uuid.uuid4())
        self.value = self.revision = 0

    def snapshot(self):
        with self.lock:
            return dict(run_nonce=self.nonce, value=self.value, revision=self.revision)

    def put(self, body):
        with self.lock:
            if not isinstance(body, dict) or set(body) != {'run_nonce', 'expected_revision', 'value'}:
                return 400, self.snapshot()
            if type(body['value']) is not int or body['value'] not in (0, 1) or type(body['expected_revision']) is not int:
                return 400, self.snapshot()
            if body['run_nonce'] != self.nonce or body['expected_revision'] != self.revision:
                return 409, self.snapshot()
            self.value = body['value']
            self.revision += 1
            return 200, self.snapshot()

    def reset(self):
        with self.lock:
            if self.value:
                self.value = 0
                self.revision += 1
            return self.snapshot()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--bind', default='192.168.1.105')
    parser.add_argument('--client', required=True)
    parser.add_argument('--port', type=int, default=8766)
    parser.add_argument('--cert', required=True)
    parser.add_argument('--key', required=True)
    parser.add_argument('--token-file', required=True)
    args = parser.parse_args()
    private_ranges = [ipaddress.ip_network(n) for n in ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16')]
    for address in (args.bind, args.client):
        ip = ipaddress.IPv4Address(address)
        if not any(ip in network for network in private_ranges):
            parser.error('Explicit RFC1918 IPv4 addresses required')
    if args.port == 8765 or not 1024 <= args.port <= 65535:
        parser.error('Use a separate unprivileged port, never 8765')
    model = pathlib.Path('/proc/device-tree/model').read_text().strip('\0\n')
    if 'Raspberry Pi 5' not in model:
        parser.error('Physical Raspberry Pi 5 required; no simulator fallback')
    token_path = pathlib.Path(args.token_file)
    if token_path.stat().st_mode & 0o077:
        parser.error('Token file must be owner-only (chmod 600)')
    token = token_path.read_text().strip()
    if len(token) != 64 or any(c not in '0123456789abcdef' for c in token):
        parser.error('Use a fresh openssl rand -hex 32 token')
    state = State()
    log_lock = threading.Lock()
    stopping = threading.Event()

    def log(event, **fields):
        with log_lock:
            print(json.dumps(dict(event=event, at=datetime.datetime.now(datetime.timezone.utc).isoformat(),
                                  monotonic=time.monotonic(), **fields)), flush=True)

    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.0'
        server_version = 'AstraPiAcceptance/1'
        def log_message(self, *unused):
            pass

        def dispatch(self):
            rid = str(uuid.uuid4())
            authenticated = hmac.compare_digest(self.headers.get('Authorization', '').encode(), ('Bearer ' + token).encode())
            log('request_start', request_id=rid, method=self.command, path=self.path[:256],
                peer=self.client_address[0], authenticated=authenticated, **state.snapshot())
            code = 401
            reply = {'error': 'unauthorized'}
            body_hash = None
            if authenticated:
                if self.command == 'GET' and self.path in ('/state', '/slow-health'):
                    if self.path == '/slow-health':
                        stopping.wait(10)
                    code, reply = 200, dict(model=model, **state.snapshot())
                elif self.command == 'PUT' and self.path == '/state':
                    try:
                        if stopping.is_set():
                            raise ValueError('stopping')
                        if self.headers.get('Transfer-Encoding') or len(self.headers.get_all('Content-Length', [])) != 1:
                            raise ValueError('framing')
                        length = int(self.headers['Content-Length'])
                        if not 1 <= length <= 512:
                            raise ValueError('size')
                        raw = self.rfile.read(length)
                        if len(raw) != length:
                            raise ValueError('short body')
                        body_hash = hashlib.sha256(raw).hexdigest()
                        code, reply = state.put(json.loads(raw))
                    except (ValueError, UnicodeError, TimeoutError):
                        code, reply = 400, {'error': 'invalid bounded state request'}
                else:
                    code, reply = 404, {'error': 'operation not supported'}
            data = json.dumps(reply, separators=(',', ':')).encode()
            delivered = False
            try:
                self.send_response(code)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(data)))
                self.send_header('Cache-Control', 'no-store')
                self.end_headers()
                self.wfile.write(data)
                self.wfile.flush()
                delivered = True
            except (OSError, ssl.SSLError):
                pass
            log('request_finish', request_id=rid, status=code, body_sha256=body_hash,
                response_written=delivered, **state.snapshot())
        do_GET = dispatch
        do_PUT = dispatch
        do_POST = dispatch
        do_DELETE = dispatch

    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    context.load_cert_chain(args.cert, args.key)

    class Server(http.server.ThreadingHTTPServer):
        daemon_threads = False
        block_on_close = True
        allow_reuse_address = True
        def get_request(self):
            sock, peer = super().get_request()
            if peer[0] != args.client:
                log('connection_denied', peer=peer[0])
                sock.close()
                raise OSError('client not allowed')
            sock.settimeout(5)
            try:
                return context.wrap_socket(sock, server_side=True), peer
            except Exception:
                sock.close()
                log('tls_handshake_failed', peer=peer[0])
                raise

    server = Server((args.bind, args.port), Handler)
    def stop(*unused):
        if not stopping.is_set():
            stopping.set()
            threading.Thread(target=server.shutdown, daemon=True).start()
    signal.signal(signal.SIGINT, stop)
    signal.signal(signal.SIGTERM, stop)
    log('service_start', model=model, bind=args.bind, port=args.port, client=args.client, **state.snapshot())
    try:
        server.serve_forever(poll_interval=0.1)
    finally:
        stopping.set()
        server.server_close()  # Join handlers before resetting this session's memory.
        log('shutdown_reset', **state.reset())
        log('service_stopped', **state.snapshot())


if __name__ == '__main__':
    main()
