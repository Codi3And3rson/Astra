"""Temporary Pi-only acceptance endpoint. No shell/GPIO/file commands or credentials.
Run on the authorized Pi: python3 pi_acceptance_service.py --bind PI_IP --client WINDOWS_IP
Stop with Ctrl+C. Never bind a public or wildcard address.
"""
import argparse, http.server, ipaddress, json, pathlib, time, uuid

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--bind',required=True);parser.add_argument('--client',required=True)
    parser.add_argument('--port',type=int,default=8765)
    args=parser.parse_args()
    for value in (args.bind,args.client):
        ip=ipaddress.IPv4Address(value)
        if not ip.is_private or ip.is_loopback or ip.is_unspecified or ip.is_link_local:
            parser.error('Use explicit private LAN IPv4 addresses for the Pi and authorized Windows client')
    model=pathlib.Path('/proc/device-tree/model').read_text().strip('\0\n')
    if 'Raspberry Pi 5' not in model: parser.error('This physical acceptance service requires Raspberry Pi 5 hardware')
    run=str(uuid.uuid4()); state={'counter':0}
    class Handler(http.server.BaseHTTPRequestHandler):
        def handle_request(self):
            code=200; reply={}; allowed=self.client_address[0]==args.client
            if not allowed: code=403
            elif self.command=='GET' and self.path in ('/capabilities','/status'):
                reply={'model':model,'run_nonce':run,'counter':state['counter'],
                       'operations':['GET /capabilities','GET /status','POST /command'],
                       'authentication':'source IP allowlist only; no bearer credentials'}
            elif self.command=='POST' and self.path=='/command':
                try:
                    length=int(self.headers.get('Content-Length','0'))
                    if length<1 or length>256: raise ValueError('length')
                    body=json.loads(self.rfile.read(length))
                    if body!={'command':'increment'}: raise ValueError('command')
                    state['counter']+=1;reply={'run_nonce':run,**state}
                except (ValueError,json.JSONDecodeError): code=400
            else: code=404
            data=json.dumps(reply).encode()
            self.send_response(code);self.send_header('Content-Type','application/json')
            self.send_header('Content-Length',str(len(data)));self.end_headers();self.wfile.write(data)
            print(json.dumps({'at':time.time(),'run_nonce':run,'peer':self.client_address[0],
                              'method':self.command,'path':self.path,'status':code,**state}),flush=True)
        do_GET=handle_request
        do_POST=handle_request
        def log_message(self,*args): pass
    server=http.server.HTTPServer((args.bind,args.port),Handler)
    print(json.dumps({'model':model,'run_nonce':run,'bind':args.bind,'port':args.port,'client':args.client}),flush=True)
    try: server.serve_forever()
    except KeyboardInterrupt: pass
    finally: server.server_close()

if __name__=='__main__': main()
