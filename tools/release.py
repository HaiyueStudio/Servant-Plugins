"""Run on the trusted Windows signing machine. CI and games never receive release credentials."""
import argparse,json,os,subprocess,sys,time
from pathlib import Path
import publish

os.chdir(Path(__file__).resolve().parents[1])

def run(*args):
    print('>',*args,flush=True)
    subprocess.run(args,check=True)

def git(*args):
    return subprocess.check_output(['git',*args],text=True).strip()

def guard(head):
    if git('status','--porcelain') or git('rev-parse','HEAD')!=head:
        raise RuntimeError('Release requires an unchanged, committed workspace')
    if publish.call('/commits/main')['sha']!=head:
        raise RuntimeError('Remote main changed')

def ci(head):
    for _ in range(90):
        runs=publish.call('/actions/workflows/plugins.yml/runs?event=push&branch=main&head_sha='+head)['workflow_runs']
        if runs:
            run=runs[0]
            print('CI',run['html_url'],run['status'],run['conclusion'],flush=True)
            if run['status']=='completed':
                if run['conclusion']!='success' or run['head_sha']!=head:
                    raise RuntimeError('CI failed')
                return
        time.sleep(10)
    raise TimeoutError('No successful CI for this commit')

def latest():
    code="""$ErrorActionPreference='Stop'
. ./capabilities/game-companion/tools/online.ps1
$c=Confirm-Release (Get-SignedRelease '')
Write-Output "$($c.sequence) $($c.tag)" """
    sequence,tag=subprocess.check_output(['pwsh','-NoProfile','-Command',code],text=True).split()
    return int(sequence),tag

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('--publish',action='store_true')
    ap.add_argument('--notes',required=True)
    args=ap.parse_args()
    head=git('rev-parse','HEAD')
    publish.AUTH=publish.credentials()
    guard(head)
    os.environ['NX_DAEMON']='false'
    run('node','tools/forge.mjs','--verify','--live')
    for script in ('test','pack:plugins','check:build','check:games','check:p05'):
        run('npm.cmd','run',script)
    ci(head)
    guard(head)
    sequence,prior=latest()
    version=json.loads(Path('capabilities/game-companion/package.json').read_bytes())['version']
    if tuple(map(int,version.split('.'))) <= tuple(map(int,prior.removeprefix('plugins-v').split('.'))):
        raise RuntimeError('Release version must increase')
    tag='plugins-v'+version
    print('Gates passed',tag,head,flush=True)
    if args.publish:
        run(sys.executable,'-u','tools/publish.py',tag,str(sequence+1),'--commit',head,'--notes',args.notes,'--publish')
        if latest()!=(sequence+1,tag): raise RuntimeError('Published signature mismatch')
        run('pwsh','-NoProfile','-File','tools/check-p05.ps1','-Online','-Tag',tag)

if __name__=='__main__': main()
