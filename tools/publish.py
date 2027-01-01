"""Publish a signed, append-only catalog. Requires GitHub write access and the Windows CNG release key."""
import argparse, concurrent.futures, hashlib, json, os, re, subprocess, time
from pathlib import Path
from urllib import request, error
from datetime import datetime, timezone, timedelta

REPO='HaiyueStudio/Servant-Plugins'
API='https://api.github.com/repos/'+REPO
class Direct(request.HTTPRedirectHandler):
    def redirect_request(self,*args,**kwargs): return None

def credentials():
    token=os.environ.get('GH_TOKEN')
    if not token:
        out=subprocess.check_output(['git','credential','fill'],input=('protocol=https\nhost=github.com\npath='+REPO+'.git\n\n').encode(),env={**os.environ,'GIT_TERMINAL_PROMPT':'0','GCM_INTERACTIVE':'Never'})
        token=dict(s.split('=',1) for s in out.decode().splitlines() if '=' in s)['password']
    return {'Authorization':'Bearer '+token,'User-Agent':'Servant-Plugins-Release'}

def call(path,body=None,method=None):
    url=API+path if path.startswith('/') else path
    assert url.startswith((API+'/','https://uploads.github.com/repos/'+REPO+'/'))
    binary=isinstance(body,bytes)
    data=body if binary or body is None else json.dumps(body).encode()
    q=request.Request(url,data,headers={**AUTH,'Content-Type':'application/octet-stream' if binary else 'application/json'},method=method)
    with request.build_opener(Direct()).open(q,timeout=420) as r:
        return json.loads(r.read() or b'null')

def digest(data): return hashlib.sha256(data).hexdigest()
def asset_ok(asset,sha):
    return asset['state']=='uploaded' and asset.get('digest')=='sha256:'+sha

def upload(name,data):
    sha=digest(data)
    for attempt in range(5):
        try:
            assets=release['assets'] if attempt==0 else call(resource)['assets']
            found=next((a for a in assets if a['name']==name),None)
            if found and found['state']=='starter':
                call('/releases/assets/'+str(found['id']),method='DELETE')
                found=None
            if not found:
                found=call('https://uploads.github.com/repos/'+REPO+resource+'/assets?name='+name,data)
            if not asset_ok(found,sha): raise ValueError('Asset conflicts with signed input '+name)
            print('verified',name,found['id'],flush=True)
            return found['id']
        except (error.URLError,TimeoutError,ConnectionError) as exc:
            print('retry',name,attempt+1,type(exc).__name__,getattr(exc,'code',''),flush=True)
            if attempt==4: raise
            time.sleep(3+attempt*5)

def deliver(p):
    name=p['file']
    if not re.fullmatch(r'[a-z0-9_.-]+\.zip',name) or name!=p['id']+'-'+p['version']+'.zip':
        raise ValueError(name)
    body=(folder/name).read_bytes()
    if len(body)!=p['bytes'] or digest(body)!=p['sha256']:raise ValueError('Wrong local ZIP '+name)
    old=known.get(name)
    if old and not asset_ok(old,p['sha256']):raise ValueError('Increment version of '+name)
    p['asset']=old['id'] if old else upload(name,body)

if __name__=='__main__':
    a=argparse.ArgumentParser()
    a.add_argument('tag')
    a.add_argument('sequence',type=int)
    a.add_argument('--folder',default='dist')
    a.add_argument('--publish',action='store_true')
    a.add_argument('--notes',required=True)
    a.add_argument('--commit',default='HEAD')
    args=a.parse_args()
    if not re.fullmatch(r'plugins-v\d+\.\d+\.\d+',args.tag):raise ValueError('Invalid tag')
    folder=Path(args.folder).resolve()
    commit=subprocess.check_output(['git','rev-parse','--verify',args.commit+'^{commit}'],text=True).strip()
    catalog=json.loads((folder/'catalog.json').read_bytes())
    AUTH=credentials()
    history=call('/releases?per_page=100')
    known={a['name']:a for r in history if not r['draft'] for a in r['assets']}
    release=next((r for r in history if r['tag_name']==args.tag),None)
    if release and (not release['draft'] or release['target_commitish']!=commit):raise ValueError('Already shipped or draft targets another commit')
    if not release:
        release=call('/releases',{'tag_name':args.tag,'name':'Servant Plugins '+args.tag[9:],'target_commitish':commit,'body':args.notes,'draft':True})
    resource='/releases/'+str(release['id'])
    print('draft',release['id'],flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        list(pool.map(deliver,sorted(catalog['plugins'],key=lambda p:-p['bytes'])))
    catalog.update(repository=REPO,tag=args.tag,sequence=args.sequence,commit=commit,
                   expires=(datetime.now(timezone.utc)+timedelta(days=120)).isoformat())
    if args.publish:
        payload=folder/'release-input.json'
        signed=folder/'signed.json'
        payload.write_text(json.dumps(catalog,ensure_ascii=False,separators=(',',':')),encoding='utf8')
        subprocess.run(['pwsh','-NoProfile','-File','tools/sign.ps1',str(payload),str(signed)],check=True)
        upload('signed.json',signed.read_bytes())
        print(call(resource,{'draft':False,'make_latest':'true'},'PATCH')['html_url'])
