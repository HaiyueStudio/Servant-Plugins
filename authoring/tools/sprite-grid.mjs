// Encode a 3x2 straight-alpha sheet from six original indexed drawings.
import {writeFileSync} from 'node:fs';
import {crc32,deflateSync} from 'node:zlib';
function u32(x){const b=Buffer.alloc(4);b.writeUInt32BE(x);return b}
function chunk(kind,data){
  const payload=Buffer.concat([Buffer.from(kind),data]);
  return Buffer.concat([u32(data.length),payload,u32(crc32(payload))]);
}
export function png(path,w,h,pixel){
  const buf=Buffer.alloc(h*(1+4*w));
  for(let y=0;y<h;y++)for(let x=0;x<w;x++){
    const rgb=pixel(x,y);
    if(rgb!==undefined)buf.writeUInt32BE(rgb*256+255,y*(1+4*w)+1+4*x);
  }
  writeFileSync(path,Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),
  chunk('IHDR',Buffer.concat([u32(w),u32(h),Buffer.from([8,6,0,0,0])])),
  chunk('IDAT',deflateSync(buf,{level:9})),chunk('IEND',Buffer.alloc(0))]));
}
export function grid(path,draw){
  const images=Array.from({length:6},(_,i)=>draw(i));
  png(path,1536,1024,(x,y)=>{
    const col=Math.floor((x%512-16)/5),row=Math.floor((y%512-16)/5);
    if(col>=0&&col<96&&row>=0&&row<96)return images[Math.floor(x/512)+3*Math.floor(y/512)][row*96+col];
  });
}
if(process.argv.includes('--reserve'))grid('assets/reserve.png',i=>{
  const pixels=[];
  for(let y=0;y<96;y++)for(let x=0;x<96;x++){
    const d=Math.hypot(x-48,y-51),ink=0x213054;
    let c=d<32?ink:undefined;
    if(d<29)c=y>67?0x5bc2de:y<34?0xbceefa:0x80dbeb;
    if(Math.hypot(x-34,y-33)<5)c=0xffffff;
    const u=Math.abs(x-48);
    if(Math.hypot(u-18,y-54)<4)c=0xff9f97;
    if(i===1||i===2?Math.abs(u-11)<5&&Math.abs(y-46)<2:Math.hypot(u-11,(y-46)*.65)<3)c=ink;
    if(Math.abs(y-54+Math.abs(u)*.5)<1.5&&u<6)c=ink;
    if(i>2&&Math.hypot(x-78,y-47+(i-3)*7)<9)c=Math.hypot(x-78,y-47+(i-3)*7)<6?0x9ceef0:ink;
    pixels.push(c);
  }
  return pixels;
});
