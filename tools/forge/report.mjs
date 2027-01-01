import {renameSync, unlinkSync, writeFileSync} from 'node:fs';
import {randomUUID} from 'node:crypto';

// Windows readers can briefly hold the previous report without delete sharing.
// Keep it intact until the new file can replace it in one rename.
export function publishReport(path, data, rename=renameSync) {
    const temp=path+'.'+randomUUID()+'.tmp';
    writeFileSync(temp,data,{flag:'wx'});
    const pause=new Int32Array(new SharedArrayBuffer(4));
    try {
        for(let delay=10;;delay*=2) {
            try {
                rename(temp,path);
                return;
            } catch(error) {
                if(delay>320 || !['EPERM','EACCES','EBUSY'].includes(error.code)) throw error;
                Atomics.wait(pause,0,0,delay);
            }
        }
    } catch(error) {
        try { unlinkSync(temp); } catch { /* retain the publication error */ }
        throw error;
    }
}
