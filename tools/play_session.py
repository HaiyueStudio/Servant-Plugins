import json, subprocess, time
class Session:
    def __init__(self,actor,exe):
        self.decl=json.loads(subprocess.check_output([exe,'--describe']))
        self.actor=actor
        self.child=subprocess.Popen([exe,'--stdio'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
        self.serial=0
        self.rpc('initialize',dict(instance='round',protocol=1,mode='live',grants=self.decl['permissions']))
    def rpc(self,method,p):
        self.serial+=1
        self.child.stdin.write(json.dumps(dict(jsonrpc='2.0',id=str(self.serial),method=method,params=p)).encode()+b'\n')
        self.child.stdin.flush()
        data=json.loads(self.child.stdout.readline())
        assert 'error' not in data,data
        return data['result']
    def call(self,text=''):
        return self.rpc(self.decl['provides'][0]['method'],dict(scope=self.actor,op='command' if text else 'poll',text=text))
    def wait(self,word):
        for _ in range(160):
            time.sleep(.04)
            state=self.call()
            if word in (state.get('notice') or ''):
                return state['notice']
        raise RuntimeError((word,state))
    def close(self):
        self.rpc('shutdown',{})
        self.child.wait(timeout=10)
