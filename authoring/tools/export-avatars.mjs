// Run after the ignored Rust export_avatar_pages test. Rebind HYA headers,
// retaining the existing binary curve pool and all original timings.
import {readFileSync as read, writeFileSync as write,copyFileSync as copy} from 'node:fs';
const pages = [['think','sleep','pat'],['play','eat'],['controller'],['celebrate','praise'],['typing'],['run','lift','carry','toss','clap','ready','sad','tap'],['blast'],['ponder']];
const alias={celebrate:'win',ready:'clap',tap:'lift',blast:'sad',ponder:'think'};
for (const role of ['whale','maple']){
  const dir='../avatars/'+role+'/content/';
  const src=JSON.parse(read('assets/'+(role==='maple'?'maple':'pet')+'.json'));
  const manifest={avatar_format:1,id:'haiyue.'+role,version:JSON.parse(read(dir+'../package.json','utf8')).version,name:src.display_name,
    author:'Haiyue',license:'personal-preview',profile:'hya1-v3-sprite-512',
    anchors:{feet:[role==='maple'?.5625:.5,.93],head:[role==='maple'?.56:.5,.225]},
    pages:{base:{image:src.atlas,binding:role}},clips:{}};
  copy('assets/'+src.atlas,dir+src.atlas);
  for(const [i,name] of ['idle','wave'].entries()){
    copy('assets/'+src.actions[i],dir+name+'.hya');
    manifest.clips[name]={page:'base',file:name+'.hya'};
  }
  for(const [i,keys] of pages.entries()){
    const page='p'+i, image=page+'.png';
    manifest.pages[page]={image,binding:role};
    for(const key of keys){
      const raw=read('assets/daily/'+(alias[key]??key)+'.hya');
      const data=JSON.parse(raw.subarray(48,48+raw.readUInt32LE(12)));
      data[0][6][0]=role;
      data[0][6][1]=image;
      const json=Buffer.from(JSON.stringify(data)),offset=(48+json.length+3)&~3;
      const pool=raw.subarray(raw.readUInt32LE(16));
      const out=Buffer.alloc(offset+pool.length);
      raw.copy(out,0,0,48);
      json.copy(out,48);pool.copy(out,offset);
      for(const [p,v] of [[12,json.length],[16,offset],[24,out.length],[32,out.length]])out.writeUInt32LE(v,p);
      write(dir+key+'.hya',out);
      manifest.clips[key]={page,file:key+'.hya',...(i>=5?{layout:'gesture-v1'}:{})};
    }
  }
  write(dir+'avatar.json',JSON.stringify(manifest,null,2)+'\n');
}
