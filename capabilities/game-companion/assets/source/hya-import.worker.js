let r$1 = class r extends Error{code;path;name="AnimationFormatError";constructor(r,t,o="$"){super(`${t} (${o})`),this.code=r,this.path=o;}};

const t$1="org.haiyue.procedural-raster@1",r="haiyue-animation",n="1.0",s$2="org.haiyue.vector-shape@1",c$1=4096;function u$1(e,t="$.expression"){const r=E$1(e,t);1!==r.version&&j$1("Unsupported safe expression version.",`${t}.version`),"text"!==r.result&&j$1('Safe expression result must be "text".',`${t}.result`);const n=M$1(r.localCount,0,16,`${t}.localCount`);(!Array.isArray(r.instructions)||r.instructions.length<1||r.instructions.length>256)&&j$1("Safe expression must contain 1–256 instructions.",`${t}.instructions`);const o=r.instructions,a=o.map((e,r)=>function(e,t,r,n,o){const a=E$1(e,t),s=a.op;if("constant"===s){const e=a.value;return null!==e&&"number"!=typeof e&&"string"!=typeof e&&"boolean"!=typeof e&&j$1("Expression constant must be a number, string, boolean or null.",`${t}.value`),"number"!=typeof e||Number.isFinite(e)||j$1("Expression number constants must be finite.",`${t}.value`),"string"==typeof e&&e.length>c$1&&j$1("Expression string constant is too long.",`${t}.value`),Object.freeze({op:s,value:e})}if("time"===s||"text"===s||"pop"===s||"select"===s||"return"===s)return Object.freeze({op:s});if("branch.false"===s||"jump"===s){const e=M$1(a.target,n+1,o-1,`${t}.target`);return Object.freeze({op:s,target:e})}if("data"===s)return ("string"!=typeof a.resource||a.resource.length<1)&&j$1("Expression data resource must be a non-empty string.",`${t}.resource`),(!Array.isArray(a.path)||a.path.length<1||a.path.length>32||a.path.some(e=>"string"!=typeof e||e.length<1||e.length>128||k$1(e)))&&j$1("Expression data path is invalid or unsafe.",`${t}.path`),Object.freeze({op:s,resource:a.resource,path:Object.freeze([...a.path])});if("local.get"===s||"local.set"===s){const e=M$1(a.index,0,Math.max(0,r-1),`${t}.index`);return 0===r&&j$1("Expression local instruction requires at least one local.",`${t}.index`),Object.freeze({op:s,index:e})}if("unary"===s){const e=v$1(a.operator,["positive","negative","not"],`${t}.operator`);return Object.freeze({op:s,operator:e})}if("binary"===s){const e=v$1(a.operator,["add","subtract","multiply","divide","remainder","less","less-equal","greater","greater-equal","equal","not-equal","and","or"],`${t}.operator`);return Object.freeze({op:s,operator:e})}if("call"===s){const e=v$1(a.function,["abs","min","max","clamp","floor","ceil","round","sqrt","pow","sin","cos","tan","asin","acos","atan","atan2","log","exp","lerp","to-fixed"],`${t}.function`),r=M$1(a.argc,1,3,`${t}.argc`),n=function(e){return "min"===e||"max"===e?[1,2,3]:"clamp"===e||"lerp"===e?[3]:"pow"===e||"atan2"===e||"to-fixed"===e?[2]:[1]}(e);return n.includes(r)||j$1(`Expression function "${e}" does not accept ${r} arguments.`,`${t}.argc`),Object.freeze({op:s,function:e,argc:r})}j$1(`Unknown safe expression opcode "${String(s)}".`,`${t}.op`);}(e,`${t}.instructions[${r}]`,n,r,o.length));return function(e,t){"return"!==e[e.length-1]?.op&&j$1("Expression return must be the final instruction.",`${t}.instructions`);const r=new Map([[0,0]]),n=[0];for(;n.length>0;){const o=n.shift(),a=e[o],s=r.get(o),i="binary"===a.op?2:"select"===a.op?3:"call"===a.op?a.argc:"local.set"===a.op||"pop"===a.op||"unary"===a.op||"branch.false"===a.op||"return"===a.op?1:0,c="constant"===a.op||"time"===a.op||"text"===a.op||"data"===a.op||"local.get"===a.op||"unary"===a.op||"binary"===a.op||"select"===a.op||"call"===a.op?1:0;s<i&&j$1("Expression instruction stack underflow.",`${t}.instructions[${o}]`);const u=s-i+c;u>64&&j$1("Expression instruction stack limit exceeded.",`${t}.instructions[${o}]`),"return"===a.op&&1!==s&&j$1("Expression return requires exactly one result value.",`${t}.instructions[${o}]`);const p="return"===a.op?[]:"jump"===a.op?[a.target]:"branch.false"===a.op?[o+1,a.target]:[o+1];for(const a of p){a>=e.length&&j$1("Expression control flow leaves the program.",`${t}.instructions[${o}]`);const s=r.get(a);void 0!==s&&s!==u&&j$1("Expression control-flow branches must merge at the same stack depth.",`${t}.instructions[${a}]`),void 0===s&&(r.set(a,u),n.push(a));}}r.has(e.length-1)||j$1("Expression final return is unreachable.",`${t}.instructions`);r.size!==e.length&&j$1("Expression contains unreachable instructions.",`${t}.instructions`);}(a,t),Object.freeze({version:1,result:"text",localCount:n,instructions:Object.freeze(a)})}function l$1(e){return Object.freeze([...new Set(e.instructions.flatMap(e=>"data"===e.op?[e.resource]:[]))])}function k$1(e){return "__proto__"===e||"prototype"===e||"constructor"===e}function E$1(e,t){return (null===e||"object"!=typeof e||Array.isArray(e))&&j$1("Expected an expression object.",t),e}function M$1(e,t,r,n){return ("number"!=typeof e||!Number.isSafeInteger(e)||e<t||e>r)&&j$1(`Expected an integer from ${t} to ${r}.`,n),e}function v$1(e,t,r){return "string"==typeof e&&t.includes(e)||j$1(`Expected one of ${t.join(", ")}.`,r),e}function j$1(t,r){throw new r$1("E_ANIMATION_INVALID_FORMAT",t,r)}

let s$1 = class s{_handlers=new Map;register(s){if(i(s.id),this._handlers.has(s.id))throw new r$1("E_ANIMATION_INVALID_FORMAT",`Extension "${s.id}" is already registered.`,"$.extensions");this._handlers.set(s.id,s);let t=true;return ()=>{t&&(t=false,this._handlers.get(s.id)===s&&this._handlers.delete(s.id));}}get(e){return this._handlers.get(e)}has(e){return this._handlers.has(e)}};function t(e){return "shape2d"===e||"path2d"===e||"sprite2d"===e||"text2d"===e||"particle2d"===e||"audio"===e?null:e}function i(s){if(!/^[a-z0-9]+(?:[.-][a-z0-9]+)+@[1-9][0-9]*$/i.test(s))throw new r$1("E_ANIMATION_INVALID_FORMAT",`Extension id "${s}" must be a namespaced id with a major version suffix.`,"$.extensionsUsed")}

const d="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",l=(t,n="$resource")=>{throw new r$1("E_ANIMATION_INVALID_FORMAT",t,n)};function u(e){const t=[];for(let n=0;n<e.length;n+=12288){let o="";for(let t=n,i=Math.min(n+12288,e.length);t<i;t+=3){const n=e[t],i=e[t+1],a=e[t+2],r=n<<16|(i??0)<<8|(a??0);o+=d[r>>>18&63]+d[r>>>12&63]+(void 0===i?"=":d[r>>>6&63])+(void 0===a?"=":d[63&r]);}t.push(o);}return t.join("")}function f(e,t=67108864){("string"!=typeof e||e.length%4!=0||e.length>4*Math.ceil(t/3)||!/^[A-Za-z0-9+/]*={0,2}$/.test(e))&&l("Expected canonical base64 within the byte budget");const n=e.length/4*3-(e.endsWith("==")?2:e.endsWith("=")?1:0);n>t&&l("Resource exceeds byte budget");const o=new Uint8Array(n);let i=0;for(let t=0;t<e.length;t+=4){const a=d.indexOf(e[t])<<18|d.indexOf(e[t+1])<<12|("="===e[t+2]?0:d.indexOf(e[t+2]))<<6|("="===e[t+3]?0:d.indexOf(e[t+3]));i<n&&(o[i++]=a>>>16),i<n&&(o[i++]=a>>>8),i<n&&(o[i++]=a);}return (e.endsWith("==")&&15&d.indexOf(e[e.length-3])||e.endsWith("=")&&!e.endsWith("==")&&3&d.indexOf(e[e.length-2]))&&l("Non-canonical base64 padding bits"),o}function $(e,t=67108864){const n=/^data:([a-z0-9!#$&^_.+\-]+\/[a-z0-9!#$&^_.+\-]+);base64,([A-Za-z0-9+/]*={0,2})$/i.exec(e);return n||l("Expected a base64 media data URI"),Object.freeze({mediaType:n[1].toLowerCase(),bytes:f(n[2],t)})}function h(e,t){return /^[a-z0-9!#$&^_.+\-]+\/[a-z0-9!#$&^_.+\-]+$/i.test(t)||l("Invalid media type"),"data:"+t.toLowerCase()+";base64,"+u(e)}const v=new Uint32Array([1116352408,1899447441,3049323471,3921009573,961987163,1508970993,2453635748,2870763221,3624381080,310598401,607225278,1426881987,1925078388,2162078206,2614888103,3248222580,3835390401,4022224774,264347078,604807628,770255983,1249150122,1555081692,1996064986,2554220882,2821834349,2952996808,3210313671,3336571891,3584528711,113926993,338241895,666307205,773529912,1294757372,1396182291,1695183700,1986661051,2177026350,2456956037,2730485921,2820302411,3259730800,3345764771,3516065817,3600352804,4094571909,275423344,430227734,506948616,659060556,883997877,958139571,1322822218,1537002063,1747873779,1955562222,2024104815,2227730452,2361852424,2428436474,2756734187,3204031479,3329325298]),b=(e,t)=>e>>>t|e<<32-t;function k(e){const t=new Uint32Array([1779033703,3144134277,1013904242,2773480762,1359893119,2600822924,528734635,1541459225]),n=new Uint32Array(64),o=new Uint8Array(64),i=new DataView(o.buffer),a=Math.ceil((e.length+9)/64);for(let r=0;r<a;r++){const s=64*r;o.fill(0),o.set(e.subarray(s,Math.min(s+64,e.length))),s<=e.length&&e.length<s+64&&(o[e.length-s]=128),r===a-1&&(i.setUint32(56,Math.floor(e.length/536870912)),i.setUint32(60,8*e.length>>>0));for(let e=0;e<16;e++)n[e]=i.getUint32(4*e);for(let e=16;e<64;e++){const t=n[e-15],o=n[e-2],i=b(t,7)^b(t,18)^t>>>3,a=b(o,17)^b(o,19)^o>>>10;n[e]=n[e-16]+i+n[e-7]+a>>>0;}let[c,d,l,u,f,m,p,$]=Array.from(t);for(let e=0;e<64;e++){const t=$+(b(f,6)^b(f,11)^b(f,25))+(f&m^~f&p)+v[e]+n[e]>>>0,o=c&d^c&l^d&l;$=p,p=m,m=f,f=u+t>>>0,u=l,l=d,d=c,c=t+((b(c,2)^b(c,13)^b(c,22))+o>>>0)>>>0;}const h=[c,d,l,u,f,m,p,$];for(let e=0;e<8;e++)t[e]=t[e]+h[e]>>>0;}return Array.from(t,e=>e.toString(16).padStart(8,"0")).join("")}const x="$hya.blob",T=new TextEncoder,z=new TextDecoder("utf-8",{fatal:true}),w=(t,n="$binary.resources")=>{throw new r$1("E_ANIMATION_INVALID_BINARY",t,n)},A=t=>{throw new r$1("E_ANIMATION_LIMIT_EXCEEDED",t,"$binary.resources")},O=e=>4*Math.ceil(e/4);class S{maxBytes;blobs=[];hashes=new Map;bytes=0;constructor(e){this.maxBytes=e;}add(e){const t=k(e),n=this.hashes.get(t);if(void 0!==n)return n;this.bytes+e.length>this.maxBytes&&A("Embedded byte pool exceeds budget"),this.bytes+=e.length;const o=this.blobs.length;return this.hashes.set(t,o),this.blobs.push(e),o}}function R(e,t){return function e(n,o){if(o>128&&A("Metadata nesting exceeds 128"),Array.isArray(n))return n.map(t=>e(t,o+1));if(!n||"object"!=typeof n)return n;const i=n,a=Object.create(null);if(Object.hasOwn(i,x))return (Object.keys(i).some(e=>![x,"encoding","prefix"].includes(e))||!Number.isSafeInteger(i[x])||Number(i[x])<0||!["base64","data-uri","bytes"].includes(String(i.encoding)))&&w("Invalid blob reference"),"data-uri"!==i.encoding||"string"==typeof i.prefix&&/^data:[a-z0-9!#$&^_.+\-]+\/[a-z0-9!#$&^_.+\-]+;base64,$/i.test(i.prefix)||w("Invalid data URI prefix"),"data-uri"!==i.encoding&&void 0!==i.prefix&&w("Unexpected blob prefix"),{...i,[x]:t(Number(i[x]))};for(const[t,n]of Object.entries(i))a[t]=e(n,o+1);return a}(e,0)}function j(e,t,n,o,i=826366280,a=3){const r=o.maxInputBytes??67108864,s=n.reduce((e,t)=>e+t.length,0),c=[],d=new Set;let l=0;for(const e of n){const t=k(e);d.has(t)&&w("Duplicate physical blob"),d.add(t),c.push([t,l,e.length]),l+=e.length;}const u=T.encode(JSON.stringify([e,c]));u.length>(o.maxMetadataBytes??8388608)&&A("Metadata exceeds budget");const f=O(48+u.length),m=f+4*t.length,p=m+s;(!Number.isSafeInteger(p)||p>r||p>4294967295)&&A("Resource container exceeds byte budget");const $=new ArrayBuffer(p),h=new DataView($);h.setUint32(0,i,true),h.setUint16(4,a,true),h.setUint16(6,0,true),h.setUint32(8,48,true),h.setUint32(12,u.length,true),h.setUint32(16,f,true),h.setUint32(20,t.length,true),h.setUint32(24,m,true),h.setUint32(28,s,true),h.setUint32(32,p,true),h.setUint32(36,0,true),h.setUint32(40,0,true),h.setUint32(44,0,true),new Uint8Array($,48,u.length).set(u),new Float32Array($,f,t.length).set(t);const g=new Uint8Array($,m,s);l=0;for(const e of n)g.set(e,l),l+=e.length;return $}function E(e,t={},n=826366280,o=3){const i=t.maxInputBytes??67108864;e.byteLength>i&&A("Resource container exceeds input budget"),e.byteLength<48&&w("Truncated resource container");const a=new DataView(e);a.getUint32(0,true)===n&&a.getUint16(4,true)===o&&0===a.getUint16(6,true)||w(`Unsupported resource container version ${a.getUint16(4,true)}.${a.getUint16(6,true)}; expected ${o}.0`);const r=a.getUint32(8,true),s=a.getUint32(12,true),c=a.getUint32(16,true),d=a.getUint32(20,true),l=a.getUint32(24,true),u=a.getUint32(28,true);(a.getUint32(32,true)!==e.byteLength||[36,40,44].some(e=>0!==a.getUint32(e,true)))&&w("Invalid container length, flags or reserved bytes"),s>(t.maxMetadataBytes??8388608)&&A("Metadata exceeds budget"),(48!==r||r+s>e.byteLength||c!==O(r+s)||l!==c+4*d||l>e.byteLength||u!==e.byteLength-l)&&w("Non-canonical byte ranges");for(let e=r+s;e<c;e++)0!==a.getUint8(e)&&w("Nonzero alignment padding");let f;try{f=JSON.parse(z.decode(new Uint8Array(e,r,s)));}catch{w("Invalid resource metadata JSON");}Array.isArray(f)&&2===f.length&&Array.isArray(f[1])||w("Invalid resource envelope metadata");const m=f;m[1].length>(t.maxResources??1e4)+(t.maxComponents??2e5)&&A("Too many embedded blobs");const p=[],$=new Set;let h=0;for(const t of m[1]){(!Array.isArray(t)||3!==t.length||"string"!=typeof t[0]||!/^[a-f0-9]{64}$/.test(t[0])||!Number.isSafeInteger(t[1])||!Number.isSafeInteger(t[2])||t[1]!==h||t[2]<0||t[2]>u-h)&&w("Invalid physical blob table");const[n,o,i]=t,a=new Uint8Array(e,l+o,i);$.has(n)&&w("Duplicate physical blob"),k(a)!==n&&w("Embedded resource SHA-256 mismatch"),$.add(n),p.push(a),h+=i;}h!==u&&w("Unreferenced bytes in physical pool");const g=new Set;return R(m[0],e=>(e>=p.length&&w("Blob reference exceeds pool"),g.add(e),e)),g.size!==p.length&&w("Unreferenced physical blobs"),Object.freeze({metadata:m[0],floats:new Float32Array(e,c,d),blobs:Object.freeze(p)})}const N=["square","ramp-up","ramp-down","triangle","round","smooth"],C=["characters","characters-excluding-spaces","words","lines"];let I$1 = class I{path;constructor(e){this.path=e;}fail(t){throw new r$1("E_ANIMATION_INVALID_FORMAT","Invalid effect descriptor: "+t,this.path+"."+t)}record(e,t,n="object"){e&&"object"==typeof e&&!Array.isArray(e)||this.fail(n);const o=e;if(t)for(const e of Object.keys(o))t.includes(e)||this.fail(n+"."+e);return o}number(e,t,n,o){return ("number"!=typeof e||!Number.isFinite(e)||e<t||e>n)&&this.fail(o),e}vector(e,t,n,o,i){return Array.isArray(e)&&e.length===t||this.fail(i),Object.freeze(e.map(e=>this.number(e,n,o,i)))}};const M="org.haiyue.particle-dynamics@1";function U(e,t="$.dynamics"){const n=new I$1(t),o=n.record(e,["version","rotation","angularVelocity","alignToVelocity","aspectRatio","sizeOverLife","opacityOverLife","colorOverLife","colorMin","colorMax","drag","prewarm","initialDirectionNoise","turbulence","flipbook","trail","depth"]),i=e=>n.fail(e),a=(e,t,o,i)=>n.number(e,t,o,i),r=(e,t)=>{const o=n.vector(e,2,-1/0,1/0,t);return o[0]>o[1]&&i(t),o};1!==o.version&&i("version");for(const e of ["rotation","angularVelocity"])if(void 0!==o[e]){r(o[e],e).every(e=>Math.abs(e)<=34028234663852886e22)||i(e);} void 0!==o.alignToVelocity&&"boolean"!=typeof o.alignToVelocity&&i("alignToVelocity");for(const[e,t,n]of [["aspectRatio",.001,1e3],["drag",0,100],["prewarm",0,20]]) void 0!==o[e]&&a(o[e],t,n,e);for(const[e,t,n]of [["sizeOverLife",2,16],["opacityOverLife",2,1],["colorOverLife",5,1]]){const r=o[e];if(void 0===r)continue;(!Array.isArray(r)||r.length<2*t||r.length>32*t||r.length%t)&&i(e);const s=r;0===s[0]&&1===s[s.length-t]||i(e);for(let o=0;o<s.length;o+=t){const r=a(s[o],0,1,e);o&&r<=Number(s[o-t])&&i(e);for(let i=1;i<t;i++)a(s[o+i],0,n,e);}}if(void 0===o.colorMin!=(void 0===o.colorMax)&&i("color range"),void 0!==o.colorMin){const e=n.vector(o.colorMin,4,0,1,"colorMin"),t=n.vector(o.colorMax,4,0,1,"colorMax");e.some((e,n)=>e>t[n])&&i("color range");}if(void 0!==o.initialDirectionNoise){const e=n.record(o.initialDirectionNoise,["amplitude","frequency","phase","seed"],"initialDirectionNoise");a(e.amplitude,2*-Math.PI,2*Math.PI,"initialDirectionNoise amplitude"),a(e.frequency,0,100,"initialDirectionNoise frequency");const t=n.vector(e.phase,2,-1e4,1e4,"initialDirectionNoise phase");t[0]>t[1]&&i("initialDirectionNoise phase"),Number.isSafeInteger(e.seed)||i("initialDirectionNoise seed");}if(void 0!==o.turbulence){const e=n.record(o.turbulence,["strength","frequency","speed","seed"],"turbulence");n.vector(e.strength,2,0,1e4,"turbulence strength"),a(e.frequency,1e-6,100,"turbulence frequency"),a(e.speed,0,100,"turbulence speed"),Number.isSafeInteger(e.seed)||i("turbulence seed");}if(void 0!==o.flipbook){const e=n.record(o.flipbook,["columns","rows","frames","fps","mode","randomStart","blend"],"flipbook");for(const t of ["columns","rows","frames"])Number.isInteger(a(e[t],1,4096,t))||i(t);(Number(e.frames)>Number(e.columns)*Number(e.rows)||!["loop","lifetime","random-frame"].includes(String(e.mode)))&&i("flipbook frames"),a(e.fps,0,240,"flipbook fps"),void 0!==e.randomStart&&"boolean"!=typeof e.randomStart&&i("flipbook randomStart"),void 0!==e.blend&&"boolean"!=typeof e.blend&&i("flipbook blend");}if(void 0!==o.trail){const e=n.record(o.trail,["seconds","maxLength","axis"],"trail");a(e.seconds,0,10,"trail seconds"),a(e.maxLength,0,1e4,"trail maxLength"),void 0!==e.axis&&"x"!==e.axis&&"y"!==e.axis&&i("trail axis");}if(void 0!==o.depth){const e=n.record(o.depth,["range","distance"],"depth"),t=r(e.range,"depth range"),s=a(e.distance,.001,1e7,"depth distance");(!t.every(e=>Math.abs(e)<=34028234663852886e22)||Math.fround(t[0])<=.001-s)&&i("depth near plane");}return Object.freeze(structuredClone(o))}const F="org.haiyue.image-effects@1";function _(e,t="$.extensions.org.haiyue.image-effects@1"){const n=new I$1(t),o=n.record(e,["version","content","composition"]);1!==o.version&&n.fail("version");const i=e=>{const t=n.record(e),o=t.kind,i="displacement"===o,a="bloom"===o;i||a||"local-contrast"===o||n.fail("kind"),n.record(t,i?["kind","normal","mask","strength","normalScale","secondaryScale","flow1","flow2"]:["kind","strength","radius","sigma","downsample",...a?["threshold","saturation","response"]:[]]),n.number(t.strength,0,i?.25:8,"strength");const r={...t};if(i){for(const e of ["normal",...void 0===t.mask?[]:["mask"]])("string"!=typeof t[e]||!t[e].length||t[e].length>256)&&n.fail(e);for(const e of ["normalScale","flow1","flow2"])r[e]=n.vector(t[e],2,-1e4,1e4,e);n.number(t.secondaryScale,.001,100,"secondaryScale");}else n.number(t.radius,0,128,"radius"),a&&n.number(t.threshold,0,1,"threshold"),void 0!==t.sigma&&n.number(t.sigma,.01,128,"sigma"),void 0===t.downsample||Number.isInteger(n.number(t.downsample,1,8,"downsample"))||n.fail("downsample"),void 0!==t.saturation&&n.number(t.saturation,0,2,"saturation"),void 0!==t.response&&"normalized"!==t.response&&"multiply"!==t.response&&n.fail("response");return Object.freeze(r)},a=(e,t)=>void 0===e?Object.freeze([]):((!Array.isArray(e)||e.length>8)&&n.fail(t),Object.freeze(e.map(i)));return Object.freeze({version:1,content:a(o.content,"content"),composition:a(o.composition,"composition")})}const D="org.haiyue.animation-state-machine@1";const me=Object.freeze({maxInputBytes:67108864,maxMetadataBytes:8388608,maxNodes:1e5,maxComponents:2e5,maxTracks:2e5,maxKeyframes:5e6,maxResources:1e4,maxPathValues:1e7,maxTextCharacters:5e6,maxParticleCapacity:2e6});function pe(e){return void 0===e.maxInputBytes&&void 0===e.maxMetadataBytes&&void 0===e.maxNodes&&void 0===e.maxComponents&&void 0===e.maxTracks&&void 0===e.maxKeyframes&&void 0===e.maxResources&&void 0===e.maxPathValues&&void 0===e.maxTextCharacters&&void 0===e.maxParticleCapacity?me:{maxInputBytes:lt(e.maxInputBytes,me.maxInputBytes,"maxInputBytes"),maxMetadataBytes:lt(e.maxMetadataBytes,me.maxMetadataBytes,"maxMetadataBytes"),maxNodes:lt(e.maxNodes,me.maxNodes,"maxNodes"),maxComponents:lt(e.maxComponents,me.maxComponents,"maxComponents"),maxTracks:lt(e.maxTracks,me.maxTracks,"maxTracks"),maxKeyframes:lt(e.maxKeyframes,me.maxKeyframes,"maxKeyframes"),maxResources:lt(e.maxResources,me.maxResources,"maxResources"),maxPathValues:lt(e.maxPathValues,me.maxPathValues,"maxPathValues"),maxTextCharacters:lt(e.maxTextCharacters,me.maxTextCharacters,"maxTextCharacters"),maxParticleCapacity:lt(e.maxParticleCapacity,me.maxParticleCapacity,"maxParticleCapacity")}}function $e(o,i,a,r$2){const s=pe(i),c=qe(o,"$");if(c.format!==r&&ft(`format must be "${r}".`,"$.format"),c.version!==n)throw new r$1("E_ANIMATION_UNSUPPORTED_VERSION",`Unsupported animation version "${String(c.version)}".`,"$.version");const d=qe(c.canvas,"$.canvas"),l=Object.freeze({width:et(d.width,"$.canvas.width"),height:et(d.height,"$.canvas.height"),coordinateSystem:ct(d.coordinateSystem,["screen-y-down"],"$.canvas.coordinateSystem")}),u=et(c.duration,"$.duration"),f=void 0===c.frameRate?void 0:et(c.frameRate,"$.frameRate"),m=void 0===c.endBehavior?"loop":ct(c.endBehavior,["hold","loop","destroy"],"$.endBehavior"),p=Pe(c.resources??[],"$.resources");ut(p.length,s.maxResources,"resources","$.resources");const $=new Set,h=p.map((e,t)=>Ce(e,t,$)),g=Pe(c.nodes,"$.nodes");ut(g.length,s.maxNodes,"nodes","$.nodes");const y=new Set;let v=0,b=0,k=0,x=0;const T=g.map((e,t)=>{const n=function(e,t,n,o,i){const a=`$.nodes[${t}]`,r=qe(e,a),s=ot(r.id,`${a}.id`);n.has(s)&&ft(`Duplicate node id "${s}".`,`${a}.id`);n.add(s);const c=void 0===r.start?0:tt(r.start,`${a}.start`),d=void 0===r.duration?void 0:et(r.duration,`${a}.duration`),l=void 0===r.transform?void 0:xe(r.transform,`${a}.transform`),u=void 0===r.components?void 0:Pe(r.components,`${a}.components`).map((e,t)=>ze(e,`${a}.components[${t}]`,o,i)),f=void 0===r.effects?void 0:we(r.effects,`${a}.effects`,true===o.copyFloatData);return Object.freeze({id:s,..."string"==typeof r.name?{name:r.name}:{},...void 0!==r.parent?{parent:ot(r.parent,`${a}.parent`)}:{},...0!==c?{start:c}:{},...void 0!==d?{duration:d}:{},...l?{transform:l}:{},...void 0!==r.composite?{composite:je(r.composite,`${a}.composite`,true===o.copyFloatData)}:{},...f?{effects:f}:{},...u?{components:Object.freeze(u)}:{},...void 0!==r.extensions?{extensions:Object.freeze({...qe(r.extensions,`${a}.extensions`)})}:{}})}(e,t,y,i,(e,n)=>{"path"===e?(b+=n,ut(b,s.maxPathValues,"path values",`$.nodes[${t}].components`)):"text"===e?(k+=n,ut(k,s.maxTextCharacters,"text characters",`$.nodes[${t}].components`)):(x+=n,ut(x,s.maxParticleCapacity,"particle capacity",`$.nodes[${t}].components`));});return v+=n.components?.length??0,ut(v,s.maxComponents,"components",`$.nodes[${t}].components`),n}),z=Pe(c.tracks??[],"$.tracks");ut(z.length,s.maxTracks,"tracks","$.tracks");let w=0;const A=z.map((e,t)=>Ne(e,t,y,u,true===i.copyFloatData,e=>{w+=e,ut(w,s.maxKeyframes,"keyframes",`$.tracks[${t}].times`);})),O=Ve(c.extensionsUsed??[],"$.extensionsUsed"),S=Ve(c.extensionsRequired??[],"$.extensionsRequired"),R=void 0===c.extensions?{}:qe(c.extensions,"$.extensions");return he({..."string"==typeof c.name?{name:c.name}:{},canvas:l,duration:u,...void 0!==f?{frameRate:f}:{},endBehavior:m,resources:h,nodes:T,tracks:A,extensionsUsed:O,extensionsRequired:S,extensions:R},i,a,r$2)}function he(r$2,d,l,u,f=false){r$2.extensionsUsed.includes(D)&&!(D in r$2.extensions)&&ft(`Built-in extension "${D}" requires document data.`,`$.extensions.${D}`);let m=0,p=0;for(const e of r$2.nodes)for(const t of e.components??[])"particle2d"===t.type&&t.dynamics&&!r$2.extensionsRequired.includes(M)&&ft("Particle dynamics must be required explicitly.","$.extensionsRequired");if(r$2.extensionsUsed.includes(F)||F in r$2.extensions){r$2.extensionsRequired.includes(F)||ft("Image effects must be required explicitly.","$.extensionsRequired");const e=_(r$2.extensions[F]);for(const t of [...e.content,...e.composition])if("displacement"===t.kind)for(const e of [t.normal,t.mask])if(void 0!==e){const t=r$2.resources.find(t=>t.id===e);t&&"image"===t.type&&"linear"===t.colorSpace||ft("Displacement inputs must reference linear image data.","$.extensions."+F);}}for(const e of r$2.nodes)for(const t of e.components??[])if(t.type===t$1){const e=t;m++,p+=e.size[0]*e.size[1],(m>8||p>1048576)&&ft("Procedural raster document budget exceeded.","$.nodes");}const $=!f&&r$2.nodes.some(e=>void 0!==e.parent),h=!f&&r$2.nodes.some(e=>void 0!==e.composite);if(!f&&($||h)){const e=new Set(r$2.nodes.map(e=>e.id));$&&function(e,t){const n=new Map(e.map((e,t)=>[e.id,t])),o=new Uint8Array(e.length);for(let i=0;i<e.length;i++){const a=e[i];if(a.parent&&!t.has(a.parent)&&ft(`Node references missing parent "${a.parent}".`,`$.nodes[${i}].parent`),0!==o[i])continue;let r=i;for(;void 0!==r&&0===o[r];){o[r]=1;const t=e[r].parent;r=void 0===t?void 0:n.get(t);}for(void 0!==r&&1===o[r]&&ft("Node hierarchy contains a cycle.",`$.nodes[${i}].parent`),r=i;void 0!==r&&1===o[r];){o[r]=2;const t=e[r].parent;r=void 0===t?void 0:n.get(t);}}}(r$2.nodes,e),h&&function(e,t){const n=new Map(e.map((e,t)=>[e.id,t])),o=[];for(let i=0;i<e.length;i++){const a=e[i],r=Me(a.composite);for(let e=0;e<r.length;e++){const n=r[e].source,o=Ue(i,a.composite,e);t.has(n)||ft(`Composite references missing source node "${n}".`,o),n===a.id&&ft("Composite source cannot reference its own node.",o);}o.push(r.map(e=>n.get(e.source)));}Ie(o,e=>ft("Composite graph contains a cycle.",`$.nodes[${e}].composite`));}(r$2.nodes,e);}const g=r$2.nodes.some(e=>e.components?.some(e=>"sprite2d"===e.type||"particle2d"===e.type||"audio"===e.type||"text2d"===e.type&&(()=>{const t=e;return void 0!==t.fontResource||void 0!==t.expression||true===t.documents?.some(e=>void 0!==e.fontResource)||true===t.styleRuns?.some(e=>void 0!==e.fontResource)})())),y=g?new Set(r$2.resources.map(e=>e.id)):void 0,v=g?new Map(r$2.resources.map(e=>[e.id,e])):void 0;for(let e=0;e<r$2.nodes.length;e++){const t=r$2.nodes[e],n=t.start??0;(n>r$2.duration||n+(t.duration??r$2.duration-n)>r$2.duration+1e-6)&&ft("Node time range must fit inside the composition duration.",`$.nodes[${e}]`);const o=Me(t.composite);for(let n=0;n<o.length;n++){const i=o[n].expansionTrack;i&&ke(i.times,`$.nodes[${e}].composite${"layers"in t.composite?`.layers[${n}]`:""}.expansionTrack.times`,r$2.duration);}for(let n=0;n<(t.components?.length??0);n++){const o=t.components[n];o.type===s$2?ge(o,`$.nodes[${e}].components[${n}]`,r$2.duration):"org.haiyue.vector-path-morph@1"===o.type&&ke(o.times,`$.nodes[${e}].components[${n}].times`,r$2.duration);const s="sprite2d"===o.type?o:void 0;if(s?.uvRectTrack&&ke(s.uvRectTrack.times,`$.nodes[${e}].components[${n}].uvRectTrack.times`,r$2.duration),"text2d"===o.type){const t=o;ye(t,`$.nodes[${e}].components[${n}]`,r$2.duration);const i=[t.fontResource,...t.documents?.map(e=>e.fontResource)??[],...t.styleRuns?.map(e=>e.fontResource)??[]].filter(e=>void 0!==e);for(const t of i)y.has(t)||ft(`Text component references missing font resource "${t}".`,`$.nodes[${e}].components[${n}].fontResource`),"binary"!==v.get(t)?.type&&ft(`Text font resource "${t}" must have type "binary".`,`$.nodes[${e}].components[${n}].fontResource`);for(const o of t.expression?l$1(t.expression):[]){const t=`$.nodes[${e}].components[${n}].expression`;y.has(o)||ft(`Text expression references missing data resource "${o}".`,t);const i=v.get(o);"binary"===i?.type&&/^application\/json(?:$|;)/i.test(i.mimeType??"")||ft(`Text expression data resource "${o}" must be JSON binary data.`,t);}}const c="sprite2d"===o.type||"particle2d"===o.type?o.resource:void 0;"string"!=typeof c||y.has(c)||ft(`Component references missing resource "${c}".`,`$.nodes[${e}].components[${n}].resource`),"string"==typeof c&&"image"!==v.get(c)?.type&&ft(`Component resource "${c}" must have type "image".`,`$.nodes[${e}].components[${n}].resource`);const d="audio"===o.type?o.resource:void 0;"string"==typeof d&&"audio"!==v.get(d)?.type&&ft(`Audio resource "${d}" must have type "audio".`,`$.nodes[${e}].components[${n}].resource`);}for(let n=0;n<(t.effects?.length??0);n++)ve(t.effects[n],`$.nodes[${e}].effects[${n}]`,r$2.duration);}if(r$2.extensionsUsed.length>0||r$2.extensionsRequired.length>0){const t$2=new Set(r$2.extensionsUsed);for(const e of r$2.extensionsUsed)i(e);for(const n of r$2.extensionsRequired)if(i(n),t$2.has(n)||ft(`Required extension "${n}" must also appear in extensionsUsed.`,"$.extensionsRequired"),n!==D&&n!==t$1&&n!==M&&n!==F&&!d.extensions?.has(n))throw new r$1("E_ANIMATION_MISSING_EXTENSION",`Required extension "${n}" is not registered.`,"$.extensionsRequired");for(let e=0;e<r$2.nodes.length;e++){const n=r$2.nodes[e].components??[];for(let o=0;o<n.length;o++){const i=t(n[o].type);i&&!t$2.has(i)&&ft(`Extension component "${i}" must be declared in extensionsUsed.`,`$.nodes[${e}].components[${o}].type`);}}for(const e of r$2.extensionsUsed){const t=e===D?void 0:d.extensions?.get(e);t?.validateDocument&&e in r$2.extensions&&t.validateDocument(r$2.extensions[e],Fe(e,`$.extensions.${e}`));}}else for(let e=0;e<r$2.nodes.length;e++){const t$1=r$2.nodes[e].components??[];for(let n=0;n<t$1.length;n++){const o=t(t$1[n].type);o&&ft(`Extension component "${o}" must be declared in extensionsUsed.`,`$.nodes[${e}].components[${n}].type`);}}return Object.freeze({format:r,version:n,...r$2,resources:Object.freeze(r$2.resources),nodes:Object.freeze(r$2.nodes),tracks:Object.freeze(r$2.tracks),extensionsUsed:Object.freeze(r$2.extensionsUsed),extensionsRequired:Object.freeze(r$2.extensionsRequired),extensions:Object.freeze({...r$2.extensions}),source:l,...u?{backingBuffer:u}:{}})}function ge(e,t,n){const o=(e,o,i)=>{if(e)for(const a of i){const i=e[a];i&&ke(i.times,`${t}.${o}${a}.times`,n);}};o(e,"",["morph"]),o(e.fill,"fill.","solid"===e.fill?.kind?["colorTrack","opacityTrack"]:["startTrack","endTrack","stopsTrack","opacityTrack"]),o(e.stroke,"stroke.",["colorTrack","opacityTrack","widthTrack","dashOffsetTrack"]),o(e.stroke?.gradient,"stroke.gradient.",["startTrack","endTrack","stopsTrack","opacityTrack"]);for(let t=0;t<(e.modifiers?.length??0);t++){const n=e.modifiers[t];o(n,`modifiers[${t}].`,"trim-path"===n.kind?["startTrack","endTrack","offsetTrack"]:["radiusTrack"]);}}function ye(e,t,n){const o=e.documents??[],i=o[o.length-1];i&&i.time>Math.max(n,Math.fround(n))&&ft("Text document time exceeds the composition duration.",`${t}.documents[${o.length-1}].time`),be(e,t,["paragraphSpacingTrack"],n);for(let o=0;o<(e.styleRuns?.length??0);o++)be(e.styleRuns[o],`${t}.styleRuns[${o}]`,["fontSizeTrack","lineHeightTrack","trackingTrack"],n);for(let o=0;o<(e.animators?.length??0);o++){const i=e.animators[o];be(i.selector,`${t}.animators[${o}].selector`,["startTrack","endTrack","offsetTrack","amountTrack"],n),be(i,`${t}.animators[${o}]`,["positionTrack","scaleTrack","rotationTrack","opacityTrack","fillColorTrack","trackingTrack"],n);}}function ve(e,t,n){be(e,t,"tint"===e.kind?["blackTrack","whiteTrack","amountTrack"]:"fill"===e.kind?["colorTrack","opacityTrack"]:"opacity"===e.kind?["opacityTrack"]:"color-matrix"===e.kind?["matrixTrack"]:"blur"===e.kind?["radiusTrack"]:["colorTrack","opacityTrack","offsetTrack","blurTrack"],n);}function be(e,t,n,o){for(const i of n){const n=e[i];n&&ke(n.times,`${t}.${i}.times`,o);}}function ke(e,t,n){const o=e[e.length-1];void 0!==o&&o>Math.max(n,Math.fround(n))&&ft("Vector track time exceeds the composition duration.",`${t}[${e.length-1}]`);}function xe(e,t){const n=qe(e,t),o=void 0===n.opacity?void 0:nt(n.opacity,`${t}.opacity`);return Object.freeze({...void 0!==n.position?{position:He(n.position,`${t}.position`)}:{},...void 0!==n.rotation?{rotation:Ye(n.rotation,`${t}.rotation`)}:{},...void 0!==n.scale?{scale:He(n.scale,`${t}.scale`)}:{},...void 0!==n.anchor?{anchor:He(n.anchor,`${t}.anchor`)}:{},...void 0!==o?{opacity:o}:{}})}function Te(e,t){return xe(e,t)}function ze(t$2,n,a,d){const l=qe(t$2,n),u=ot(l.type,`${n}.type`);if("shape2d"===u)return Object.freeze({type:u,shape:ct(l.shape,["rect","ellipse"],`${n}.shape`),size:We(l.size,`${n}.size`),fill:Ge(l.fill,`${n}.fill`),...void 0!==l.position?{position:He(l.position,`${n}.position`)}:{}});if("path2d"===u){const e=ot(l.commands,`${n}.commands`).toUpperCase();/^[MLQCZ]+$/.test(e)&&"M"===e[0]||ft("Path commands must start with M and contain only M, L, Q, C, Z.",`${n}.commands`),Le(e,`${n}.commands`),d("path",_e(l.values,`${n}.values`));const t=De(l.values,`${n}.values`,true===a.copyFloatData),o=Be(e);return t.length!==o&&ft(`Path values length must be ${o} for command stream "${e}".`,`${n}.values`),e.includes("Z")||ft("Filled path must contain at least one closed contour (Z).",`${n}.commands`),Object.freeze({type:u,commands:e,values:t,fill:Ge(l.fill,`${n}.fill`),fillRule:void 0===l.fillRule?"nonzero":ct(l.fillRule,["nonzero","evenodd"],`${n}.fillRule`),tolerance:void 0===l.tolerance?.35:et(l.tolerance,`${n}.tolerance`)})}if("sprite2d"===u){const e=void 0===l.uvRectTrack?void 0:Oe(l.uvRectTrack,`${n}.uvRectTrack`,4,true===a.copyFloatData);return e&&"step"!==e.interpolation&&ft("Sprite uvRectTrack requires step interpolation.",`${n}.uvRectTrack.interpolation`),e&&function(e,t){for(let n=0;n<e.times.length;n++){const o=4*n;Xe([e.values[o],e.values[o+1],e.values[o+2],e.values[o+3]],`${t}.values[${o}..${o+3}]`);}}(e,`${n}.uvRectTrack`),Object.freeze({type:u,resource:ot(l.resource,`${n}.resource`),size:We(l.size,`${n}.size`),...void 0!==l.position?{position:He(l.position,`${n}.position`)}:{},...void 0!==l.tint?{tint:Ge(l.tint,`${n}.tint`)}:{},...void 0!==l.uvRect?{uvRect:Xe(l.uvRect,`${n}.uvRect`)}:{},...e?{uvRectTrack:e}:{}})}if("text2d"===u){"string"!=typeof l.text&&ft("Expected text to be a string.",`${n}.text`),d("text",l.text.length);const e=void 0===l.resolutionScale?void 0:et(l.resolutionScale,`${n}.resolutionScale`);void 0!==e&&e>4&&ft("resolutionScale must be at most 4.",`${n}.resolutionScale`);const t=void 0===l.documents?void 0:function(e,t){const n=Pe(e,t);(n.length<1||n.length>128)&&ft("Text documents must contain 1–128 keyframes.",t);let o=-1;return Object.freeze(n.map((e,n)=>{const i=`${t}[${n}]`,a=qe(e,i),r=tt(a.time,`${i}.time`);return r<=o&&ft("Text document times must be strictly increasing.",`${i}.time`),o=r,"string"!=typeof a.text&&ft("Expected text to be a string.",`${i}.text`),Object.freeze({time:r,text:a.text,...void 0===a.fontFamily?{}:{fontFamily:ot(a.fontFamily,`${i}.fontFamily`)},...void 0===a.fontSize?{}:{fontSize:et(a.fontSize,`${i}.fontSize`)},...void 0===a.fontWeight?{}:{fontWeight:it(a.fontWeight,`${i}.fontWeight`)},...void 0===a.fontStyle?{}:{fontStyle:ct(a.fontStyle,["normal","italic"],`${i}.fontStyle`)},...void 0===a.fontResource?{}:{fontResource:ot(a.fontResource,`${i}.fontResource`)},...void 0===a.lineHeight?{}:{lineHeight:et(a.lineHeight,`${i}.lineHeight`)},...void 0===a.tracking?{}:{tracking:Ye(a.tracking,`${i}.tracking`)},...void 0===a.textAlign?{}:{textAlign:ct(a.textAlign,["left","center","right"],`${i}.textAlign`)},...void 0===a.color?{}:{color:Ge(a.color,`${i}.color`)}})}))}(l.documents,`${n}.documents`),o=void 0===l.animators?void 0:function(e,t,n){const o=Pe(e,t);(o.length<1||o.length>16)&&ft("Text animators must contain 1–16 entries.",t);return Object.freeze(o.map((e,o)=>{const i=`${t}[${o}]`,a=qe(e,i),r=`${i}.selector`,s=qe(a.selector,r),c=void 0===s.amount?void 0:Ye(s.amount,`${r}.amount`);return void 0!==c&&(c<-1||c>1)&&ft("Text selector amount must be in [-1, 1].",`${r}.amount`),Object.freeze({selector:Object.freeze({start:Ye(s.start,`${r}.start`),end:Ye(s.end,`${r}.end`),...void 0===s.offset?{}:{offset:Ye(s.offset,`${r}.offset`)},...void 0===s.units?{}:{units:ct(s.units,["percent","index"],`${r}.units`)},...void 0===c?{}:{amount:c},...void 0===s.shape?{}:{shape:ct(s.shape,N,`${r}.shape`)},...void 0===s.basedOn?{}:{basedOn:ct(s.basedOn,C,`${r}.basedOn`)},...void 0===s.easing?{}:{easing:Ge(s.easing,`${r}.easing`)},...void 0===s.smoothness?{}:{smoothness:nt(s.smoothness,`${r}.smoothness`)},...void 0===s.randomSeed?{}:{randomSeed:st(s.randomSeed,0,4294967295,`${r}.randomSeed`)},...Ae(s,"startTrack",r,1,n),...Ae(s,"endTrack",r,1,n),...Ae(s,"offsetTrack",r,1,n),...Ae(s,"amountTrack",r,1,n)}),...void 0===a.position?{}:{position:He(a.position,`${i}.position`)},...void 0===a.scale?{}:{scale:He(a.scale,`${i}.scale`)},...void 0===a.rotation?{}:{rotation:Ye(a.rotation,`${i}.rotation`)},...void 0===a.opacity?{}:{opacity:nt(a.opacity,`${i}.opacity`)},...void 0===a.fillColor?{}:{fillColor:Ge(a.fillColor,`${i}.fillColor`)},...void 0===a.tracking?{}:{tracking:Ye(a.tracking,`${i}.tracking`)},...Ae(a,"positionTrack",i,2,n),...Ae(a,"scaleTrack",i,2,n),...Ae(a,"rotationTrack",i,1,n),...Ae(a,"opacityTrack",i,1,n),...Ae(a,"fillColorTrack",i,4,n),...Ae(a,"trackingTrack",i,1,n)})}))}(l.animators,`${n}.animators`,true===a.copyFloatData),i=void 0===l.styleRuns?void 0:function(e,t,n,o){const i=Pe(e,n);(i.length<1||i.length>4096)&&ft("Text styleRuns must contain 1–4096 entries.",n);let a=0;return Object.freeze(i.map((e,i)=>{const r=`${n}[${i}]`,s=qe(e,r),c=st(s.start,0,t,`${r}.start`),d=st(s.end,0,t,`${r}.end`);return d<=c&&ft("Text style run end must be greater than start.",`${r}.end`),c<a&&ft("Text style runs must be ordered and non-overlapping.",`${r}.start`),a=d,Object.freeze({start:c,end:d,...void 0===s.fontFamily?{}:{fontFamily:ot(s.fontFamily,`${r}.fontFamily`)},...void 0===s.fontSize?{}:{fontSize:et(s.fontSize,`${r}.fontSize`)},...Ae(s,"fontSizeTrack",r,1,o),...void 0===s.fontWeight?{}:{fontWeight:it(s.fontWeight,`${r}.fontWeight`)},...void 0===s.fontStyle?{}:{fontStyle:ct(s.fontStyle,["normal","italic"],`${r}.fontStyle`)},...void 0===s.fontResource?{}:{fontResource:ot(s.fontResource,`${r}.fontResource`)},...void 0===s.lineHeight?{}:{lineHeight:et(s.lineHeight,`${r}.lineHeight`)},...Ae(s,"lineHeightTrack",r,1,o),...void 0===s.tracking?{}:{tracking:Ye(s.tracking,`${r}.tracking`)},...Ae(s,"trackingTrack",r,1,o),...void 0===s.color?{}:{color:Ge(s.color,`${r}.color`)},...void 0===s.lineBackground?{}:{lineBackground:Ke(s.lineBackground,`${r}.lineBackground`)}})}))}(l.styleRuns,l.text.length,`${n}.styleRuns`,true===a.copyFloatData),s=void 0===l.expression?void 0:u$1(l.expression,`${n}.expression`);if(t)for(const e of t)d("text",e.text.length);return Object.freeze({type:u,text:l.text,size:We(l.size,`${n}.size`),color:Ge(l.color,`${n}.color`),...void 0!==l.position?{position:He(l.position,`${n}.position`)}:{},...void 0!==l.fontFamily?{fontFamily:ot(l.fontFamily,`${n}.fontFamily`)}:{},...void 0!==l.fontSize?{fontSize:et(l.fontSize,`${n}.fontSize`)}:{},...void 0!==l.fontWeight?{fontWeight:it(l.fontWeight,`${n}.fontWeight`)}:{},...void 0!==l.fontStyle?{fontStyle:ct(l.fontStyle,["normal","italic"],`${n}.fontStyle`)}:{},...void 0!==l.fontResource?{fontResource:ot(l.fontResource,`${n}.fontResource`)}:{},...void 0!==l.lineHeight?{lineHeight:et(l.lineHeight,`${n}.lineHeight`)}:{},...void 0!==l.tracking?{tracking:Ye(l.tracking,`${n}.tracking`)}:{},...void 0!==l.textAlign?{textAlign:ct(l.textAlign,["left","center","right"],`${n}.textAlign`)}:{},...void 0!==l.verticalAlign?{verticalAlign:ct(l.verticalAlign,["top","middle","bottom"],`${n}.verticalAlign`)}:{},...void 0!==l.backgroundColor?{backgroundColor:Ge(l.backgroundColor,`${n}.backgroundColor`)}:{},...void 0!==l.padding?{padding:tt(l.padding,`${n}.padding`)}:{},...void 0!==l.lineBackground?{lineBackground:Ke(l.lineBackground,`${n}.lineBackground`)}:{},...void 0!==l.fit?{fit:ct(l.fit,["none","scale","font-size"],`${n}.fit`)}:{},...void 0!==l.overflow?{overflow:ct(l.overflow,["visible","hidden","clip","ellipsis"],`${n}.overflow`)}:{},...void 0!==l.fitFromBaseline?{fitFromBaseline:at(l.fitFromBaseline,`${n}.fitFromBaseline`)}:{},...void 0!==l.wrap?{wrap:ct(l.wrap,["none","word"],`${n}.wrap`)}:{},...void 0!==l.paragraphSpacing?{paragraphSpacing:tt(l.paragraphSpacing,`${n}.paragraphSpacing`)}:{},...Ae(l,"paragraphSpacingTrack",n,1,true===a.copyFloatData),...i?{styleRuns:i}:{},...void 0!==e?{resolutionScale:e}:{},...t?{documents:t}:{},...o?{animators:o}:{},...s?{expression:s}:{}})}if("particle2d"===u){const e=st(l.maxParticles,1,1e6,`${n}.maxParticles`);return d("particle",e),Object.freeze({type:u,maxParticles:e,emissionRate:tt(l.emissionRate,`${n}.emissionRate`),lifetime:Je(l.lifetime,`${n}.lifetime`,1e-4),speed:Je(l.speed,`${n}.speed`,0),angle:Je(l.angle,`${n}.angle`),startSize:Je(l.startSize,`${n}.startSize`,0),endSize:Je(l.endSize,`${n}.endSize`,0),startColor:Ge(l.startColor,`${n}.startColor`),endColor:Ge(l.endColor,`${n}.endColor`),...void 0!==l.burst?{burst:st(l.burst,0,e,`${n}.burst`)}:{},...void 0!==l.duration?{duration:et(l.duration,`${n}.duration`)}:{},...void 0!==l.loop?{loop:at(l.loop,`${n}.loop`)}:{},...void 0!==l.seed?{seed:rt(l.seed,`${n}.seed`)}:{},...void 0!==l.gravity?{gravity:He(l.gravity,`${n}.gravity`)}:{},...void 0!==l.shape?{shape:ct(l.shape,["point","box","circle"],`${n}.shape`)}:{},...void 0!==l.shapeSize?{shapeSize:Ze(l.shapeSize,`${n}.shapeSize`)}:{},...void 0!==l.shapeRadius?{shapeRadius:tt(l.shapeRadius,`${n}.shapeRadius`)}:{},...void 0!==l.blendMode?{blendMode:ct(l.blendMode,["normal","additive"],`${n}.blendMode`)}:{},...void 0!==l.resource?{resource:ot(l.resource,`${n}.resource`)}:{},...void 0!==l.radial?{radial:at(l.radial,`${n}.radial`)}:{},...void 0!==l.dynamics?{dynamics:U(l.dynamics,`${n}.dynamics`)}:{}})}if("audio"===u)return Object.freeze({type:u,resource:ot(l.resource,`${n}.resource`),...void 0!==l.volume?{volume:nt(l.volume,`${n}.volume`)}:{},...void 0!==l.loop?{loop:at(l.loop,`${n}.loop`)}:{},playbackProfile:void 0===l.playbackProfile?"buffer":ct(l.playbackProfile,["buffer","stream"],`${n}.playbackProfile`),...void 0!==l.startOffset?{startOffset:tt(l.startOffset,`${n}.startOffset`)}:{},...void 0!==l.playbackRate?{playbackRate:et(l.playbackRate,`${n}.playbackRate`)}:{}});if("org.haiyue.vector-path-morph@1"===u){const e=ot(l.commands,`${n}.commands`).toUpperCase();/^[MLQCZ]+$/.test(e)&&"M"===e[0]||ft("Path morph commands must start with M and contain only M, L, Q, C, Z.",`${n}.commands`),Le(e,`${n}.commands`),e.includes("Z")||ft("Filled path morph must contain at least one closed contour (Z).",`${n}.commands`);const t=_e(l.times,`${n}.times`),o=_e(l.values,`${n}.values`);d("path",o);const i=rt(l.valueSize,`${n}.valueSize`);i!==Be(e)&&ft(`Path morph valueSize must be ${Be(e)} for command stream "${e}".`,`${n}.valueSize`),0!==t&&o===t*i||ft("Path morph values must contain valueSize numbers for every keyframe.",`${n}.values`);const r=ct(l.interpolation,["step","linear","cubic-bezier"],`${n}.interpolation`),s=void 0===l.easings?void 0:_e(l.easings,`${n}.easings`);"cubic-bezier"===r&&s!==4*Math.max(0,t-1)&&ft("Cubic path morph easing data must contain four numbers per segment.",`${n}.easings`);const c=De(l.times,`${n}.times`,true===a.copyFloatData),f=De(l.values,`${n}.values`,true===a.copyFloatData);for(let e=0;e<c.length;e++)(c[e]<0||e>0&&c[e]<=c[e-1])&&ft("Path morph times must be non-negative and strictly increasing.",`${n}.times`);const m=void 0===l.easings?void 0:De(l.easings,`${n}.easings`,true===a.copyFloatData);return Object.freeze({type:u,commands:e,times:c,values:f,valueSize:i,interpolation:r,...void 0===m?{}:{easings:m},fill:Ge(l.fill,`${n}.fill`),fillRule:void 0===l.fillRule?"nonzero":ct(l.fillRule,["nonzero","evenodd"],`${n}.fillRule`),tolerance:void 0===l.tolerance?.35:et(l.tolerance,`${n}.tolerance`)})}if(u===s$2){const e=ot(l.commands,`${n}.commands`).toUpperCase();/^[MLQCZ]+$/.test(e)&&"M"===e[0]||ft("Vector shape commands must start with M and contain only M, L, Q, C, Z.",`${n}.commands`),Le(e,`${n}.commands`,void 0!==l.fill);const t=void 0===l.morph?void 0:qe(l.morph,`${n}.morph`);d("path",_e(l.values,`${n}.values`)+(t?_e(t.values,`${n}.morph.values`):0));const o=De(l.values,`${n}.values`,true===a.copyFloatData),i=Be(e);o.length!==i&&ft(`Vector shape values length must be ${i}.`,`${n}.values`);const r=void 0===l.morph?void 0:Oe(l.morph,`${n}.morph`,i,true===a.copyFloatData),s=void 0===l.fill?void 0:Se(l.fill,`${n}.fill`,true===a.copyFloatData),c=void 0===l.stroke?void 0:function(e,t,n){const o=qe(e,t);if(void 0!==o.dash){const e=_e(o.dash,`${t}.dash`);(e<1||e>32)&&ft("Stroke dash values must contain 1–32 non-negative numbers.",`${t}.dash`);}const i=void 0===o.dash?void 0:De(o.dash,`${t}.dash`,n);i&&(i.length<1||i.length>32||Array.from(i).some(e=>e<0))&&ft("Stroke dash values must contain 1–32 non-negative numbers.",`${t}.dash`);const a=void 0===o.gradient?void 0:Se(o.gradient,`${t}.gradient`,n);"solid"===a?.kind&&ft("Stroke gradient must be linear-gradient or radial-gradient.",`${t}.gradient.kind`);return Object.freeze({color:Ge(o.color,`${t}.color`),width:et(o.width,`${t}.width`),...void 0===o.opacity?{}:{opacity:nt(o.opacity,`${t}.opacity`)},lineCap:ct(o.lineCap,["butt","round","square"],`${t}.lineCap`),lineJoin:ct(o.lineJoin,["miter","round","bevel"],`${t}.lineJoin`),miterLimit:et(o.miterLimit,`${t}.miterLimit`),...a?{gradient:a}:{},...i?{dash:i}:{},...void 0===o.dashOffset?{}:{dashOffset:Ye(o.dashOffset,`${t}.dashOffset`)},...Ae(o,"colorTrack",t,4,n),...Ae(o,"opacityTrack",t,1,n),...Ae(o,"widthTrack",t,1,n),...Ae(o,"dashOffsetTrack",t,1,n)})}(l.stroke,`${n}.stroke`,true===a.copyFloatData),f=void 0===l.innerFeather?void 0:function(e,t){const n=qe(e,t),o=Ze(n.radius,`${t}.radius`);0===o[0]&&0===o[1]&&ft("Inner feather radius must contain a positive axis.",`${t}.radius`);return Object.freeze({radius:o,...void 0===n.offset?{}:{offset:He(n.offset,`${t}.offset`)}})}(l.innerFeather,`${n}.innerFeather`),m=void 0===l.feather?void 0:function(e,t){const n=qe(e,t),o=Ze(n.radius,`${t}.radius`);0===o[0]&&0===o[1]&&ft("Vector feather radius must contain a positive axis.",`${t}.radius`);(o[0]>4096||o[1]>4096)&&ft("Vector feather radius must not exceed 4096.",`${t}.radius`);return Object.freeze({radius:o,...void 0===n.offset?{}:{offset:He(n.offset,`${t}.offset`)},inner:at(n.inner,`${t}.inner`),...void 0===n.space?{}:{space:ct(n.space,["local","world"],`${t}.space`)}})}(l.feather,`${n}.feather`);f&&m&&ft("Vector shape cannot declare both feather and legacy innerFeather.",n);const p=void 0===l.modifiers?void 0:Pe(l.modifiers,`${n}.modifiers`).map((e,t)=>function(e,t,n){const o=qe(e,t),i=ct(o.kind,["trim-path","round-corners"],`${t}.kind`);return "round-corners"===i?Object.freeze({kind:i,radius:tt(o.radius,`${t}.radius`),...Ae(o,"radiusTrack",t,1,n)}):Object.freeze({kind:i,start:Ye(o.start,`${t}.start`),end:Ye(o.end,`${t}.end`),offset:Ye(o.offset,`${t}.offset`),mode:ct(o.mode,["simultaneous","individual"],`${t}.mode`),...Ae(o,"startTrack",t,1,n),...Ae(o,"endTrack",t,1,n),...Ae(o,"offsetTrack",t,1,n)})}(e,`${n}.modifiers[${t}]`,true===a.copyFloatData));return p&&(p.length<1||p.length>8)&&ft("Vector shape modifiers must contain 1–8 entries.",`${n}.modifiers`),s||c||ft("Vector shape requires a fill or stroke paint.",n),Object.freeze({type:u,commands:e,values:o,...void 0===l.blendMode?{}:{blendMode:ct(l.blendMode,["normal","additive","multiplicative","screen"],`${n}.blendMode`)},...r?{morph:r}:{},...true===l.morphRelative?{morphRelative:true}:{},...s?{fill:s}:{},...c?{stroke:c}:{},...m?{feather:m}:{},...f?{innerFeather:f}:{},...p?{modifiers:Object.freeze(p)}:{},fillRule:void 0===l.fillRule?"nonzero":ct(l.fillRule,["nonzero","evenodd"],`${n}.fillRule`),tolerance:void 0===l.tolerance?.35:et(l.tolerance,`${n}.tolerance`)})}if(u===t$1)return function(t,n){function o(t,o=""){throw new r$1("E_ANIMATION_INVALID_FORMAT",t,n+o)}"wasm32-rgba-v1"!==t.abi&&o("Unsupported procedural raster ABI.",".abi");const i=t.module;("string"!=typeof i||i.length<12||i.length>699052||i.length%4!=0||!/^AGFzbQEAAA[A-Za-z0-9+/]*={0,2}$/.test(i))&&o("Expected a base64 WebAssembly v1 module within 512 KiB.",".module");const a=t.size;(!Array.isArray(a)||2!==a.length||a.some(e=>!Number.isSafeInteger(e)||e<1||e>1024)||a[0]*a[1]>262144)&&o("Raster size exceeds the 262144 pixel budget.",".size");const r=t.parameters;(!Array.isArray(r)||r.length>128||r.some(e=>"number"!=typeof e||!Number.isFinite(e)))&&o("Expected at most 128 finite Float64 parameters.",".parameters");const s=t.frameRate;("number"!=typeof s||!Number.isFinite(s)||s<1||s>60)&&o("Procedural frameRate must be within 1–60.",".frameRate");const c=t.position??[0,0];return Array.isArray(c)&&2===c.length&&!c.some(e=>"number"!=typeof e||!Number.isFinite(e))||o("Expected finite raster position.",".position"),Object.freeze({type:"org.haiyue.procedural-raster@1",abi:"wasm32-rgba-v1",module:i,size:Object.freeze([a[0],a[1]]),position:Object.freeze([c[0],c[1]]),parameters:Object.freeze([...r]),frameRate:s})}(l,n);i(u);const f=a.extensions?.get(t(u));return f?.validateComponent?.(l,Fe(u,n)),Object.freeze({...l,type:u})}function we(e,t,n){const o=Pe(e,t);return (o.length<1||o.length>8)&&ft("Layer effects must contain 1–8 ordered entries.",t),Object.freeze(o.map((e,o)=>{const i=`${t}[${o}]`,a=qe(e,i),r=ct(a.kind,["tint","fill","opacity","color-matrix","blur","drop-shadow"],`${i}.kind`);if("tint"===r)return Object.freeze({kind:r,black:Qe(a.black,`${i}.black`),white:Qe(a.white,`${i}.white`),amount:nt(a.amount,`${i}.amount`),...Ae(a,"blackTrack",i,3,n),...Ae(a,"whiteTrack",i,3,n),...Ae(a,"amountTrack",i,1,n)});if("fill"===r)return Object.freeze({kind:r,color:Ge(a.color,`${i}.color`),...void 0===a.opacity?{}:{opacity:nt(a.opacity,`${i}.opacity`)},...Ae(a,"colorTrack",i,4,n),...Ae(a,"opacityTrack",i,1,n)});if("opacity"===r)return Object.freeze({kind:r,opacity:nt(a.opacity,`${i}.opacity`),...Ae(a,"opacityTrack",i,1,n)});if("color-matrix"===r){const e=De(a.matrix,`${i}.matrix`,n);return 20!==e.length&&ft("Color matrix must contain exactly 20 values.",`${i}.matrix`),Object.freeze({kind:r,matrix:e,...Ae(a,"matrixTrack",i,20,n)})}return "blur"===r?Object.freeze({kind:r,radius:Ze(a.radius,`${i}.radius`),...Ae(a,"radiusTrack",i,2,n)}):Object.freeze({kind:r,color:Ge(a.color,`${i}.color`),opacity:nt(a.opacity,`${i}.opacity`),offset:He(a.offset,`${i}.offset`),blur:tt(a.blur,`${i}.blur`),...Ae(a,"colorTrack",i,4,n),...Ae(a,"opacityTrack",i,1,n),...Ae(a,"offsetTrack",i,2,n),...Ae(a,"blurTrack",i,1,n)})}))}function Ae(e,t,n,o,i){const a=e[t];return void 0===a?{}:{[t]:Oe(a,`${n}.${t}`,o,i)}}function Oe(e,t,n,o){const i=qe(e,t),a=rt(i.valueSize,`${t}.valueSize`);(a<1||a>4096||void 0!==n&&a!==n)&&ft(`Vector track valueSize must be ${n??"between 1 and 4096"}.`,`${t}.valueSize`);const r=_e(i.times,`${t}.times`),s=_e(i.values,`${t}.values`);(r<1||s!==r*a)&&ft("Vector track values must contain valueSize numbers for every keyframe.",`${t}.values`);const c=ct(i.interpolation,["step","linear","cubic-bezier"],`${t}.interpolation`),d=void 0===i.easings?void 0:_e(i.easings,`${t}.easings`);"cubic-bezier"===c&&d!==4*Math.max(0,r-1)&&ft("Cubic vector track easing data must contain four numbers per segment.",`${t}.easings`),"cubic-bezier"!==c&&void 0!==d&&ft("Vector track easings require cubic-bezier interpolation.",`${t}.easings`);const l=De(i.times,`${t}.times`,o),u=De(i.values,`${t}.values`,o);for(let e=0;e<l.length;e++)(l[e]<0||e>0&&l[e]<=l[e-1])&&ft("Vector track times must be non-negative and strictly increasing.",`${t}.times`);const f=void 0===i.easings?void 0:De(i.easings,`${t}.easings`,o);return Object.freeze({times:l,values:u,valueSize:a,interpolation:c,...f?{easings:f}:{}})}function Se(e,t,n){const o=qe(e,t),i=ct(o.kind,["solid","linear-gradient","radial-gradient"],`${t}.kind`),a=void 0===o.opacityTrack?void 0:Oe(o.opacityTrack,`${t}.opacityTrack`,1,n);if("solid"===i)return Object.freeze({kind:i,color:Ge(o.color,`${t}.color`),...void 0===o.opacity?{}:{opacity:nt(o.opacity,`${t}.opacity`)},...Ae(o,"colorTrack",t,4,n),...a?{opacityTrack:a}:{}});const r=_e(o.stops,`${t}.stops`);(r<10||r>40||r%5!=0)&&ft("Gradient stops must contain 2–8 offset,r,g,b,a tuples.",`${t}.stops`);const s=De(o.stops,`${t}.stops`,n);(s.length<10||s.length>40||s.length%5!=0)&&ft("Gradient stops must contain 2–8 offset,r,g,b,a tuples.",`${t}.stops`);let c=-1/0;for(let e=0;e<s.length;e+=5){(s[e]<c||s[e]<0||s[e]>1)&&ft("Gradient stop offsets must be ordered in [0, 1].",`${t}.stops[${e}]`),c=s[e];for(let n=1;n<5;n++)(s[e+n]<0||s[e+n]>1)&&ft("Gradient stop channels must be in [0, 1].",`${t}.stops[${e+n}]`);}return Object.freeze({kind:i,start:He(o.start,`${t}.start`),end:He(o.end,`${t}.end`),stops:s,...void 0===o.opacity?{}:{opacity:nt(o.opacity,`${t}.opacity`)},...Ae(o,"startTrack",t,2,n),...Ae(o,"endTrack",t,2,n),...Ae(o,"stopsTrack",t,s.length,n),...a?{opacityTrack:a}:{}})}function Re(e,t,n,o){return ze(e,t,n,o)}function je(e,t,n){const o=qe(e,t);if(void 0!==o.layers){const e=Pe(o.layers,`${t}.layers`);return (e.length<1||e.length>8)&&ft("Composite stacks must contain between 1 and 8 layers.",`${t}.layers`),Object.freeze({layers:Object.freeze(e.map((e,o)=>Ee(e,`${t}.layers[${o}]`,n)))})}return Ee(o,t,n)}function Ee(e,t,n){const o=qe(e,t);return Object.freeze({kind:ct(o.kind,["mask","matte"],`${t}.kind`),source:ot(o.source,`${t}.source`),mode:ct(o.mode,["alpha","alpha-inverted","luma","luma-inverted"],`${t}.mode`),...void 0===o.operation?{}:{operation:ct(o.operation,["add","subtract","intersect","difference"],`${t}.operation`)},...void 0===o.feather?{}:{feather:Ze(o.feather,`${t}.feather`)},...void 0===o.expansion?{}:{expansion:Ye(o.expansion,`${t}.expansion`)},...Ae(o,"expansionTrack",t,1,n)})}function Ne(e,t,n,o,i,a){const r=`$.tracks[${t}]`,s=qe(e,r),c=ot(s.node,`${r}.node`);n.has(c)||ft(`Track references missing node "${c}".`,`${r}.node`);const d=ct(s.property,["position","rotation","scale","opacity"],`${r}.property`),l=ct(s.interpolation,["step","linear","cubic-bezier"],`${r}.interpolation`),u=_e(s.times,`${r}.times`);a?.(u),u<1&&ft("Track must contain at least one keyframe.",`${r}.times`);const f=De(s.times,`${r}.times`,i);let m=-1/0;const p=Math.max(o,Math.fround(o));for(let e=0;e<f.length;e++){const t=dt(f,e,`${r}.times`);(t<0||t<=m)&&ft("Track times must be finite, non-negative and strictly increasing.",`${r}.times[${e}]`),t>p&&ft("Track time exceeds the composition duration.",`${r}.times[${e}]`),m=t;}const $=function(e){return "position"===e||"scale"===e?2:1}(d);_e(s.values,`${r}.values`)!==u*$&&ft(`Track values length must equal keyframe count × ${$}.`,`${r}.values`);const h=void 0===s.easings?void 0:_e(s.easings,`${r}.easings`);"cubic-bezier"===l&&h!==4*Math.max(0,u-1)&&ft(`Cubic track easings length must be ${4*Math.max(0,u-1)}.`,`${r}.easings`),"cubic-bezier"!==l&&void 0!==h&&ft("easings are only valid for cubic-bezier tracks.",`${r}.easings`),void 0===s.spatialTangents||"position"===d&&"step"!==l&&_e(s.spatialTangents,`${r}.spatialTangents`)===4*Math.max(0,u-1)||ft(`spatialTangents require position, non-step and ${4*Math.max(0,u-1)} values.`,`${r}.spatialTangents`);const g=De(s.values,`${r}.values`,i);g.length!==f.length*$&&ft(`Track values length must equal keyframe count × ${$}.`,`${r}.values`);const y=void 0===s.easings?void 0:De(s.easings,`${r}.easings`,i);if("cubic-bezier"===l){const e=4*Math.max(0,f.length-1);y&&y.length===e||ft(`Cubic track easings length must be ${e}.`,`${r}.easings`);for(let e=0;e<y.length;e+=4)(dt(y,e,`${r}.easings`)<0||dt(y,e,`${r}.easings`)>1||dt(y,e+2,`${r}.easings`)<0||dt(y,e+2,`${r}.easings`)>1)&&ft("Cubic easing x control points must be in [0, 1].",`${r}.easings[${e}]`);}else y&&ft("easings are only valid for cubic-bezier tracks.",`${r}.easings`);const v=void 0===s.spatialTangents?void 0:De(s.spatialTangents,`${r}.spatialTangents`,i);if(v){const e=4*Math.max(0,f.length-1);"position"===d&&"step"!==l&&v.length===e||ft(`spatialTangents require position, non-step and ${e} values.`,`${r}.spatialTangents`);}return Object.freeze({node:c,property:d,interpolation:l,times:f,values:g,valueSize:$,...y?{easings:y}:{},...v?{spatialTangents:v}:{}})}function Ce(e,t,n){const o=`$.resources[${t}]`,i=qe(e,o),a=ot(i.id,`${o}.id`);n.has(a)&&ft(`Duplicate resource id "${a}".`,`${o}.id`),n.add(a);const r=ct(i.type,["image","audio","binary"],`${o}.type`);return Object.freeze({id:a,type:r,uri:ot(i.uri,`${o}.uri`),...void 0!==i.mimeType?{mimeType:ot(i.mimeType,`${o}.mimeType`)}:{},...void 0!==i.integrity?{integrity:ot(i.integrity,`${o}.integrity`)}:{},..."image"===r&&void 0!==i.width?{width:et(i.width,`${o}.width`)}:{},..."image"===r&&void 0!==i.height?{height:et(i.height,`${o}.height`)}:{},..."image"===r&&void 0!==i.colorSpace?{colorSpace:ct(i.colorSpace,["srgb","linear"],`${o}.colorSpace`)}:{}})}function Ie(e,t,n=new Uint8Array(e.length)){n.fill(0);const o=new Uint32Array(e.length),i=new Uint32Array(e.length);for(let a=0;a<e.length;a++){if(2===n[a])continue;let r=1;for(o[0]=a,i[0]=0,n[a]=1;r;){const a=r-1,s=o[a],c=i[a],d=e[s];if(c===d.length){n[s]=2,r--;continue}const l=d[c];i[a]=c+1,1===n[l]&&t(l),2!==n[l]&&(o[r]=l,i[r]=0,n[l]=1,r++);}}}function Me(e){return e?"layers"in e?e.layers:[e]:[]}function Ue(e,t,n){return "layers"in t?`$.nodes[${e}].composite.layers[${n}].source`:`$.nodes[${e}].composite.source`}function Fe(e,t){return {extension:e,path:t,fail:(e,n=t)=>ft(e,n)}}function _e(e,t){return e instanceof Float32Array?e.length:Pe(e,t).length}function De(e,t,n){if(e instanceof Float32Array){for(let n=0;n<e.length;n++)dt(e,n,t);return n?new Float32Array(e):e}const o=Pe(e,t),i=new Float32Array(o.length);for(let e=0;e<o.length;e++)i[e]=Ye(o[e],`${t}[${e}]`);return i}function Be(e){let t=0;for(const n of e)t+="M"===n||"L"===n?2:"Q"===n?4:"C"===n?6:0;return t}function Le(e,t,n=true){let o=false,i=0;for(let a=0;a<e.length;a++){const r=e[a];"M"===r?(o&&n&&ft("Each filled subpath must be closed with Z before the next M.",`${t}[${a}]`),o=true,i=1):"Z"===r?((!o||i<(n?3:2))&&ft(`Each ${n?"filled ":""}subpath must contain at least ${n?"three":"two"} points before Z.`,`${t}[${a}]`),o=false,i=0):(o||ft("L, Q and C commands must follow M inside a subpath.",`${t}[${a}]`),i++);}o&&n&&ft("Each filled subpath must end with Z.",t);}function Ve(e,t){const n=Pe(e,t),o=[],i=new Set;for(let e=0;e<n.length;e++){const a=ot(n[e],`${t}[${e}]`);i.has(a)&&ft(`Duplicate value "${a}".`,`${t}[${e}]`),i.add(a),o.push(a);}return o}function qe(e,t){return (!e||"object"!=typeof e||Array.isArray(e)||ArrayBuffer.isView(e))&&ft("Expected an object.",t),e}function Pe(e,t){return Array.isArray(e)||ft("Expected an array.",t),e}function He(e,t){const n=Pe(e,t);return 2!==n.length&&ft("Expected exactly two numbers.",t),Object.freeze([Ye(n[0],`${t}[0]`),Ye(n[1],`${t}[1]`)])}function We(e,t){const n=He(e,t);return (n[0]<=0||n[1]<=0)&&ft("Expected two positive numbers.",t),n}function Ze(e,t){const n=He(e,t);return (n[0]<0||n[1]<0)&&ft("Expected two non-negative numbers.",t),n}function Je(e,t,n=-1/0){const o=He(e,t);return (o[0]<n||o[1]<o[0])&&ft(`Expected an ascending numeric range above ${n}.`,t),o}function Ge(e,t){const n=Pe(e,t);return 4!==n.length&&ft("Expected RGBA with four numbers.",t),Object.freeze([nt(n[0],`${t}[0]`),nt(n[1],`${t}[1]`),nt(n[2],`${t}[2]`),nt(n[3],`${t}[3]`)])}function Ke(e,t){const n=qe(e,t);return Object.freeze({fill:Ge(n.fill,`${t}.fill`),...void 0===n.stroke?{}:{stroke:Ge(n.stroke,`${t}.stroke`)},...void 0===n.strokeWidth?{}:{strokeWidth:tt(n.strokeWidth,`${t}.strokeWidth`)},...void 0===n.cornerRadius?{}:{cornerRadius:tt(n.cornerRadius,`${t}.cornerRadius`)},...void 0===n.padding?{}:{padding:tt(n.padding,`${t}.padding`)}})}function Qe(e,t){const n=Pe(e,t);return 3!==n.length&&ft("Expected RGB with three numbers.",t),Object.freeze([nt(n[0],`${t}[0]`),nt(n[1],`${t}[1]`),nt(n[2],`${t}[2]`)])}function Xe(e,t){const n=Pe(e,t);4!==n.length&&ft("Expected normalized UV rectangle with four numbers.",t);const o=nt(n[0],`${t}[0]`),i=nt(n[1],`${t}[1]`),a=et(n[2],`${t}[2]`),r=et(n[3],`${t}[3]`);return (o+a>1.000001||i+r>1.000001)&&ft("UV rectangle must fit inside [0, 1].",t),Object.freeze([o,i,a,r])}function Ye(e,t){return "number"==typeof e&&Number.isFinite(e)||ft("Expected a finite number.",t),e}function et(e,t){const n=Ye(e,t);return n<=0&&ft("Expected a positive number.",t),n}function tt(e,t){const n=Ye(e,t);return n<0&&ft("Expected a non-negative number.",t),n}function nt(e,t){const n=Ye(e,t);return (n<0||n>1)&&ft("Expected a number in [0, 1].",t),n}function ot(e,t){return "string"==typeof e&&e.trim()||ft("Expected a non-empty string.",t),e}function it(e,t){return "string"==typeof e&&e.trim()||"number"==typeof e&&Number.isFinite(e)&&e>=1&&e<=1e3?e:void ft("Expected a non-empty font weight string or a number in [1, 1000].",t)}function at(e,t){return "boolean"!=typeof e&&ft("Expected a boolean.",t),e}function rt(e,t){return "number"==typeof e&&Number.isSafeInteger(e)||ft("Expected a safe integer.",t),e}function st(e,t,n,o){const i=rt(e,o);return (i<t||i>n)&&ft(`Expected an integer in [${t}, ${n}].`,o),i}function ct(e,t,n){return "string"==typeof e&&t.includes(e)||ft(`Expected one of: ${t.join(", ")}.`,n),e}function dt(e,t,n){const o=e[t];return void 0!==o&&Number.isFinite(o)||ft("Expected finite Float32 values.",`${n}[${t}]`),o}function lt(e,t,n){return void 0===e?t:((!Number.isSafeInteger(e)||e<1)&&ft(`${n} must be a positive safe integer.`,"$options"),e)}function ut(t,n,o,i){if(t>n)throw new r$1("E_ANIMATION_LIMIT_EXCEEDED",`${o} count ${t} exceeds limit ${n}.`,i)}function ft(t,n){throw new r$1("E_ANIMATION_INVALID_FORMAT",t,n)}const mt=826366280,pt=Object.freeze({}),$t=["position","rotation","scale","opacity"],ht=["step","linear","cubic-bezier"],gt=["loop","hold","destroy"],yt=["mask","matte"],vt=["alpha","alpha-inverted","luma","luma-inverted"],bt=["add","subtract","intersect","difference"],kt="org.haiyue.vector-stroke@1",xt="org.haiyue.vector-path-morph@1",Tt=new Set(["type","commands","values","sourceComponent","color","width","lineCap","lineJoin","miterLimit","tolerance"]),zt=new Set(["type","commands","times","values","valueSize","interpolation","easings","fill","fillRule","tolerance"]);class wt{blocks=[];_deduplicated=new Map;count=0;add(e,t=false){const n=e instanceof Float32Array?e:new Float32Array(e);if(t){const e=function(e){let t=`${e.length}:`;for(let n=0;n<e.length;n++)t+=`${e[n]},`;return t}(n),t=this._deduplicated.get(e);if(t)return t;const o=this._append(n);return this._deduplicated.set(e,o),o}return this._append(n)}_append(e){const t=[this.count,e.length];return this.count+=e.length,this.blocks.push({range:t,values:e}),t}}class At{values=[];_indices=new Map;add(e){if(void 0===e)return  -1;const t=this._indices.get(e);if(void 0!==t)return t;const n=this.values.length;return this.values.push(e),this._indices.set(e,n),n}}function St(e,t=pt){const n="source"in(o=e)&&Array.isArray(o.tracks)&&o.tracks.every(e=>e.times instanceof Float32Array)?e:$e(e,t,"json");var o;const a=new At,r=new wt,s=new Map(n.nodes.map((e,t)=>[e.id,t])),c=n.resources.map(e=>function(e,t){return ["image"===e.type?0:"audio"===e.type?1:2,t.add(e.id),t.add(e.uri),"image"===e.type?e.width??0:0,"image"===e.type?e.height??0:0,t.add(e.mimeType),t.add(e.integrity),"image"===e.type?void 0===e.colorSpace?-1:"srgb"===e.colorSpace?0:1:-1]}(e,a)),d=n.nodes.map(e=>{return [a.add(e.id),a.add(e.name),void 0===e.parent?-1:Yt(s,e.parent,"node parent"),e.start??-1,e.duration??-1,e.transform?(t=e.transform,[t.position??0,t.rotation??null,t.scale??0,t.anchor??0,t.opacity??-1]):0,e.composite?Nt(e.composite,s,r):0,e.components?e.components.map(e=>function(e,t,n){if("shape2d"===e.type)return [0,"rect"===e.shape?0:1,e.size,e.position??0,e.fill];if(function(e){return "path2d"===e.type&&"string"==typeof e.commands}(e))return [1,n.add(e.commands),t.add(e.values,true),e.fill,"evenodd"===e.fillRule?1:0,e.tolerance??-1];if(function(e){if(e.type!==kt||!Object.keys(e).every(e=>Tt.has(e)))return  false;const t=e,n="string"==typeof t.commands&&(Array.isArray(t.values)||t.values instanceof Float32Array)&&Array.from(t.values).every(Number.isFinite),o=Number.isSafeInteger(t.sourceComponent)&&t.sourceComponent>=0;return (n||o)&&Array.isArray(t.color)&&4===t.color.length&&t.color.every(e=>Number.isFinite(e))&&"number"==typeof t.width&&Number.isFinite(t.width)&&("butt"===t.lineCap||"round"===t.lineCap||"square"===t.lineCap)&&("miter"===t.lineJoin||"round"===t.lineJoin||"bevel"===t.lineJoin)&&"number"==typeof t.miterLimit&&Number.isFinite(t.miterLimit)&&(void 0===t.tolerance||"number"==typeof t.tolerance&&Number.isFinite(t.tolerance))}(e))return [3,n.add(e.commands),void 0===e.values?0:t.add(e.values,true),e.sourceComponent??-1,e.color,e.width,"butt"===e.lineCap?0:"round"===e.lineCap?1:2,"miter"===e.lineJoin?0:"round"===e.lineJoin?1:2,e.miterLimit,e.tolerance??-1];if(function(e){if(e.type!==xt||!Object.keys(e).every(e=>zt.has(e)))return  false;const t=e,n=t.times,o=t.values,i=t.easings;return "string"==typeof t.commands&&(Array.isArray(n)||n instanceof Float32Array)&&Array.from(n).every(Number.isFinite)&&(Array.isArray(o)||o instanceof Float32Array)&&Array.from(o).every(Number.isFinite)&&Number.isSafeInteger(t.valueSize)&&t.valueSize>0&&o.length===n.length*t.valueSize&&ht.includes(t.interpolation)&&(void 0===i||Array.isArray(i)||i instanceof Float32Array)&&Array.isArray(t.fill)&&4===t.fill.length&&("nonzero"===t.fillRule||"evenodd"===t.fillRule)&&(void 0===t.tolerance||"number"==typeof t.tolerance&&Number.isFinite(t.tolerance))}(e))return [4,n.add(e.commands),t.add(e.times),t.add(e.values,true),e.valueSize,"step"===e.interpolation?0:"linear"===e.interpolation?1:2,void 0===e.easings?0:t.add(e.easings),e.fill,"evenodd"===e.fillRule?1:0,e.tolerance??-1];if(function(e){return e.type===s$2&&"string"==typeof e.commands&&(Array.isArray(e.values)||e.values instanceof Float32Array)}(e))return [5,n.add(e.commands),t.add(e.values,true),Mt(e.morph,t,true),e.fill?Ut(e.fill,t):0,e.stroke?Ft(e.stroke,t):0,"evenodd"===e.fillRule?1:0,e.tolerance??-1,e.modifiers?e.modifiers.map(e=>function(e,t){return "round-corners"===e.kind?[1,e.radius,Mt(e.radiusTrack,t)]:[0,e.start,e.end,e.offset,"individual"===e.mode?1:0,Mt(e.startTrack,t),Mt(e.endTrack,t),Mt(e.offsetTrack,t)]}(e,t)):0,true===e.morphRelative?1:0,void 0===e.blendMode?-1:["normal","additive","multiplicative","screen"].indexOf(e.blendMode),e.innerFeather?[e.innerFeather.radius,e.innerFeather.offset??0]:0,e.feather?[e.feather.radius,e.feather.offset??0,e.feather.inner?1:0,"world"===e.feather.space?1:0]:0];return "sprite2d"===e.type?function(e,t,n){return [7,n.add(e.resource),e.size,e.position??0,e.tint??0,e.uvRect??0,Mt(e.uvRectTrack,t)]}(e,t,n):"text2d"===e.type?function(e,t,n){return [6,n.add(e.text),e.size,e.position??0,n.add(e.fontFamily),e.fontSize??0,Ct(e.fontWeight,n),void 0===e.fontStyle?-1:"normal"===e.fontStyle?0:1,n.add(e.fontResource),e.lineHeight??0,e.tracking??null,void 0===e.textAlign?-1:["left","center","right"].indexOf(e.textAlign),void 0===e.verticalAlign?-1:["top","middle","bottom"].indexOf(e.verticalAlign),e.color,e.backgroundColor??0,e.padding??-1,e.resolutionScale??0,e.documents?.map(e=>[e.time,n.add(e.text),n.add(e.fontFamily),e.fontSize??0,Ct(e.fontWeight,n),void 0===e.fontStyle?-1:"normal"===e.fontStyle?0:1,n.add(e.fontResource),e.lineHeight??0,e.tracking??null,void 0===e.textAlign?-1:["left","center","right"].indexOf(e.textAlign),e.color??0])??0,e.animators?.map(e=>function(e,t){const n=e.selector;return [[n.start,n.end,n.offset??0,"index"===n.units?1:0,n.amount??1,N.indexOf(n.shape??"square"),Mt(n.startTrack,t),Mt(n.endTrack,t),Mt(n.offsetTrack,t),Mt(n.amountTrack,t),void 0===n.basedOn?-1:C.indexOf(n.basedOn),n.easing??0,n.smoothness??-1,n.randomSeed??null],e.position??0,e.scale??0,e.rotation??null,e.opacity??-1,e.fillColor??0,e.tracking??null,Mt(e.positionTrack,t),Mt(e.scaleTrack,t),Mt(e.rotationTrack,t),Mt(e.opacityTrack,t),Mt(e.fillColorTrack,t),Mt(e.trackingTrack,t)]}(e,t))??0,e.expression??0,["scale"===e.fit?1:"font-size"===e.fit?2:0,"word"===e.wrap?1:0,e.lineBackground?[e.lineBackground.fill,e.lineBackground.stroke??0,e.lineBackground.strokeWidth??0,e.lineBackground.cornerRadius??0,e.lineBackground.padding??0]:0,e.paragraphSpacing??0,Mt(e.paragraphSpacingTrack,t),void 0===e.overflow?-1:["visible","hidden","clip","ellipsis"].indexOf(e.overflow),void 0===e.fitFromBaseline?-1:e.fitFromBaseline?1:0],e.styleRuns?.map(e=>[e.start,e.end,n.add(e.fontFamily),e.fontSize??0,Ct(e.fontWeight,n),void 0===e.fontStyle?-1:"normal"===e.fontStyle?0:1,n.add(e.fontResource),e.lineHeight??0,e.tracking??null,e.color??0,e.lineBackground?[e.lineBackground.fill,e.lineBackground.stroke??0,e.lineBackground.strokeWidth??0,e.lineBackground.cornerRadius??0,e.lineBackground.padding??0]:0,Mt(e.fontSizeTrack,t),Mt(e.lineHeightTrack,t),Mt(e.trackingTrack,t)])??0]}(e,t,n):[2,e]}(e,r,a)):0,e.extensions??0,e.effects?It(e.effects,r):0];var t;}),l=n.tracks.map(e=>[Yt(s,e.node,"track node"),$t.indexOf(e.property),ht.indexOf(e.interpolation),r.add(e.times,true),r.add(e.values),e.easings?r.add(e.easings,true):0,e.spatialTangents?r.add(e.spatialTangents):0]),u=[a.add(n.name),n.canvas.width,n.canvas.height,n.duration,n.frameRate??0,gt.indexOf(n.endBehavior),a.values,c,d,l,n.extensionsUsed.map(e=>a.add(e)),n.extensionsRequired.map(e=>a.add(e)),0===Object.keys(n.extensions).length?0:n.extensions],m=pe(t),p=new S(m.maxInputBytes),$=function(e,t,n,o,i){return function e(a,r,s=false){if(r>128&&A("Metadata nesting exceeds 128"),s&&"string"==typeof a&&a.startsWith("data:")){const e=/^(data:[a-z0-9!#$&^_.+\-]+\/[a-z0-9!#$&^_.+\-]+;base64,)([A-Za-z0-9+/]*={0,2})$/i.exec(a);return e?{[x]:t.add(f(e[2],n)),encoding:"data-uri",prefix:e[1]}:a}if(Array.isArray(a))return a.map(t=>e(t,r+1,a===o&&i.has(t)));if(!a||"object"!=typeof a)return a;const c=a;Object.hasOwn(c,x)&&w("Reserved blob marker in authored metadata");const d=Object.create(null);for(const[o,i]of Object.entries(c))if("module"===o&&"org.haiyue.procedural-raster@1"===c.type&&"string"==typeof i)d[o]={[x]:t.add(f(i,524288)),encoding:"base64"};else if("data"===o&&"embedded"===c.kind&&("string"==typeof i||i instanceof Uint8Array||Array.isArray(i))){"string"!=typeof i&&(i.length>n&&A("Embedded data exceeds budget"),Array.isArray(i)&&i.some(e=>!Number.isInteger(e)||e<0||e>255)&&w("Invalid embedded byte"));const e="string"==typeof i?f(i,n):Uint8Array.from(i);e.length>n&&A("Embedded data exceeds budget"),d[o]={[x]:t.add(e),encoding:"string"==typeof i?"base64":"bytes"};}else d[o]=e(i,r+1);return d}(e,0)}(u,p,m.maxInputBytes,a.values,new Set(n.resources.map(e=>e.uri))),h=new Float32Array(r.count);for(const e of r.blocks)h.set(e.values,e.range[0]);return j($,h,p.blobs,t)}function Rt(e,t=pt){e.byteLength<4&&pn("Header is truncated.");return new DataView(e).getUint32(0,true)!==mt&&pn("Magic must be HYA1."),Et(e,t)}function jt(e,t){if(e.byteLength<4)return;return new DataView(e).getUint32(0,true)===mt?Et(e,t):void 0}function Et(e,t){const n=pe(t),o=E(e,t);return function(e,t,n,o,a){const r=dn(e,"$binary.metadata",13),s=dn(r[6],"$binary.metadata[6]").map((e,t)=>function(e,t){"string"!=typeof e&&pn(`Expected a string at ${t}.`);return e}(e,`$binary.metadata[6][${t}]`)),c=dn(r[7],"$binary.metadata[7]");mn(c.length,a.maxResources,"resources","$binary.metadata[7]");const d=new Set,l=c.map((e,t)=>Ce(function(e,t,n){const o=dn(e,n,8),i=Qt(["image","audio","binary"],o[0],`${n}[0]`),a=Kt(t,o[1],`${n}[1]`),r=Kt(t,o[2],`${n}[2]`),s=Gt(t,o[5],`${n}[5]`),c=Gt(t,o[6],`${n}[6]`);if("image"===i){const e=tn(o[7],`${n}[7]`);return (e<-1||e>1)&&pn(`Invalid image color-space code at ${n}[7].`),{id:a,type:i,uri:r,...0===o[3]?{}:{width:o[3]},...0===o[4]?{}:{height:o[4]},...void 0===s?{}:{mimeType:s},...void 0===c?{}:{integrity:c},...-1===e?{}:{colorSpace:0===e?"srgb":"linear"}}}return {id:a,type:i,uri:r,...void 0===s?{}:{mimeType:s},...void 0===c?{}:{integrity:c}}}(e,s,`$binary.metadata[7][${t}]`),t,d)),u=dn(r[8],"$binary.metadata[8]").map((e,t)=>dn(e,`$binary.metadata[8][${t}]`,9));mn(u.length,a.maxNodes,"nodes","$binary.metadata[8]");const f=u.map((e,t)=>function(e,t){e.trim()||pn(`Expected a non-empty string at ${t}.`);return e}(Kt(s,e[0],`$binary.metadata[8][${t}][0]`),`$binary.metadata[8][${t}][0]`)),m=new Set;for(let e=0;e<f.length;e++){const t=f[e];m.has(t)&&pn(`Duplicate node id "${t}" at $binary.metadata[8][${e}][0].`),m.add(t);}const p=function(e,t){const n=Array.from({length:t},()=>[]),o=e.map((e,o)=>{const i=function(e,t,n){const o=tn(e,n);return  -1===o?void 0:Xt(o,t,n)}(e[2],t,`$binary.metadata[8][${o}][2]`);if(0!==e[6]){const i=dn(e[6],`$binary.metadata[8][${o}][6]`),a="number"==typeof i[0]?[i]:i.map((e,t)=>dn(e,`$binary.metadata[8][${o}][6][${t}]`,3));(a.length<1||a.length>8)&&pn(`Composite stack must contain between 1 and 8 layers at $binary.metadata[8][${o}][6].`);for(let e=0;e<a.length;e++){const i=Xt(a[e][1],t,`$binary.metadata[8][${o}][6][${e}][1]`);i===o&&pn(`Composite source cannot reference its own node at $binary.metadata[8][${o}][6][${e}][1].`),n[o].push(i);}}return i}),i=new Uint8Array(t);for(let e=0;e<t;e++){if(0!==i[e])continue;let t=e;for(;void 0!==t&&0===i[t];)i[t]=1,t=o[t];for(void 0!==t&&1===i[t]&&pn(`Node hierarchy contains a cycle at $binary.metadata[8][${e}][2].`),t=e;void 0!==t&&1===i[t];)i[t]=2,t=o[t];}return Ie(n,e=>pn(`Composite graph contains a cycle at $binary.metadata[8][${e}][6].`),i),o}(u,f.length);let $=0,h=0,g=0,y=0;const v=u.map((e,n)=>{const r=function(e,t,n,o,a,r,s,c){const d=`$binary.metadata[8][${t}]`,l=Gt(n,e[1],`${d}[1]`),u=-1===e[3]?void 0:function(e,t){const n=nn(e,t);n<0&&pn(`Expected a non-negative number at ${t}.`);return n}(e[3],`${d}[3]`),f=-1===e[4]?void 0:on(e[4],`${d}[4]`),m=0===e[6]?void 0:function(e,t,n,o){const i=dn(e,o);if("number"==typeof i[0])return Wt(i,t,n,o);(i.length<1||i.length>8)&&pn(`Composite stack must contain between 1 and 8 layers at ${o}.`);return Object.freeze({layers:Object.freeze(i.map((e,i)=>Wt(dn(e,`${o}[${i}]`,3),t,n,`${o}[${i}]`)))})}(e[6],o,r,`${d}[6]`),p=0===e[7]?void 0:dn(e[7],`${d}[7]`).map((e,o)=>function(e,t,n,o,a,r,s){const c=dn(e,o,2),d=tn(c[0],`${o}[0]`);if(0===d)return c.length<5&&pn(`Compact shape component is truncated at ${o}.`),Object.freeze({type:"shape2d",shape:Qt(["rect","ellipse"],c[1],`${o}[1]`),size:rn(c[2],2,`${o}[2]`),...0===c[3]?{}:{position:an(c[3],2,`${o}[3]`)},fill:cn(c[4],4,`${o}[4]`)});if(1===d)return c.length<6&&pn(`Compact path component is truncated at ${o}.`),Re({type:"path2d",commands:Kt(t,c[1],`${o}[1]`),values:Zt(n,c[2],`${o}[2]`),fill:c[3],fillRule:Qt(["nonzero","evenodd"],c[4],`${o}[4]`),...-1===c[5]?{}:{tolerance:c[5]}},a,r,s);if(2===d)return Re(fn(c[1],`${o}[1]`),a,r,s);if(3===d){c.length<10&&pn(`Compact Lottie stroke component is truncated at ${o}.`);const e=Gt(t,c[1],`${o}[1]`),i=tn(c[3],`${o}[3]`);return Re({type:kt,...void 0===e?{}:{commands:e},...0===c[2]?{}:{values:Array.from(Zt(n,c[2],`${o}[2]`))},...-1===i?{}:{sourceComponent:i},color:c[4],width:c[5],lineCap:Qt(["butt","round","square"],c[6],`${o}[6]`),lineJoin:Qt(["miter","round","bevel"],c[7],`${o}[7]`),miterLimit:c[8],...-1===c[9]?{}:{tolerance:c[9]}},a,r,s)}if(4===d)return c.length<10&&pn(`Compact Lottie path morph component is truncated at ${o}.`),Re({type:xt,commands:Kt(t,c[1],`${o}[1]`),times:Array.from(Zt(n,c[2],`${o}[2]`)),values:Array.from(Zt(n,c[3],`${o}[3]`)),valueSize:tn(c[4],`${o}[4]`),interpolation:Qt(ht,c[5],`${o}[5]`),...0===c[6]?{}:{easings:Array.from(Zt(n,c[6],`${o}[6]`))},fill:c[7],fillRule:Qt(["nonzero","evenodd"],c[8],`${o}[8]`),...-1===c[9]?{}:{tolerance:c[9]}},a,r,s);if(5===d)return c.length<8&&pn(`Compact vector shape component is truncated at ${o}.`),Re({type:s$2,commands:Kt(t,c[1],`${o}[1]`),values:Zt(n,c[2],`${o}[2]`),...Vt(c,3,"morph",n,o),...0===c[4]?{}:{fill:Pt(c[4],n,`${o}[4]`)},...0===c[5]?{}:{stroke:Ht(c[5],n,`${o}[5]`)},fillRule:Qt(["nonzero","evenodd"],c[6],`${o}[6]`),...-1===c[7]?{}:{tolerance:c[7]},...c.length<9||0===c[8]?{}:{modifiers:dn(c[8],`${o}[8]`).map((e,t)=>function(e,t,n){const o=dn(e,n,3),i=Qt(["trim-path","round-corners"],o[0],`${n}[0]`);if("round-corners"===i)return {kind:i,radius:o[1],...Vt(o,2,"radiusTrack",t,n)};o.length<8&&pn(`Truncated trim-path at ${n}.`);return {kind:i,start:o[1],end:o[2],offset:o[3],mode:Qt(["simultaneous","individual"],o[4],`${n}[4]`),...Vt(o,5,"startTrack",t,n),...Vt(o,6,"endTrack",t,n),...Vt(o,7,"offsetTrack",t,n)}}(e,n,`${o}[8][${t}]`))},...c.length<10||1!==c[9]?{}:{morphRelative:true},...c.length<11||-1===c[10]?{}:{blendMode:Qt(["normal","additive","multiplicative","screen"],c[10],`${o}[10]`)},...c.length<12||0===c[11]?{}:{innerFeather:ln(c[11],`${o}[11]`)},...c.length<13||0===c[12]?{}:{feather:un(c[12],`${o}[12]`)}},a,r,s);if(6===d)return c.length<19&&pn(`Compact text component is truncated at ${o}.`),Re({type:"text2d",text:Kt(t,c[1],`${o}[1]`),size:c[2],...0===c[3]?{}:{position:c[3]},...Dt(c[4],"fontFamily",t,`${o}[4]`),...0===c[5]?{}:{fontSize:c[5]},...Lt(c[6],t,`${o}[6]`),...-1===c[7]?{}:{fontStyle:Qt(["normal","italic"],c[7],`${o}[7]`)},...Dt(c[8],"fontResource",t,`${o}[8]`),...0===c[9]?{}:{lineHeight:c[9]},...null===c[10]?{}:{tracking:c[10]},...-1===c[11]?{}:{textAlign:Qt(["left","center","right"],c[11],`${o}[11]`)},...-1===c[12]?{}:{verticalAlign:Qt(["top","middle","bottom"],c[12],`${o}[12]`)},color:c[13],...0===c[14]?{}:{backgroundColor:c[14]},...-1===c[15]?{}:{padding:c[15]},...0===c[16]?{}:{resolutionScale:c[16]},...0===c[17]?{}:{documents:dn(c[17],`${o}[17]`).map((e,n)=>function(e,t,n){const o=dn(e,n,11);return {time:o[0],text:Kt(t,o[1],`${n}[1]`),...Dt(o[2],"fontFamily",t,`${n}[2]`),...0===o[3]?{}:{fontSize:o[3]},...Lt(o[4],t,`${n}[4]`),...-1===o[5]?{}:{fontStyle:Qt(["normal","italic"],o[5],`${n}[5]`)},...Dt(o[6],"fontResource",t,`${n}[6]`),...0===o[7]?{}:{lineHeight:o[7]},...null===o[8]?{}:{tracking:o[8]},...-1===o[9]?{}:{textAlign:Qt(["left","center","right"],o[9],`${n}[9]`)},...0===o[10]?{}:{color:o[10]}}}(e,t,`${o}[17][${n}]`))},...0===c[18]?{}:{animators:dn(c[18],`${o}[18]`).map((e,t)=>function(e,t,n){const o=dn(e,n,13),i=dn(o[0],`${n}[0]`,10);return {selector:{start:i[0],end:i[1],offset:i[2],units:Qt(["percent","index"],i[3],`${n}[0][3]`),amount:i[4],shape:Qt(N,i[5],`${n}[0][5]`),...Vt(i,6,"startTrack",t,`${n}[0]`),...Vt(i,7,"endTrack",t,`${n}[0]`),...Vt(i,8,"offsetTrack",t,`${n}[0]`),...Vt(i,9,"amountTrack",t,`${n}[0]`),basedOn:i.length<11||-1===i[10]?void 0:Qt(C,i[10],`${n}[0][10]`),easing:0===i[11]?void 0:i[11],smoothness:-1===i[12]?void 0:i[12],randomSeed:null===i[13]?void 0:i[13]},...0===o[1]?{}:{position:o[1]},...0===o[2]?{}:{scale:o[2]},...null===o[3]?{}:{rotation:o[3]},...-1===o[4]?{}:{opacity:o[4]},...0===o[5]?{}:{fillColor:o[5]},...null===o[6]?{}:{tracking:o[6]},...Vt(o,7,"positionTrack",t,n),...Vt(o,8,"scaleTrack",t,n),...Vt(o,9,"rotationTrack",t,n),...Vt(o,10,"opacityTrack",t,n),...Vt(o,11,"fillColorTrack",t,n),...Vt(o,12,"trackingTrack",t,n)}}(e,n,`${o}[18][${t}]`))},...c.length<20||0===c[19]?{}:{expression:c[19]},...c.length<21?{}:Bt(c[20],n,`${o}[20]`),...c.length<22||0===c[21]?{}:{styleRuns:dn(c[21],`${o}[21]`).map((e,i)=>function(e,t,n,o){const i=dn(e,o);i.length<11&&pn(`Compact text style run is truncated at ${o}.`);const a=0===i[10]?void 0:dn(i[10],`${o}[10]`);void 0!==a&&a.length<5&&pn(`Compact text style run background is truncated at ${o}[10].`);return {start:i[0],end:i[1],...Dt(i[2],"fontFamily",t,`${o}[2]`),...0===i[3]?{}:{fontSize:i[3]},...Lt(i[4],t,`${o}[4]`),...-1===i[5]?{}:{fontStyle:Qt(["normal","italic"],i[5],`${o}[5]`)},...Dt(i[6],"fontResource",t,`${o}[6]`),...0===i[7]?{}:{lineHeight:i[7]},...null===i[8]?{}:{tracking:i[8]},...0===i[9]?{}:{color:i[9]},...void 0===a?{}:{lineBackground:{fill:a[0],...0===a[1]?{}:{stroke:a[1]},...0===a[2]?{}:{strokeWidth:a[2]},...0===a[3]?{}:{cornerRadius:a[3]},...0===a[4]?{}:{padding:a[4]}}},...i.length<12?{}:Vt(i,11,"fontSizeTrack",n,o),...i.length<13?{}:Vt(i,12,"lineHeightTrack",n,o),...i.length<14?{}:Vt(i,13,"trackingTrack",n,o)}}(e,t,n,`${o}[21][${i}]`))}},a,r,s);if(7===d)return c.length<7&&pn(`Compact sprite component is truncated at ${o}.`),Re({type:"sprite2d",resource:Kt(t,c[1],`${o}[1]`),size:c[2],...0===c[3]?{}:{position:c[3]},...0===c[4]?{}:{tint:c[4]},...0===c[5]?{}:{uvRect:c[5]},...Vt(c,6,"uvRectTrack",n,o)},a,r,s);pn(`Unknown compact component code ${d} at ${o}[0].`);}(e,n,r,`${d}[7][${o}]`,`$.nodes[${t}].components[${o}]`,s,c)),$=e.length<10||0===e[9]?void 0:function(e,t,n){return we(e,t,n)}(function(e,t,n){return dn(e,n).map((e,o)=>{const i=`${n}[${o}]`,a=dn(e,i,2),r=Qt(["tint","fill","opacity","color-matrix","blur","drop-shadow"],a[0],`${i}[0]`);return "tint"===r?(a.length<7&&pn(`Compact tint effect is truncated at ${i}.`),{kind:r,black:a[1],white:a[2],amount:a[3],...Vt(a,4,"blackTrack",t,i),...Vt(a,5,"whiteTrack",t,i),...Vt(a,6,"amountTrack",t,i)}):"fill"===r?(a.length<5&&pn(`Compact fill effect is truncated at ${i}.`),{kind:r,color:a[1],opacity:a[2],...Vt(a,3,"colorTrack",t,i),...Vt(a,4,"opacityTrack",t,i)}):"opacity"===r?{kind:r,opacity:a[1],...Vt(a,2,"opacityTrack",t,i)}:"color-matrix"===r?{kind:r,matrix:Zt(t,a[1],`${i}[1]`),...Vt(a,2,"matrixTrack",t,i)}:"blur"===r?{kind:r,radius:a[1],...Vt(a,2,"radiusTrack",t,i)}:(a.length<9&&pn(`Compact drop-shadow effect is truncated at ${i}.`),{kind:r,color:a[1],opacity:a[2],offset:a[3],blur:a[4],...Vt(a,5,"colorTrack",t,i),...Vt(a,6,"opacityTrack",t,i),...Vt(a,7,"offsetTrack",t,i),...Vt(a,8,"blurTrack",t,i)})})}(e[9],r,`${d}[9]`),`$.nodes[${t}].effects`,true===s.copyFloatData);return Object.freeze({id:o[t],...void 0===l?{}:{name:l},...void 0===a?{}:{parent:o[a]},...void 0===u||0===u?{}:{start:u},...void 0===f?{}:{duration:f},...0===e[5]?{}:{transform:Te(_t(e[5],`${d}[5]`),`$.nodes[${t}].transform`)},...void 0===m?{}:{composite:m},...void 0===$?{}:{effects:$},...void 0===p?{}:{components:Object.freeze(p)},...0===e[8]?{}:{extensions:Object.freeze({...fn(e[8],`${d}[8]`)})}})}(e,n,s,f,p[n],t,o,(e,t)=>{"path"===e?(h+=t,mn(h,a.maxPathValues,"path values",`$.nodes[${n}].components`)):"text"===e?(g+=t,mn(g,a.maxTextCharacters,"text characters",`$.nodes[${n}].components`)):(y+=t,mn(y,a.maxParticleCapacity,"particle capacity",`$.nodes[${n}].components`));});return $+=r.components?.length??0,mn($,a.maxComponents,"components",`$.nodes[${n}].components`),r}),b=dn(r[9],"$binary.metadata[9]");mn(b.length,a.maxTracks,"tracks","$binary.metadata[9]");const k=on(r[3],"$binary.metadata[3]");let x=0;const T=b.map((e,n)=>{const i=`$binary.metadata[9][${n}]`,r=dn(e,i,6),s=Xt(r[0],f.length,`${i}[0]`);return Ne({node:f[s],property:Qt($t,r[1],`${i}[1]`),interpolation:Qt(ht,r[2],`${i}[2]`),times:Zt(t,r[3],`${i}[3]`),values:Zt(t,r[4],`${i}[4]`),...0===r[5]?{}:{easings:Zt(t,r[5],`${i}[5]`)},...r.length<7||0===r[6]?{}:{spatialTangents:Zt(t,r[6],`${i}[6]`)}},n,m,k,true===o.copyFloatData,e=>{x+=e,mn(x,a.maxKeyframes,"keyframes",`$.tracks[${n}].times`);})}),z=nn(r[4],"$binary.metadata[4]");z<0&&pn("Frame rate must be positive or zero when omitted.");const w=0===r[12]?{}:fn(r[12],"$binary.metadata[12]");return he({...-1===r[0]?{}:{name:Kt(s,r[0],"$binary.metadata[0]")},canvas:Object.freeze({width:on(r[1],"$binary.metadata[1]"),height:on(r[2],"$binary.metadata[2]"),coordinateSystem:"screen-y-down"}),duration:k,...0===z?{}:{frameRate:z},endBehavior:Qt(gt,r[5],"$binary.metadata[5]"),resources:l,nodes:v,tracks:T,extensionsUsed:Jt(r[10],s,"$binary.metadata[10]"),extensionsRequired:Jt(r[11],s,"$binary.metadata[11]"),extensions:w},o,"binary",n,true)}(function(e,t,n){const o=new Map,i=new Map;let a=0;return function e(r,s){if(s>128&&A("Metadata nesting exceeds 128"),Array.isArray(r))return r.map(t=>e(t,s+1));if(!r||"object"!=typeof r)return r;const c=r;if(Object.hasOwn(c,x)){const e=Number(c[x]),r=t[e];if(r||w("Unknown blob index"),"bytes"===c.encoding)return r;const s="data-uri"===c.encoding?String(c.prefix):"",d=e+":"+s,l=i.get(d);if(void 0!==l)return l;a+=4*Math.ceil(r.length/3)+s.length,a>2*n&&A("Expanded resource text exceeds budget");let f=o.get(e);void 0===f&&(f=u(r),o.set(e,f));const m=s+f;return i.set(d,m),m}const d={};for(const[t,n]of Object.entries(c))Object.defineProperty(d,t,{value:e(n,s+1),enumerable:true,writable:true,configurable:true});return d}(e,0)}(o.metadata,o.blobs,n.maxInputBytes),o.floats,e,t,n)}function Nt(e,t,n){const o="layers"in e?e.layers:[e];if(1===o.length&&void 0===o[0].operation&&void 0===o[0].feather&&void 0===o[0].expansion&&void 0===o[0].expansionTrack&&("alpha"===o[0].mode||"alpha-inverted"===o[0].mode)){const e=o[0];return [yt.indexOf(e.kind),Yt(t,e.source,"composite source"),vt.indexOf(e.mode)]}return o.map(e=>[yt.indexOf(e.kind),Yt(t,e.source,"composite source"),vt.indexOf(e.mode),bt.indexOf(e.operation??"add"),e.feather??0,e.expansion??0,Mt(e.expansionTrack,n)])}function Ct(e,t){return void 0===e?null:"number"==typeof e?e:[-1,t.add(e)]}function It(e,t){return e.map(e=>"tint"===e.kind?[0,e.black,e.white,e.amount,Mt(e.blackTrack,t),Mt(e.whiteTrack,t),Mt(e.amountTrack,t)]:"fill"===e.kind?[1,e.color,e.opacity??1,Mt(e.colorTrack,t),Mt(e.opacityTrack,t)]:"opacity"===e.kind?[2,e.opacity,Mt(e.opacityTrack,t)]:"color-matrix"===e.kind?[3,t.add(e.matrix),Mt(e.matrixTrack,t)]:"blur"===e.kind?[4,e.radius,Mt(e.radiusTrack,t)]:[5,e.color,e.opacity,e.offset,e.blur,Mt(e.colorTrack,t),Mt(e.opacityTrack,t),Mt(e.offsetTrack,t),Mt(e.blurTrack,t)])}function Mt(e,t,n=false){return e?function(e,t,n=false){return [t.add(e.times,true),t.add(e.values,n),e.valueSize,ht.indexOf(e.interpolation),e.easings?t.add(e.easings,true):0]}(e,t,n):0}function Ut(e,t){return "solid"===e.kind?[0,e.color,Mt(e.colorTrack,t),Mt(e.opacityTrack,t),e.opacity??1]:["linear-gradient"===e.kind?1:2,e.start,e.end,t.add(e.stops),Mt(e.startTrack,t),Mt(e.endTrack,t),Mt(e.stopsTrack,t),Mt(e.opacityTrack,t),e.opacity??1]}function Ft(e,t){return [e.color,e.width,["butt","round","square"].indexOf(e.lineCap),["miter","round","bevel"].indexOf(e.lineJoin),e.miterLimit,e.dash?t.add(e.dash):0,e.dashOffset??0,Mt(e.colorTrack,t),Mt(e.opacityTrack,t),Mt(e.widthTrack,t),Mt(e.dashOffsetTrack,t),e.gradient?Ut(e.gradient,t):0,e.opacity??1]}function _t(e,t){const n=dn(e,t,5);return {...0===n[0]?{}:{position:n[0]},...null===n[1]?{}:{rotation:n[1]},...0===n[2]?{}:{scale:n[2]},...0===n[3]?{}:{anchor:n[3]},...-1===n[4]?{}:{opacity:n[4]}}}function Dt(e,t,n,o){const i=Gt(n,e,o);return void 0===i?{}:{[t]:i}}function Bt(e,t,n){const o=dn(e,n);o.length<3&&pn(`Compact text layout fields are truncated at ${n}.`);const i=0===o[2]?void 0:dn(o[2],`${n}[2]`);void 0!==i&&i.length<5&&pn(`Compact text line background is truncated at ${n}[2].`);const a=o.length<6||-1===o[5]?-1:tn(o[5],`${n}[5]`);return a>3&&pn(`Compact text overflow is invalid at ${n}[5].`),{...1===o[0]?{fit:"scale"}:2===o[0]?{fit:"font-size"}:{},...1===o[1]?{wrap:"word"}:{},...o.length<4||0===o[3]?{}:{paragraphSpacing:o[3]},...o.length<5?{}:Vt(o,4,"paragraphSpacingTrack",t,n),...a<0?{}:{overflow:["visible","hidden","clip","ellipsis"][a]},...o.length<7||-1===o[6]?{}:{fitFromBaseline:1===o[6]},...void 0===i?{}:{lineBackground:{fill:i[0],...0===i[1]?{}:{stroke:i[1]},...0===i[2]?{}:{strokeWidth:i[2]},...0===i[3]?{}:{cornerRadius:i[3]},...0===i[4]?{}:{padding:i[4]}}}}}function Lt(e,t,n){if(null===e)return {};if("number"==typeof e)return {fontWeight:e};const o=dn(e,n,2);return  -1!==o[0]&&pn(`Invalid compact font weight tag at ${n}[0].`),{fontWeight:Kt(t,o[1],`${n}[1]`)}}function Vt(e,t,n,o,i){return 0===e[t]?{}:{[n]:qt(e[t],o,`${i}[${t}]`)}}function qt(e,t,n){const o=dn(e,n,5);return {times:Zt(t,o[0],`${n}[0]`),values:Zt(t,o[1],`${n}[1]`),valueSize:o[2],interpolation:Qt(ht,o[3],`${n}[3]`),...0===o[4]?{}:{easings:Zt(t,o[4],`${n}[4]`)}}}function Pt(e,t,n){const o=dn(e,n,4),i=Qt(["solid","linear-gradient","radial-gradient"],o[0],`${n}[0]`);return "solid"===i?{kind:i,color:o[1],...Vt(o,2,"colorTrack",t,n),...Vt(o,3,"opacityTrack",t,n),...o.length<5||1===o[4]?{}:{opacity:o[4]}}:(o.length<8&&pn(`Compact vector gradient is truncated at ${n}.`),{kind:i,start:o[1],end:o[2],stops:Zt(t,o[3],`${n}[3]`),...Vt(o,4,"startTrack",t,n),...Vt(o,5,"endTrack",t,n),...Vt(o,6,"stopsTrack",t,n),...Vt(o,7,"opacityTrack",t,n),...o.length<9||1===o[8]?{}:{opacity:o[8]}})}function Ht(e,t,n){const o=dn(e,n,11);return {color:o[0],width:o[1],lineCap:Qt(["butt","round","square"],o[2],`${n}[2]`),lineJoin:Qt(["miter","round","bevel"],o[3],`${n}[3]`),miterLimit:o[4],...0===o[5]?{}:{dash:Zt(t,o[5],`${n}[5]`)},...0===o[6]?{}:{dashOffset:o[6]},...Vt(o,7,"colorTrack",t,n),...Vt(o,8,"opacityTrack",t,n),...Vt(o,9,"widthTrack",t,n),...Vt(o,10,"dashOffsetTrack",t,n),...o.length<12||0===o[11]?{}:{gradient:Pt(o[11],t,`${n}[11]`)},...o.length<13||1===o[12]?{}:{opacity:o[12]}}}function Wt(e,t,n,o){const i=Xt(e[1],t.length,`${o}[1]`);return Object.freeze({kind:Qt(yt,e[0],`${o}[0]`),source:t[i],mode:Qt(vt,e[2],`${o}[2]`),...e.length<4?{}:{operation:Qt(bt,e[3],`${o}[3]`)},...e.length<5||0===e[4]?{}:{feather:sn(e[4],2,`${o}[4]`)},...e.length<6||0===e[5]?{}:{expansion:nn(e[5],`${o}[5]`)},...e.length<7?{}:Vt(e,6,"expansionTrack",n,o)})}function Zt(e,t,n){const o=dn(t,n,2),i=en(o[0],`${n}[0]`),a=en(o[1],`${n}[1]`);return i+a>e.length&&pn(`Float range is outside the pool at ${n}.`),e.subarray(i,i+a)}function Jt(e,t,n){const o=new Set;return dn(e,n).map((e,i)=>{const a=Kt(t,e,`${n}[${i}]`);return a.trim()||pn(`Expected a non-empty string at ${n}[${i}].`),o.has(a)&&pn(`Duplicate string-table value at ${n}[${i}].`),o.add(a),a})}function Gt(e,t,n){const o=tn(t,n);return  -1===o?void 0:Kt(e,o,n)}function Kt(e,t,n){return e[Xt(t,e.length,n)]}function Qt(e,t,n){return e[Xt(t,e.length,n)]}function Xt(e,t,n){const o=tn(e,n);return (o<0||o>=t)&&pn(`Index is outside its table at ${n}.`),o}function Yt(e,t,n){const o=e.get(t);return void 0===o&&pn(`Missing ${n} "${t}" while encoding.`),o}function en(e,t){const n=tn(e,t);return (n<0||n>4294967295)&&pn(`Expected an unsigned integer at ${t}.`),n}function tn(e,t){return "number"==typeof e&&Number.isSafeInteger(e)||pn(`Expected an integer at ${t}.`),e}function nn(e,t){return "number"==typeof e&&Number.isFinite(e)||pn(`Expected a finite number at ${t}.`),e}function on(e,t){const n=nn(e,t);return n<=0&&pn(`Expected a positive number at ${t}.`),n}function an(e,t,n){const o=dn(e,n,t);return o.length!==t&&pn(`Expected exactly ${t} entries at ${n}.`),o.map((e,t)=>nn(e,`${n}[${t}]`))}function rn(e,t,n){const o=an(e,t,n);for(let e=0;e<o.length;e++)o[e]<=0&&pn(`Expected positive tuple values at ${n}[${e}].`);return Object.freeze(o)}function sn(e,t,n){const o=an(e,t,n);for(let e=0;e<o.length;e++)o[e]<0&&pn(`Expected non-negative tuple values at ${n}[${e}].`);return Object.freeze(o)}function cn(e,t,n){const o=an(e,t,n);for(let e=0;e<o.length;e++)(o[e]<0||o[e]>1)&&pn(`Expected tuple values in [0, 1] at ${n}[${e}].`);return Object.freeze(o)}function dn(e,t,n=0){const o=function(e,t){Array.isArray(e)||pn(`Expected an array at ${t}.`);return e}(e,t);return o.length<n&&pn(`Expected at least ${n} entries at ${t}.`),o}function ln(e,t){const n=dn(e,t,1);return {radius:n[0],...n.length<2||0===n[1]?{}:{offset:n[1]}}}function un(e,t){const n=dn(e,t,4);return {radius:n[0],...0===n[1]?{}:{offset:n[1]},inner:1===Xt(n[2],2,`${t}[2]`),space:Qt(["local","world"],n[3],`${t}[3]`)}}function fn(e,t){return e&&"object"==typeof e&&!Array.isArray(e)||pn(`Expected an object at ${t}.`),e}function mn(t,n,o,i){if(t>n)throw new r$1("E_ANIMATION_LIMIT_EXCEEDED",`${o} count ${t} exceeds limit ${n}.`,i)}function pn(t){throw new r$1("E_ANIMATION_INVALID_BINARY",t,"$binary")}

const o=Object.freeze({}),s=new TextDecoder,c=new TextEncoder;function a(c,a=o){if(c instanceof ArrayBuffer){const r=jt(c,a);if(r)return r;const o=pe(a);if(c.byteLength>o.maxInputBytes)throw new r$1("E_ANIMATION_LIMIT_EXCEEDED",`Input exceeds ${o.maxInputBytes} bytes.`,"$");return I(s.decode(c),a)}return "string"==typeof c?I(c,a):$e(c,a,"json")}function I(t,o){const s=pe(o);if(c.encode(t).byteLength>s.maxInputBytes)throw new r$1("E_ANIMATION_LIMIT_EXCEEDED",`Input exceeds ${s.maxInputBytes} bytes.`,"$");let a;try{a=JSON.parse(t);}catch(t){throw new r$1("E_ANIMATION_INVALID_FORMAT",`Animation JSON cannot be decoded: ${t instanceof Error?t.message:String(t)}.`,"$")}return $e(a,o,"json")}

const SHADER_EFFECT = 'org.haiyue.shader-effect@1';
const PROJECT_MIME = 'application/vnd.haiyue.shader-project+json';
/** The editor project is opaque round-trip data. Playback uses only the linked WGSL. */
function isShaderProject(resource) {
    return resource.type === 'binary' && resource.id === 'shaderlab-project' && resource.mimeType === PROJECT_MIME
        && resource.uri.startsWith('data:' + PROJECT_MIME + ';base64,')
        && /^[A-Za-z0-9+/]+={0,2}$/.test(resource.uri.slice(resource.uri.indexOf(',') + 1));
}
/** A ShaderLab author opts in per pass. Unmarked passes keep their original four channels. */
function usesJigsawInput(stage) {
    const markers = stage.wgsl.match(/^[ \t]*\/\/[ \t]*@haiyue-jigsaw\b[^\r\n]*/gm);
    if (!markers)
        return false;
    if (markers.length !== 1 || markers[0].trim() !== '// @haiyue-jigsaw 1')
        throw new Error('不支持的 HYA 拼图交互协议版本');
    if (stage.channels[3]?.kind !== 'none')
        throw new Error('HYA 拼图交互需要空闲的 iChannel3');
    return true;
}
const record$2 = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
const pair = (v) => Array.isArray(v) && v.length === 2 && v.every(Number.isFinite);
const finite = (v) => typeof v === 'number' && Number.isFinite(Math.fround(v));
function validValue(p, v) {
    if (p.kind === 'bool')
        return typeof v === 'boolean';
    if (p.kind === 'color')
        return typeof v === 'string' && /^#[\da-f]{6}$/i.test(v);
    return p.kind === 'float' && finite(p.min) && finite(p.max) && p.min < p.max && finite(p.step) && p.step > 0
        && finite(v) && v >= p.min && v <= p.max;
}
const PASS_ORDER = ['buffer-a', 'buffer-b', 'buffer-c', 'buffer-d', 'image'];
const validId = (v) => typeof v === 'string' && /^[\w.-]{1,160}$/.test(v);
/** The Image output is the puzzle RTT. Only self/forward references require a previous frame. */
function feedbackBuffers(shader) {
    const rendered = new Set(), feedback = new Set();
    for (const stage of shader.passes) {
        for (const input of stage.channels)
            if (input.kind === 'buffer' && !rendered.has(input.pass))
                feedback.add(input.pass);
        rendered.add(stage.id);
    }
    return feedback;
}
/** The pinned spec predates the HYA v3 "continue" end tag (3). Only adapt the sixth
 * numeric field of ShaderLab's compact header. The public parser validates the whole
 * envelope, and the original bytes remain intact for saving and re-export. */
function decodeWallpaper(buffer, decode) {
    if (buffer.byteLength < 64)
        return decode(buffer);
    const header = new DataView(buffer);
    if (header.getUint32(0, true) !== 0x31415948 || header.getUint32(4, true) !== 3 || header.getUint32(8, true) !== 48)
        return decode(buffer);
    const prefix = new TextDecoder().decode(new Uint8Array(buffer, 48, Math.min(160, buffer.byteLength - 48)));
    const match = /^\[\[(?:[\d.eE+-]+,){5}3(?=,\[)/.exec(prefix);
    if (!match)
        return decode(buffer);
    const temporary = buffer.slice(0);
    new Uint8Array(temporary)[48 + match[0].length - 1] = 48; // ASCII '0' (loop) for the legacy parser only
    const document = decode(temporary);
    if (document.extensionsRequired.length !== 1 || document.extensionsRequired[0] !== SHADER_EFFECT || !puzzleShader(document))
        throw new Error('仅独立 HYA 着色器支持连续播放');
    return Object.assign({}, document, { backingBuffer: buffer, continuousShader: true });
}
function shaderRegistry() {
    const extensions = new s$1();
    extensions.register({ id: SHADER_EFFECT, validateComponent(c, context) {
            if (c.abi !== 'frame-uniforms-v1' || !pair(c.size) || !c.size.every(n => Number.isInteger(n) && n > 0 && n <= 2048)
                || c.position !== undefined && !pair(c.position))
                context.fail('HYA 着色器版本或尺寸无效');
            if (!Array.isArray(c.textures) || c.textures.length > 20 || !Array.isArray(c.passes) || c.passes.length < 1 || c.passes.length > 5)
                return context.fail('HYA 着色器纹理或通道数量无效');
            const textures = new Set(), stages = new Set();
            for (const texture of c.textures) {
                if (!record$2(texture) || !validId(texture.id) || textures.has(texture.id) || texture.dimension !== '2d'
                    || !Array.isArray(texture.resources) || texture.resources.length !== 1 || !validId(texture.resources[0]))
                    return context.fail('HYA 着色器仅支持内嵌二维纹理');
                textures.add(texture.id);
            }
            let previous = -1, codeSize = 0;
            for (const pass of c.passes) {
                if (!record$2(pass) || typeof pass.id !== 'string' || PASS_ORDER.indexOf(pass.id) <= previous
                    || !Array.isArray(pass.channels) || pass.channels.length !== 4
                    || !Array.isArray(pass.dimensions) || pass.dimensions.length !== 4 || !pass.dimensions.every(v => v === '2d'))
                    return context.fail('HYA 着色器通道顺序或维度无效');
                previous = PASS_ORDER.indexOf(pass.id);
                stages.add(pass.id);
                if (typeof pass.wgsl !== 'string' || !pass.wgsl.trim() || pass.wgsl.length > 1048576 || (codeSize += pass.wgsl.length) > 2097152)
                    return context.fail('HYA 着色器代码无效或过大');
            }
            if (!stages.has('image'))
                return context.fail('HYA 着色器缺少 Image 输出');
            for (const pass of c.passes)
                for (const input of pass.channels) {
                    if (!record$2(input) || !(input.kind === 'none'
                        || input.kind === 'texture' && validId(input.texture) && textures.has(input.texture)
                        || input.kind === 'buffer' && validId(input.pass) && input.pass !== 'image' && stages.has(input.pass)))
                        return context.fail('HYA 着色器引用了无效的纹理或 Buffer');
                }
            if (!Array.isArray(c.parameters) || c.parameters.length > 8 || !Array.isArray(c.presets) || c.presets.length > 20)
                return context.fail('HYA 着色器参数无效');
            const slots = new Map();
            for (const p of c.parameters) {
                if (!record$2(p) || typeof p.slot !== 'number' || !Number.isInteger(p.slot) || p.slot < 0 || p.slot > 7 || slots.has(p.slot))
                    return context.fail('HYA 着色器参数槽无效');
                if (typeof p.name !== 'string' || !p.name.length || p.name.length > 60 || !validValue(p, p.value) || !validValue(p, p.initial))
                    return context.fail('HYA 着色器参数值无效');
                slots.set(p.slot, p);
            }
            const names = new Set();
            for (const preset of c.presets) {
                if (!record$2(preset) || typeof preset.name !== 'string' || !preset.name.length || preset.name.length > 60
                    || names.has(preset.name) || !record$2(preset.values))
                    return context.fail('HYA 着色器预设无效或重名');
                names.add(preset.name);
                for (const [slot, value] of Object.entries(preset.values)) {
                    const parameter = slots.get(Number(slot));
                    if (!/^[0-7]$/.test(slot) || !parameter || !validValue(parameter, value))
                        return context.fail('HYA 着色器预设参数无效');
                }
            }
        } });
    return extensions;
}
function boundTextures(shader) {
    const used = new Set();
    for (const pass of shader.passes)
        for (const input of pass.channels)
            if (input.kind === 'texture')
                used.add(input.texture);
    return shader.textures.filter(texture => used.has(texture.id));
}
function puzzleShader(document) {
    const node = document.nodes.find(n => n.components?.some(c => c.type === SHADER_EFFECT));
    if (!node)
        return;
    const shader = node.components[0];
    const { width, height } = document.canvas;
    if (document.nodes.length !== 1 || node.components.length !== 1 || node.effects?.length || node.composite
        || document.tracks.length || Object.keys(document.extensions).length || node.transform || node.start || node.duration !== undefined && node.duration < document.duration
        || shader.size[0] !== width || shader.size[1] !== height
        || shader.position && (shader.position[0] !== width / 2 || shader.position[1] !== height / 2))
        throw new Error('拼图只支持铺满画布的独立 HYA 着色器');
    for (const stage of shader.passes)
        usesJigsawInput(stage);
    for (const texture of shader.textures) {
        if (!document.resources.some(r => r.type === 'image' && r.id === texture.resources[0]))
            throw new Error('HYA 着色器缺少内嵌图片：' + texture.resources[0]);
    }
    return shader;
}

const RADIUS = 200;
const defaultSphere = () => ({ count: 32, guided: true, yaw: .18, pitch: -0.12 });
const dot = (a, b) => a.x * b.x + a.y * b.y + a.z * b.z;
const unit = (x, y, z) => {
    const n = Math.hypot(x, y, z);
    return { x: x / n, y: y / n, z: z / n };
};
function tangent(n) {
    const right = Math.hypot(n.x, n.z) < 1e-8 ? { x: 1, y: 0, z: 0 } : unit(n.z, 0, -n.x);
    return { right, down: unit(n.y * right.z, n.z * right.x - n.x * right.z, -n.y * right.x) };
}
/** The 32-cell ball truncates each icosahedron edge at its thirds. Higher
 * resolutions use the dual of a frequency-2 or frequency-3 geodesic mesh. */
function sphereFaces(count) {
    const phi = (1 + Math.sqrt(5)) / 2;
    const base = [];
    for (const a of [-1, 1])
        for (const b of [-phi, phi])
            base.push(unit(0, a, b), unit(a, b, 0), unit(b, 0, a));
    const cells = [];
    const index = new Map();
    function cell(normal) {
        const key = [normal.x, normal.y, normal.z].map(v => Math.round(v * 1e7)).join('/');
        if (!index.has(key)) {
            index.set(key, cells.length);
            cells.push({ normal, corners: [], neighbors: [] });
        }
        return index.get(key);
    }
    const corners = new Map();
    function corner(key, vertex, ...ids) {
        if (!corners.has(key))
            corners.set(key, { vertex, owners: new Set() });
        const entry = corners.get(key);
        for (const id of ids)
            entry.owners.add(id);
    }
    function triangle(i, j, k) {
        const [a, b, c] = [cells[i].normal, cells[j].normal, cells[k].normal];
        corner([i, j, k].sort().join('/'), unit(a.x + b.x + c.x, a.y + b.y + c.y, a.z + b.z + c.z), i, j, k);
    }
    base.forEach(cell);
    for (const [i, a] of base.entries())
        for (const [j, b] of base.entries())
            for (const [k, c] of base.entries()) {
                if (i >= j || j >= k || Math.min(dot(a, b), dot(b, c), dot(c, a)) < .44)
                    continue;
                if (count === 32) {
                    const face = cell(unit(a.x + b.x + c.x, a.y + b.y + c.y, a.z + b.z + c.z));
                    for (const p of [i, j, k])
                        for (const q of [i, j, k])
                            if (p !== q) {
                                const u = base[p], v = base[q];
                                corner(p + '/' + q, unit(2 * u.x + v.x, 2 * u.y + v.y, 2 * u.z + v.z), p, face);
                            }
                }
                else {
                    const f = count === 42 ? 2 : 3;
                    const at = (s, t) => cell(unit(a.x * (f - s - t) + b.x * s + c.x * t, a.y * (f - s - t) + b.y * s + c.y * t, a.z * (f - s - t) + b.z * s + c.z * t));
                    for (let s = 0; s < f; s++)
                        for (let t = 0; s + t < f; t++) {
                            triangle(at(s, t), at(s + 1, t), at(s, t + 1));
                            if (s + t + 1 < f)
                                triangle(at(s + 1, t), at(s + 1, t + 1), at(s, t + 1));
                        }
                }
            }
    for (const { vertex, owners } of corners.values())
        for (const id of owners) {
            const face = cells[id];
            face.corners.push(vertex);
            for (const other of owners)
                if (other !== id && !face.neighbors.includes(other))
                    face.neighbors.push(other);
        }
    for (const face of cells) {
        const { right, down } = tangent(face.normal);
        const angle = (v) => Math.atan2(dot(v, down), dot(v, right));
        face.corners.sort((a, b) => angle(a) - angle(b));
    }
    return cells;
}
// Tray positions use the same world units as the globe. Portrait layout swaps the two axes.
function tray(count) {
    const columns = count === 32 ? 3 : count === 42 ? 3 : 5;
    const rows = Math.ceil(count / 2 / columns);
    const step = RADIUS * 2.22 / rows;
    return { columns, rows, step, extent: RADIUS * 1.12 + columns * step };
}
function validTraySlots(count, groups) {
    const { columns, rows, step } = tray(count);
    const slots = new Set();
    for (const { x, y } of groups) {
        if (x === 0 && y === 0)
            continue;
        const col = 2 * (Math.abs(x) - RADIUS * 1.12) / step, row = 2 * y / step;
        if (Math.abs(col - Math.round(col)) > 1e-6 || Math.abs(row - Math.round(row)) > 1e-6 ||
            Math.round(col) < 1 || Math.round(col) >= 2 * columns || Math.abs(Math.round(row)) >= rows)
            return false;
        const key = [Math.sign(x), Math.round(col), Math.round(row)].join('/');
        if (slots.has(key))
            return false;
        slots.add(key);
    }
    return true;
}
function arrangeSphere(puzzle) {
    const { columns, step } = tray(puzzle.sphere.count);
    const loose = puzzle.groups.filter(g => g.x !== 0 || g.y !== 0).sort((a, b) => a.order - b.order);
    loose.forEach((group, i) => {
        const total = Math.ceil((loose.length - i % 2) / 2), rows = Math.ceil(total / columns);
        const missing = rows * columns - total, first = Math.floor(missing / 2);
        const slot = Math.floor(i / 2) + first, row = Math.floor(slot / columns);
        // Distribute unused places equally between the first and last rows.
        const shift = (row === rows - 1 ? (missing - first) / 2 : 0) - (row === 0 ? first / 2 : 0);
        group.x = (i % 2 ? 1 : -1) * (RADIUS * 1.12 + (slot % columns + .5 + shift) * step);
        group.y = (row - (rows - 1) / 2) * step;
    });
}
function createSpherePuzzle(rows, cols, state, seed) {
    const faces = sphereFaces(state.count);
    const pieces = faces.map((face, id) => ({ id, row: 0, col: id, center: { x: 0, y: 0 },
        edges: [0, 0, 0, 0], neighbors: face.neighbors, face }));
    const groups = pieces.map(({ id }) => ({ id, pieces: [id], angle: 0, x: 1, y: 0, order: id }));
    for (let i = groups.length - 1; i > 0; i--) {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        const j = Math.floor(seed / 4294967296 * (i + 1));
        [groups[i].order, groups[j].order] = [groups[j].order, groups[i].order];
    }
    const step = tray(state.count).step;
    const puzzle = { rows, cols, width: 2 * RADIUS, height: 2 * RADIUS, cellWidth: step, cellHeight: step,
        allowRotation: false, cutStyle: 'sphere', sphere: { ...state }, pieces, groups, moves: 0 };
    arrangeSphere(puzzle);
    return puzzle;
}

/** Historical cuts remain available to reconstruct existing saves exactly. */
function voronoiCells(rows, cols, width, height, random) {
    const sites = Array.from({ length: rows * cols }, (_, id) => ({
        x: (id % cols + .15 + random() * .7) * width / cols - width / 2,
        y: (Math.floor(id / cols) + .15 + random() * .7) * height / rows - height / 2,
    }));
    return sites.map((site, id) => {
        let polygon = [{ x: -width / 2, y: -height / 2 }, { x: width / 2, y: -height / 2 }, { x: width / 2, y: height / 2 }, { x: -width / 2, y: height / 2 }];
        for (let other = 0; other < sites.length; other++) {
            if (other === id)
                continue;
            const q = sites[other], nx = q.x - site.x, ny = q.y - site.y;
            const d = (q.x * q.x + q.y * q.y - site.x * site.x - site.y * site.y) / 2;
            const next = [];
            for (let i = 0; i < polygon.length; i++) {
                const a = polygon[i], b = polygon[(i + 1) % polygon.length];
                const da = a.x * nx + a.y * ny - d, db = b.x * nx + b.y * ny - d;
                if (da <= 0)
                    next.push(a);
                if ((da <= 0) !== (db <= 0)) {
                    const t = da / (da - db);
                    next.push({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
                }
            }
            polygon = next;
        }
        return polygon;
    });
}
/** A star of radial cracks, staggered cross cracks and the exact rectangular perimeter. */
function impactFracture(count, width, height, random) {
    const origin = { x: (random() - .5) * .22, y: (random() - .5) * .22 };
    const impact = { x: origin.x * width, y: origin.y * height };
    const corners = [{ x: -0.5, y: -0.5 }, { x: .5, y: -0.5 }, { x: .5, y: .5 }, { x: -0.5, y: .5 }];
    if (count === 1)
        return { cells: [corners.map(p => ({ x: p.x * width, y: p.y * height }))], impact };
    const spokes = Math.min(count, Math.max(3, Math.min(18, Math.round(Math.sqrt(count) * 1.65))));
    const turn = Math.PI * 2, phase = random() * turn;
    const angles = Array.from({ length: spokes }, (_, i) => phase + turn * (i + (count === 2 ? 0 : (random() - .5) * .32)) / spokes);
    angles.push(angles[0] + turn);
    const angleOf = (p) => { let a = Math.atan2(p.y - origin.y, p.x - origin.x); while (a < angles[0])
        a += turn; return a; };
    const rim = (angle) => {
        const x = Math.cos(angle), y = Math.sin(angle);
        const distance = Math.min(Math.abs(x) < 1e-12 ? Infinity : ((x > 0 ? .5 : -0.5) - origin.x) / x, Math.abs(y) < 1e-12 ? Infinity : ((y > 0 ? .5 : -0.5) - origin.y) / y);
        return { x: origin.x + x * distance, y: origin.y + y * distance };
    };
    const cells = [];
    const innerRadius = Math.min((.5 - Math.abs(origin.x)) * width, (.5 - Math.abs(origin.y)) * height) * .88;
    for (let sector = 0; sector < spokes; sector++) {
        const start = angles[sector], end = angles[sector + 1];
        const boundary = [rim(start), ...corners.filter(p => angleOf(p) > start + 1e-10 && angleOf(p) < end - 1e-10).sort((a, b) => angleOf(a) - angleOf(b)), rim(end)];
        const layers = Math.floor(count / spokes) + (sector < count % spokes ? 1 : 0);
        const ring = (level) => boundary.map(p => {
            const distance = Math.hypot((p.x - origin.x) * width, (p.y - origin.y) * height);
            const radius = innerRadius * (level / layers + Math.sin(angleOf(p) * 7 + level * 3.7 + phase) * .1 / layers);
            const fraction = level === 0 ? 0 : level === layers ? 1 : radius / distance;
            return { x: (origin.x + (p.x - origin.x) * fraction) * width, y: (origin.y + (p.y - origin.y) * fraction) * height };
        });
        for (let layer = 0; layer < layers; layer++) {
            const polygon = [...ring(layer + 1), ...ring(layer).reverse()];
            cells.push(polygon.filter((p, i) => { const q = polygon[(i + polygon.length - 1) % polygon.length]; return Math.hypot(p.x - q.x, p.y - q.y) > 1e-10; }));
        }
    }
    return { cells, impact };
}
function polygonArea(polygon) {
    return Math.abs(polygon.reduce((sum, p, i) => { const q = polygon[(i + 1) % polygon.length]; return sum + p.x * q.y - q.x * p.y; }, 0)) / 2;
}
function clipCell(polygon, normal, distance, side) {
    const result = [];
    for (let i = 0; i < polygon.length; i++) {
        const a = polygon[i], b = polygon[(i + 1) % polygon.length];
        const da = (a.x * normal.x + a.y * normal.y - distance) * side, db = (b.x * normal.x + b.y * normal.y - distance) * side;
        if (da <= 0)
            result.push(a);
        if ((da <= 0) !== (db <= 0)) {
            const t = da / (da - db);
            result.push({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
        }
    }
    return result;
}
/** Split the longest outer shards, accepting only cuts that keep both halves connected. */
function refinedImpactFracture(count, width, height, random) {
    if (count < 8)
        return impactFracture(count, width, height, random);
    const fracture = impactFracture(Math.max(3, Math.floor(count / 2)), width, height, random);
    const diameter = (polygon) => Math.hypot(Math.max(...polygon.map(p => p.x)) - Math.min(...polygon.map(p => p.x)), Math.max(...polygon.map(p => p.y)) - Math.min(...polygon.map(p => p.y)));
    while (fracture.cells.length < count) {
        const index = fracture.cells.map((polygon, index) => ({ index, area: polygonArea(polygon) })).sort((a, b) => b.area - a.area || a.index - b.index)[0].index;
        const polygon = fracture.cells[index], area = polygonArea(polygon);
        const center = { x: polygon.reduce((sum, p) => sum + p.x, 0) / polygon.length, y: polygon.reduce((sum, p) => sum + p.y, 0) / polygon.length };
        const radial = Math.atan2(center.y - fracture.impact.y, center.x - fracture.impact.x), jitter = (random() - .5) * .22;
        const spanX = Math.max(...polygon.map(p => p.x)) - Math.min(...polygon.map(p => p.x)), spanY = Math.max(...polygon.map(p => p.y)) - Math.min(...polygon.map(p => p.y));
        let best;
        for (const angle of [(spanX >= spanY ? 0 : Math.PI / 2) + jitter, radial + jitter, radial + Math.PI / 2]) {
            const normal = { x: Math.cos(angle), y: Math.sin(angle) }, projections = polygon.map(p => p.x * normal.x + p.y * normal.y);
            let low = Math.min(...projections), high = Math.max(...projections);
            for (let iteration = 0; iteration < 24; iteration++) {
                const mid = (low + high) / 2;
                if (polygonArea(clipCell(polygon, normal, mid, 1)) < area / 2)
                    low = mid;
                else
                    high = mid;
            }
            const distance = (low + high) / 2;
            const crossings = projections.filter((projection, i) => (projection < distance) !== (projections[(i + 1) % projections.length] < distance)).length;
            if (crossings !== 2)
                continue;
            const halves = [clipCell(polygon, normal, distance, 1), clipCell(polygon, normal, distance, -1)];
            if (halves.some(half => half.length < 3 || polygonArea(half) < area * .1))
                continue;
            const score = Math.max(...halves.map(diameter));
            if (!best || score < best.score)
                best = { halves, score };
        }
        if (!best)
            throw new Error('Unable to subdivide a glass shard');
        fracture.cells[index] = best.halves[0];
        fracture.cells.push(best.halves[1]);
    }
    return fracture;
}
/** Continuous strike-to-rim rays carry every cross-cut; no unrelated subdivision directions. */
function radialImpactFracture(count, width, height, random) {
    const impact = { x: (random() - .5) * .22 * width, y: (random() - .5) * .22 * height };
    const corners = [{ x: -width / 2, y: -height / 2 }, { x: width / 2, y: -height / 2 }, { x: width / 2, y: height / 2 }, { x: -width / 2, y: height / 2 }];
    if (count === 1)
        return { cells: [corners], impact };
    const spokes = Math.min(count, Math.max(3, Math.min(24, Math.round(Math.sqrt(count) * 2.6))));
    const turn = Math.PI * 2, phase = random() * turn;
    const angles = Array.from({ length: spokes }, (_, i) => phase + turn * (i + (count === 2 ? 0 : (random() - .5) * .24)) / spokes);
    angles.push(angles[0] + turn);
    const angleOf = (p) => { let angle = Math.atan2(p.y - impact.y, p.x - impact.x); while (angle < angles[0])
        angle += turn; return angle; };
    const rim = (angle) => {
        const x = Math.cos(angle), y = Math.sin(angle);
        const distance = Math.min(Math.abs(x) < 1e-12 ? Infinity : ((x > 0 ? width / 2 : -width / 2) - impact.x) / x, Math.abs(y) < 1e-12 ? Infinity : ((y > 0 ? height / 2 : -height / 2) - impact.y) / y);
        return { x: impact.x + x * distance, y: impact.y + y * distance };
    };
    const sectors = Array.from({ length: spokes }, (_, i) => {
        const start = angles[i], end = angles[i + 1];
        const polygon = [impact, rim(start), ...corners.filter(p => angleOf(p) > start + 1e-10 && angleOf(p) < end - 1e-10).sort((a, b) => angleOf(a) - angleOf(b)), rim(end)];
        return { polygon, area: polygonArea(polygon), angle: (start + end) / 2, layers: 1 };
    });
    for (let extra = spokes; extra < count; extra++) {
        const largest = sectors.reduce((a, b) => b.area / b.layers > a.area / a.layers ? b : a);
        largest.layers++;
    }
    const cells = [];
    for (const sector of sectors) {
        const normal = { x: Math.cos(sector.angle), y: Math.sin(sector.angle) };
        const projections = sector.polygon.map(p => p.x * normal.x + p.y * normal.y), low = Math.min(...projections), high = Math.max(...projections);
        const cuts = [];
        for (let level = 1; level < sector.layers; level++) {
            const target = sector.area * (level + (random() - .5) * .2) / sector.layers;
            let a = low, b = high;
            for (let iteration = 0; iteration < 26; iteration++) {
                const mid = (a + b) / 2;
                if (polygonArea(clipCell(sector.polygon, normal, mid, 1)) < target)
                    a = mid;
                else
                    b = mid;
            }
            cuts.push((a + b) / 2);
        }
        for (let layer = 0; layer < sector.layers; layer++) {
            let polygon = sector.polygon;
            if (layer < cuts.length)
                polygon = clipCell(polygon, normal, cuts[layer], 1);
            if (layer > 0)
                polygon = clipCell(polygon, normal, cuts[layer - 1], -1);
            cells.push(polygon);
        }
    }
    return { cells, impact };
}
/** Point contacts cannot snap: require an actual shared segment. */
function shareEdge(a, b) {
    for (let i = 0; i < a.length; i++) {
        const p = a[i], q = a[(i + 1) % a.length], dx = q.x - p.x, dy = q.y - p.y, length = Math.hypot(dx, dy);
        if (length < 1e-7)
            continue;
        const onLine = b.filter(v => Math.abs((v.x - p.x) * dy - (v.y - p.y) * dx) / length < 1e-6);
        if (onLine.length < 2)
            continue;
        const offsets = onLine.map(v => ((v.x - p.x) * dx + (v.y - p.y) * dy) / length);
        if (Math.min(length, Math.max(...offsets)) - Math.max(0, Math.min(...offsets)) > 1e-6)
            return true;
    }
    return false;
}

const normalizeAngle = (angle) => ((angle % 4) + 4) % 4;
function rotate(point, angle) {
    switch (normalizeAngle(angle)) {
        case 1: return { x: -point.y, y: point.x };
        case 2: return { x: -point.x, y: -point.y };
        case 3: return { x: point.y, y: -point.x };
        default: return { ...point };
    }
}
function random(seed) {
    let state = seed >>> 0;
    return () => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return state / 4294967296; };
}
function createPuzzle(rows, cols, aspect, allowRotation, seed, cutStyle = 'classic', glassPattern = 'impact-v3', sphere = defaultSphere()) {
    if (![rows, cols].every(n => Number.isInteger(n) && n >= 1 && n <= 12) || !Number.isFinite(aspect) || aspect <= 0)
        throw new Error('Invalid puzzle dimensions');
    if (cutStyle === 'sphere')
        return createSpherePuzzle(rows, cols, sphere, seed);
    const width = Math.min(600, 450 * aspect), height = width / aspect;
    const cellWidth = width / cols, cellHeight = height / rows, rng = random(seed);
    const pieces = [];
    for (let row = 0; row < rows; row++)
        for (let col = 0; col < cols; col++) {
            const id = row * cols + col;
            pieces.push({ id, row, col, center: { x: (col + .5) * cellWidth - width / 2, y: (row + .5) * cellHeight - height / 2 },
                edges: [row ? -pieces[id - cols].edges[2] : 0, col < cols - 1 ? (rng() < .5 ? -1 : 1) : 0,
                    row < rows - 1 ? (rng() < .5 ? -1 : 1) : 0, col ? -pieces[id - 1].edges[1] : 0] });
        }
    if (cutStyle !== 'classic' && cutStyle !== 'glass')
        throw new Error('Invalid cut style');
    let impact;
    if (cutStyle === 'glass') {
        if (glassPattern !== 'impact' && glassPattern !== 'impact-v2' && glassPattern !== 'impact-v3' && glassPattern !== 'voronoi')
            throw new Error('Invalid glass pattern');
        const fracture = glassPattern === 'impact-v3' ? radialImpactFracture(rows * cols, width, height, rng)
            : glassPattern === 'impact-v2' ? refinedImpactFracture(rows * cols, width, height, rng) : glassPattern === 'impact' ? impactFracture(rows * cols, width, height, rng) : null;
        const cells = fracture?.cells ?? voronoiCells(rows, cols, width, height, rng);
        impact = fracture?.impact;
        pieces.forEach((piece, id) => {
            piece.polygon = cells[id];
            const xs = piece.polygon.map(p => p.x), ys = piece.polygon.map(p => p.y);
            piece.center = { x: (Math.min(...xs) + Math.max(...xs)) / 2, y: (Math.min(...ys) + Math.max(...ys)) / 2 };
            piece.neighbors = [];
        });
        for (let i = 0; i < pieces.length; i++)
            for (let j = i + 1; j < pieces.length; j++)
                if (shareEdge(cells[i], cells[j])) {
                    pieces[i].neighbors.push(j);
                    pieces[j].neighbors.push(i);
                }
    }
    const puzzle = { rows, cols, width, height, cellWidth, cellHeight, allowRotation, pieces, groups: [], moves: 0, cutStyle,
        ...(cutStyle === 'glass' ? { glassPattern } : {}), ...(impact ? { impact } : {}) };
    scatter(puzzle, seed ^ 0x7f4a7c15);
    if (cutStyle === 'glass')
        arrangeGroups(puzzle);
    return puzzle;
}
function pieceBounds(puzzle, piece) {
    return piece.polygon ? { minX: Math.min(...piece.polygon.map(p => p.x)), minY: Math.min(...piece.polygon.map(p => p.y)),
        maxX: Math.max(...piece.polygon.map(p => p.x)), maxY: Math.max(...piece.polygon.map(p => p.y)) }
        : { minX: piece.center.x - puzzle.cellWidth / 2, minY: piece.center.y - puzzle.cellHeight / 2,
            maxX: piece.center.x + puzzle.cellWidth / 2, maxY: piece.center.y + puzzle.cellHeight / 2 };
}
function isGroupPlaced(group) { return group.angle === 0 && Math.hypot(group.x, group.y) < 1e-6; }
function scatter(puzzle, seed) {
    const rng = random(seed), ids = puzzle.pieces.map(p => p.id);
    for (let i = ids.length - 1; i > 0; i--) {
        const j = Math.floor(rng() * (i + 1));
        [ids[i], ids[j]] = [ids[j], ids[i]];
    }
    const columns = Math.ceil(Math.sqrt(ids.length * 1.55)), rows = Math.ceil(ids.length / columns);
    const extent = Math.max(puzzle.cellWidth, puzzle.cellHeight);
    const dx = Math.max(140, (puzzle.allowRotation ? extent : puzzle.cellWidth) * 1.6 + 12);
    const dy = Math.max(130, (puzzle.allowRotation ? extent : puzzle.cellHeight) * 1.6 + 12);
    puzzle.groups = ids.map((id, index) => {
        const angle = puzzle.allowRotation ? Math.floor(rng() * 4) : 0, center = rotate(puzzle.pieces[id].center, angle);
        return { id, pieces: [id], angle, order: index,
            x: (index % columns - (columns - 1) / 2) * dx + (rng() - .5) * 12 - center.x,
            y: (Math.floor(index / columns) - (rows - 1) / 2) * dy + (rng() - .5) * 12 - center.y };
    });
    puzzle.moves = 0;
}
/** Pack the current rigid groups from their local bounds, independent of previous positions. */
function arrangeGroups(puzzle, aspect = 1.55) {
    if (puzzle.sphere) {
        arrangeSphere(puzzle);
        return;
    }
    const padding = Math.min(puzzle.cellWidth, puzzle.cellHeight) * .3;
    const gap = Math.max(12, Math.min(puzzle.cellWidth, puzzle.cellHeight) * .14);
    const items = puzzle.groups.filter(group => puzzle.cutStyle !== 'glass' || !isGroupPlaced(group)).map(group => {
        const bounds = { minX: Infinity, minY: Infinity, maxX: -Infinity, maxY: -Infinity };
        for (const id of group.pieces) {
            const b = pieceBounds(puzzle, puzzle.pieces[id]);
            for (const corner of [{ x: b.minX, y: b.minY }, { x: b.maxX, y: b.minY }, { x: b.maxX, y: b.maxY }, { x: b.minX, y: b.maxY }]) {
                const point = rotate(corner, group.angle);
                bounds.minX = Math.min(bounds.minX, point.x - padding);
                bounds.maxX = Math.max(bounds.maxX, point.x + padding);
                bounds.minY = Math.min(bounds.minY, point.y - padding);
                bounds.maxY = Math.max(bounds.maxY, point.y + padding);
            }
        }
        return { group, bounds, width: bounds.maxX - bounds.minX, height: bounds.maxY - bounds.minY, x: 0, y: 0 };
    }).sort((a, b) => b.height - a.height || b.width - a.width || a.group.id - b.group.id);
    if (!items.length)
        return;
    const area = items.reduce((sum, item) => sum + (item.width + gap) * (item.height + gap), 0);
    const targetWidth = Math.max(...items.map(item => item.width), Math.sqrt(area * Math.max(.4, Math.min(2.5, aspect))));
    let x = 0, y = 0, rowHeight = 0, width = 0;
    for (const item of items) {
        if (x > 0 && x + item.width > targetWidth) {
            x = 0;
            y += rowHeight + gap;
            rowHeight = 0;
        }
        item.x = x;
        item.y = y;
        width = Math.max(width, x + item.width);
        rowHeight = Math.max(rowHeight, item.height);
        x += item.width + gap;
    }
    const height = y + rowHeight;
    for (const item of items) {
        item.group.x = item.x - width / 2 - item.bounds.minX;
        item.group.y = item.y - height / 2 - item.bounds.minY;
    }
    if (puzzle.cutStyle === 'glass') {
        // Keep the picture empty at the start: two trays beside the target window.
        // Exact placements survive tidying; connected groups remain rigid.
        const sides = [items.filter((_, i) => i % 2 === 0), items.filter((_, i) => i % 2 === 1)];
        sides.forEach((side, index) => {
            if (!side.length)
                return;
            const trayWidth = Math.max(...side.map(item => item.width), Math.sqrt(side.reduce((sum, item) => sum + (item.width + gap) * (item.height + gap), 0) * .85));
            let left = 0, top = 0, rowHeight = 0, usedWidth = 0;
            for (const item of side) {
                if (left > 0 && left + item.width > trayWidth) {
                    left = 0;
                    top += rowHeight + gap;
                    rowHeight = 0;
                }
                item.x = left;
                item.y = top;
                left += item.width + gap;
                usedWidth = Math.max(usedWidth, left - gap);
                rowHeight = Math.max(rowHeight, item.height);
            }
            const trayHeight = top + rowHeight;
            for (const item of side) {
                item.group.x = item.x + (index === 0 ? -puzzle.width / 2 - gap - usedWidth : puzzle.width / 2 + gap) - item.bounds.minX;
                item.group.y = item.y - trayHeight / 2 - item.bounds.minY;
            }
        });
    }
}

const EFFECTS = ['none', 'aurora', 'liquid', 'prism'];
const MAX_NATIVE_HYA_BYTES = 24 * 1024 * 1024;
function isSavedHya(value) {
    return record$1(value) && typeof value.dataUrl === 'string' && value.dataUrl.length <= 34 * 1024 * 1024
        && /^data:application\/vnd\.haiyue\.animation;base64,[A-Za-z0-9+/]+={0,2}$/.test(value.dataUrl);
}
const record$1 = (v) => typeof v === 'object' && v !== null && !Array.isArray(v);
function isWallpaper(v) {
    return record$1(v) && EFFECTS.includes(v.effect) && typeof v.parallax === 'boolean' && typeof v.particles === 'boolean'
        && typeof v.speed === 'number' && Number.isFinite(v.speed) && v.speed >= .1 && v.speed <= 3
        && typeof v.intensity === 'number' && Number.isFinite(v.intensity) && v.intensity >= 0 && v.intensity <= 1;
}
function isSavedVideo(v) {
    return record$1(v) && typeof v.dataUrl === 'string' && v.dataUrl.length <= 46 * 1024 * 1024
        && /^data:video\/(mp4|webm|ogg);base64,[A-Za-z0-9+/]+={0,2}$/.test(v.dataUrl);
}

const SKINS = ['wood', 'crystal', 'cosmos'];
const mediaMessages = {
    'zh-CN': { media: '素材与特效', interact: '互动', exitInteract: '拼图', setup: '新游戏', start: '开始游戏', back: '返回', cutting: '拼图模式', sphere: '球面拼图', sphereSource: '球面素材', currentMedia: '当前素材', jovian: '木星风暴', pieceCount: '球面片数', guidance: '定位辅助', guided: '提示目标位置', manual: '自行寻找', sphereHint: '拖动球体查看背面，将拼块放入对应位置', sphereHelp: '拖动球体旋转，拖动拼块归位', classic: '经典切割', glass: '玻璃碎片', effectLabel: '画面特效', none: '原始画面', aurora: '极光', liquid: '流光', prism: '棱镜', parallax: '鼠标视差', particles: '粒子跟随', speedLabel: '速度', slow: '慢速', normalSpeed: '标准', fast: '快速', intensityLabel: '强度', soft: '柔和', normalEffect: '标准', strong: '强烈', motionPause: '暂停特效', motionPlay: '播放特效', export: '导出 HYA', exported: '已导出 HYA，可重新导入继续', exportFailed: 'HYA 导出失败，请检查素材大小', invalidMedia: '素材无法读取，请检查格式和大小' },
    'en-US': { media: 'Media & effects', interact: 'Play', exitInteract: 'Back', setup: 'New game', start: 'Start', back: 'Back', cutting: 'Puzzle type', sphere: 'Globe', sphereSource: 'Surface', currentMedia: 'Current media', jovian: 'Jovian Tempest', pieceCount: 'Pieces', guidance: 'Hints', guided: 'Show target', manual: 'No hints', sphereHint: 'Turn the globe and fit each curved piece.', sphereHelp: 'Drag to spin the globe or place a piece', classic: 'Classic cuts', glass: 'Glass shards', effectLabel: 'Effect', none: 'Original', aurora: 'Aurora', liquid: 'Liquid light', prism: 'Prism', parallax: 'Parallax', particles: 'Particles', speedLabel: 'Speed', slow: 'Slow', normalSpeed: 'Normal', fast: 'Fast', intensityLabel: 'Intensity', soft: 'Soft', normalEffect: 'Normal', strong: 'Strong', motionPause: 'Pause effects', motionPlay: 'Play effects', export: 'Export HYA', exported: 'HYA exported. Import it to continue.', exportFailed: 'HYA export failed. Check media size.', invalidMedia: 'Cannot read media. Check format and size.' },
    'ja-JP': { media: '素材とエフェクト', interact: '操作', exitInteract: '戻る', setup: '新しいゲーム', start: '開始', back: '戻る', cutting: 'パズルの種類', sphere: '球面パズル', sphereSource: '球面の素材', currentMedia: '現在の素材', jovian: '木星の嵐', pieceCount: 'ピース数', guidance: '位置ガイド', guided: '位置を表示', manual: 'ヒントなし', sphereHint: '球を回し、ピースを正しい位置に置きます', sphereHelp: '球をドラッグして回転、ピースを置きます', classic: 'クラシック', glass: 'ガラスの破片', effectLabel: 'エフェクト', none: '元の画像', aurora: 'オーロラ', liquid: '光の流れ', prism: 'プリズム', parallax: '視差', particles: '粒子', speedLabel: '速度', slow: '低速', normalSpeed: '標準', fast: '高速', intensityLabel: '強さ', soft: '弱め', normalEffect: '標準', strong: '強め', motionPause: '一時停止', motionPlay: '再生', export: 'HYA を保存', exported: 'HYA を保存しました。読み込んで再開できます。', exportFailed: 'HYA を保存できません。素材サイズを確認してください。', invalidMedia: '素材を読み込めません。形式とサイズを確認してください。' },
};
const messages = {
    'zh-CN': { ...mediaMessages['zh-CN'], title: '星拼图', pieces: '片', menu: '游戏菜单', settings: '设置', continue: '继续游戏', restart: '新游戏', dimensions: '行列设置', rows: '行', cols: '列', mode: '拼块方向', fixed: '固定方向', rotate: '自由旋转', upload: '导入素材', language: '语言', skin: '皮肤', wood: '经典木质', crystal: '水晶琉璃', cosmos: '宇宙星空', close: '关闭', left: '左转', right: '右转', scatter: '整理', preview: '原图', fit: '适应', newHint: '确认开始后将替换当前拼局', loading: '正在准备拼图…', invalidImage: '图片无法读取，请选择有效图片', sizeLimit: '请选择小于 25 MB 的图片', saveConflict: '其他页面已更新进度，请刷新后继续', saveFailed: '自动保存失败，仍可继续游戏', complete: '拼图完成！', progress: '完成进度' },
    'en-US': { ...mediaMessages['en-US'], title: 'Star Jigsaw', pieces: 'pieces', menu: 'Game menu', settings: 'Settings', continue: 'Continue', restart: 'New game', dimensions: 'Grid size', rows: 'Rows', cols: 'Cols', mode: 'Orientation', fixed: 'Fixed orientation', rotate: 'Free rotation', upload: 'Import media', language: 'Language', skin: 'Theme', wood: 'Classic wood', crystal: 'Crystal glass', cosmos: 'Deep space', close: 'Close', left: 'Rotate left', right: 'Rotate right', scatter: 'Arrange', preview: 'Image', fit: 'Fit', newHint: 'Starting a game replaces this puzzle', loading: 'Preparing puzzle…', invalidImage: 'Cannot read image. Choose another image.', sizeLimit: 'Choose an image smaller than 25 MB', saveConflict: 'Save changed in another tab. Reload to resume.', saveFailed: 'Autosave failed. You can keep playing.', complete: 'Puzzle complete!', progress: 'Progress' },
    'ja-JP': { ...mediaMessages['ja-JP'], title: '星のパズル', pieces: 'ピース', menu: 'ゲームメニュー', settings: '設定', continue: 'ゲームを続ける', restart: '新しいゲーム', dimensions: '行と列の設定', rows: '行', cols: '列', mode: 'ピースの向き', fixed: '向きを固定', rotate: '自由に回転', upload: '素材を読み込む', language: '言語', skin: 'スキン', wood: 'クラシックな木目', crystal: 'クリスタルガラス', cosmos: '宇宙の星空', close: '閉じる', left: '左回転', right: '右回転', scatter: '整列', preview: '画像', fit: '全体', newHint: '開始すると現在のパズルを置き換えます', loading: 'パズルを準備中…', invalidImage: '画像を読み込めません。別の画像を選んでください。', sizeLimit: '25 MB 未満の画像を選んでください', saveConflict: '別ページで更新されました。再読み込みしてください', saveFailed: '自動保存に失敗しました。ゲームは続けられます。', complete: 'パズル完成！', progress: '完成度' },
};
Object.values(messages).flatMap(dictionary => Object.values(dictionary)).join('') + '简体中文日本語English↶↷−＋×☰⚙%·…';

function isJigsawPreferences(value) {
    if (typeof value !== 'object' || value === null)
        return false;
    const data = value;
    return [data.rows, data.cols].every(n => typeof n === 'number' && Number.isInteger(n) && n >= 1 && n <= 12)
        && typeof data.allowRotation === 'boolean'
        && (data.language === undefined || (typeof data.language === 'string' && ['zh-CN', 'en-US', 'ja-JP'].includes(data.language)))
        && (data.skin === undefined || (typeof data.skin === 'string' && SKINS.some(skin => skin === data.skin)));
}

const record = (value) => typeof value === 'object' && value !== null && !Array.isArray(value);
const integer = (value) => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;
// Only the latest game's immutable adjacency is retained. Piece positions and groups never enter this cache.
let topology;
function glassNeighbors(rows, cols, width, height, seed, pattern) {
    const key = [rows, cols, width, height, seed, pattern].join('/');
    if (topology?.key !== key) {
        const puzzle = createPuzzle(rows, cols, width / height, false, seed, 'glass', pattern);
        topology = { key, neighbors: puzzle.pieces.map(piece => piece.neighbors) };
    }
    return topology.neighbors;
}
/** Reject incomplete partitions and disconnected groups before rebuilding any rendering resources. */
function isJigsawSaveData(value) {
    return isJigsawData(value);
}
function isJigsawData(value, embedded) {
    if (!record(value) || !isJigsawPreferences(value))
        return false;
    const { rows, cols, allowRotation } = value;
    const data = value;
    if (!integer(data.seed) || data.seed > 0xffffffff || !integer(data.moves) || !record(data.image))
        return false;
    const image = data.image;
    if (![image.width, image.height].every(n => integer(n) && n >= 1 && n <= 1400))
        return false;
    if (typeof image.dataUrl !== 'string' || !image.dataUrl.startsWith('data:image/png;base64,') || image.dataUrl.length <= 22 || image.dataUrl.length > 12 * 1024 * 1024
        )
        return false;
    let count = rows * cols;
    if (data.cutStyle === 'sphere') {
        const s = data.sphere;
        if (allowRotation || !record(s) || (s.count !== 32 && s.count !== 42 && s.count !== 92) || typeof s.guided !== 'boolean'
            || typeof s.yaw !== 'number' || !Number.isFinite(s.yaw) || Math.abs(s.yaw) > 2 * Math.PI
            || typeof s.pitch !== 'number' || !Number.isFinite(s.pitch) || Math.abs(s.pitch) > Math.PI / 2)
            return false;
        count = s.count;
    }
    else if (data.sphere !== undefined || (data.cutStyle !== undefined && data.cutStyle !== 'classic' && data.cutStyle !== 'glass'))
        return false;
    if (data.glassPattern !== undefined && (data.cutStyle !== 'glass' || (data.glassPattern !== 'impact' && data.glassPattern !== 'impact-v2' && data.glassPattern !== 'impact-v3' && data.glassPattern !== 'voronoi')))
        return false;
    if (data.wallpaper !== undefined && !isWallpaper(data.wallpaper))
        return false;
    if (data.video !== undefined && !isSavedVideo(data.video))
        return false;
    if (data.animation !== undefined && (!isSavedHya(data.animation) || data.video !== undefined))
        return false;
    if (!Array.isArray(data.groups) || !data.groups.length || data.groups.length > count)
        return false;
    if (data.cutStyle === 'sphere' && data.groups.length !== count)
        return false;
    if (data.glassFused !== undefined && (typeof data.glassFused !== 'boolean' || data.cutStyle !== 'glass' || (data.glassFused && data.groups.length !== 1)))
        return false;
    const seen = new Set(), orders = new Set();
    for (const group of data.groups) {
        if (!record(group) || !integer(group.id) || !integer(group.order) || orders.has(group.order)
            || !integer(group.angle) || group.angle > 3 || (!allowRotation && group.angle !== 0)
            || ![group.x, group.y].every(n => typeof n === 'number' && Number.isFinite(n) && Math.abs(n) <= 1e7)
            || !Array.isArray(group.pieces) || !group.pieces.length || group.pieces.length > count || !group.pieces.includes(group.id))
            return false;
        orders.add(group.order);
        for (const id of group.pieces) {
            if (!integer(id) || id >= count || seen.has(id))
                return false;
            seen.add(id);
        }
    }
    if (seen.size !== count)
        return false;
    if (data.cutStyle === 'sphere')
        return validTraySlots(data.sphere.count, data.groups);
    if (data.groups.length === count)
        return true;
    const neighbors = data.cutStyle === 'glass'
        ? glassNeighbors(rows, cols, image.width, image.height, data.seed, data.glassPattern ?? 'voronoi') : null;
    for (const group of data.groups) {
        if (group.pieces.length === 1)
            continue;
        const members = new Set(group.pieces);
        const queue = [group.id];
        members.delete(group.id);
        for (const id of queue)
            for (const next of members) {
                if (neighbors ? !neighbors[id].includes(next) : Math.abs(Math.floor(id / cols) - Math.floor(next / cols)) + Math.abs(id % cols - next % cols) !== 1)
                    continue;
                queue.push(next);
                members.delete(next);
            }
        if (members.size)
            return false;
    }
    return true;
}

// Read only header ranges. JPEG can have several large metadata segments before its frame.
function imageSize(uri) {
    const start = uri.indexOf(',') + 1;
    const read = (offset, length) => {
        const first = start + Math.floor(offset / 3) * 4;
        const last = start + Math.ceil((offset + length) / 3) * 4;
        return atob(uri.slice(first, last)).slice(offset % 3, offset % 3 + length);
    };
    const header = read(0, 30);
    const byte = (i) => header.charCodeAt(i);
    const le24 = (i) => byte(i) + byte(i + 1) * 256 + byte(i + 2) * 65536;
    const be32 = (i) => byte(i) * 16777216 + byte(i + 1) * 65536 + byte(i + 2) * 256 + byte(i + 3);
    if (uri.startsWith('data:image/png;') && header.startsWith('\x89PNG\r\n\x1a\n') && header.slice(12, 16) === 'IHDR')
        return [be32(16), be32(20)];
    if (uri.startsWith('data:image/webp;') && header.startsWith('RIFF') && header.slice(8, 12) === 'WEBP') {
        switch (header.slice(12, 16)) {
            case 'VP8X': return [le24(24) + 1, le24(27) + 1];
            case 'VP8L':
                if (byte(20) === 0x2f && header.length >= 25)
                    return [1 + (le24(21) & 0x3fff), 1 + ((le24(22) >> 6) & 0x3fff)];
                break;
            case 'VP8 ': if (header.slice(23, 26) === '\x9d\x01\x2a' && header.length >= 30)
                return [byte(26) + (byte(27) & 63) * 256, byte(28) + (byte(29) & 63) * 256];
        }
    }
    if (uri.startsWith('data:image/jpeg;') && header.startsWith('\xff\xd8')) {
        let offset = 2;
        for (let n = 0; n < 4096; n++) {
            const segment = read(offset, 9);
            if (segment.charCodeAt(0) !== 255)
                break;
            const marker = segment.charCodeAt(1);
            if (marker === 255) {
                offset++;
                continue;
            }
            const word = (i) => segment.charCodeAt(i) * 256 + segment.charCodeAt(i + 1);
            const length = word(2);
            if (!(length >= 2) || marker === 0xda || marker === 0xd9)
                break;
            if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker) && length >= 8)
                return [word(7), word(5)];
            offset += 2 + length;
        }
    }
    throw new Error('HYA 着色器图片头无效');
}
/** Worker preflight. GPU upload independently checks the browser's decoded dimensions. */
function checkShaderImages(shader, resources, budget) {
    const ids = new Set(boundTextures(shader).map(texture => texture.resources[0]));
    for (const resource of resources) {
        if (!ids.has(resource.id))
            continue;
        const [width, height] = imageSize(resource.uri);
        budget -= width * height * 4;
        if (!(width > 0 && height > 0 && width <= 4096 && height <= 4096 && budget >= 0))
            throw new Error('HYA 着色器图片超出拼图渲染预算');
    }
}

// One RGBA8 channel. The first rows change during play. Everything below is immutable.
const MAP_SIZE = 512, STATE_ROWS = 16, MAX_PIECES = 144;
const MAP_ROW = STATE_ROWS + MAX_PIECES, INPUT_HEIGHT = MAP_ROW + MAP_SIZE;

/** The puzzle host reserves separate color storage for its atlas. These bounds cover the native canvas. */
const HYA_INTERMEDIATE_BYTE_LIMIT = 256 * 1024 * 1024;
const HYA_BLUR_SAMPLE_LIMIT = 128 * 1024 * 1024;
// Share a fixed pixel budget across full-screen passes. Keep the scale stable for
// the lifetime of the feedback targets, including when resizing or opening preview.
const SHADER_PIXELS_PER_FRAME = 1280 * 640 * 5;
function shaderPlaybackLimit(shader, deviceLimit) {
    const [width, height] = shader.size;
    const pixels = width * height * shader.passes.length;
    if (shader.passes.length === 1 || pixels <= SHADER_PIXELS_PER_FRAME)
        return deviceLimit;
    return Math.min(deviceLimit, Math.floor(Math.max(width, height) * Math.sqrt(SHADER_PIXELS_PER_FRAME / pixels)));
}
/** A conservative host promise: node effects and composites can carry their own independent tracks. */
function hasStaticHyaContent(document) {
    return document.tracks.length === 0
        && Object.keys(document.extensions).every(id => id === F)
        && document.nodes.every(node => !node.effects?.length && !node.composite && !Object.keys(node.extensions ?? {}).length
            && (node.start ?? 0) === 0 && (node.duration ?? document.duration) >= document.duration
            && (node.components ?? []).every(c => c.type === 'particle2d' || c.type === 'audio' || c.type === 'sprite2d' && !c.uvRectTrack));
}
/** Estimate persistent/ping-pong targets and blur taps before the host creates even its first RTT. */
function planHyaRendering(document, maxDimension = 4096) {
    if (!Number.isFinite(maxDimension) || maxDimension < 1)
        throw new Error('HYA 设备纹理尺寸无效');
    const ratio = Math.min(1, Math.min(4096, maxDimension) / Math.max(document.canvas.width, document.canvas.height));
    const width = Math.max(1, Math.round(document.canvas.width * ratio)), height = Math.max(1, Math.round(document.canvas.height * ratio));
    const frameBytes = width * height * 4, staticContent = hasStaticHyaContent(document);
    let intermediateBytes = frameBytes * 2, blurSamples = 0; // color plus lazily prepared depth
    const shader = puzzleShader(document);
    if (shader)
        intermediateBytes += (shader.passes.length - 1 + feedbackBuffers(shader).size) * width * height * 8; // rgba16float
    if (shader?.passes.some(usesJigsawInput))
        intermediateBytes += MAP_SIZE * INPUT_HEIGHT * 4;
    const extension = document.extensions[F];
    if (extension) {
        const effects = _(extension);
        for (const [stage, list] of [['content', effects.content], ['composition', effects.composition]]) {
            if (!list.length)
                continue;
            intermediateBytes += frameBytes; // one shared source snapshot per stage
            const firstMoving = list.findIndex(e => e.kind === 'displacement' && [...e.flow1, ...e.flow2].some(n => n !== 0));
            if (stage === 'content' && staticContent && (firstMoving < 0 || firstMoving > 0))
                intermediateBytes += frameBytes;
            for (const effect of list) {
                intermediateBytes += 4; // pass fallback texel
                if (effect.kind === 'displacement')
                    continue;
                const factor = effect.downsample ?? 4, pixels = Math.ceil(width / factor) * Math.ceil(height / factor);
                intermediateBytes += pixels * 4 * 3; // reduced, blurred, Gaussian horizontal scratch
                blurSamples += pixels * 2 * (2 * Math.ceil(effect.radius) + 1);
            }
        }
    }
    // Node effects share a reusable pair, while mask sources may need simultaneously live full-canvas slots.
    let hasNodeEffects = false;
    const maskSources = new Set();
    const byId = new Map(document.nodes.map(node => [node.id, node]));
    for (const node of document.nodes) {
        let owner = node;
        while (owner && !owner.effects?.length)
            owner = owner.parent ? byId.get(owner.parent) : undefined;
        const visuals = (node.components ?? []).filter(c => c.type === 'sprite2d' || c.type === 'shape2d' || c.type === 'path2d').length;
        if (owner?.effects?.length && visuals)
            hasNodeEffects = true;
        for (const effect of owner?.effects ?? [])
            if (effect.kind === 'blur' || effect.kind === 'drop-shadow')
                blurSamples += width * height * 81 * visuals;
        for (const layer of node.composite ? 'layers' in node.composite ? node.composite.layers : [node.composite] : [])
            maskSources.add(layer.source);
    }
    if (hasNodeEffects)
        intermediateBytes += frameBytes * 2;
    intermediateBytes += frameBytes * maskSources.size;
    const plan = { width, height, intermediateBytes, blurSamples, staticContent };
    if (intermediateBytes > HYA_INTERMEDIATE_BYTE_LIMIT || blurSamples > HYA_BLUR_SAMPLE_LIMIT)
        throw new Error(`HYA 效果超出拼图渲染预算（中间纹理 ${intermediateBytes}/${HYA_INTERMEDIATE_BYTE_LIMIT} 字节，模糊采样 ${blurSamples}/${HYA_BLUR_SAMPLE_LIMIT}）`);
    return plan;
}

const HYA_IMPORT_PROTOCOL = 1;
const MAX_HYA_IMPORT_BYTES = 60 * 1024 * 1024;
const HYA_DOCUMENT_LIMITS = { maxNodes: 256, maxComponents: 512, maxResources: 32 };
/** Reuse owned buffers. Copy only subviews (including pooled Node buffers) and shared storage. */
function hyaBuffer(bytes) {
    if (bytes.buffer instanceof ArrayBuffer && bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength)
        return bytes.buffer;
    return new Uint8Array(bytes).buffer;
}

const supportedExtensions = new Set([F, M, SHADER_EFFECT]);
/** Embedded native HYA with explicitly supported runtime capabilities. */
function parseHyaWallpaper(bytes) {
    if (bytes.byteLength > MAX_NATIVE_HYA_BYTES)
        throw new Error('HYA 动画素材超过 24 MB');
    const animation = decodeWallpaper(hyaBuffer(bytes), buffer => a(buffer, {
        extensions: shaderRegistry(), maxInputBytes: MAX_NATIVE_HYA_BYTES, maxMetadataBytes: MAX_NATIVE_HYA_BYTES, ...HYA_DOCUMENT_LIMITS
    }));
    return validateHyaWallpaper(animation);
}
/** The binary parser owns the format; this host admission can reuse its validated result. */
function validateHyaWallpaper(animation) {
    const { maxNodes, maxResources, maxComponents } = HYA_DOCUMENT_LIMITS;
    if (animation.nodes.length > maxNodes || animation.resources.length > maxResources || animation.nodes.reduce((n, node) => n + (node.components?.length ?? 0), 0) > maxComponents)
        throw new Error('HYA 超出拼图文档预算');
    if (animation.extensionsRequired.some(id => !supportedExtensions.has(id)) || animation.canvas.width > 8192 || animation.canvas.height > 8192 || animation.canvas.width * animation.canvas.height > 24 * 1024 * 1024)
        throw new Error('不支持的 HYA 动画类型或画布尺寸');
    const shader = puzzleShader(animation);
    let particles = 0;
    for (const node of animation.nodes)
        for (const component of node.components ?? []) {
            if (!['shape2d', 'path2d', 'sprite2d', 'particle2d', 'audio', SHADER_EFFECT].includes(component.type))
                throw new Error('HYA 素材包含暂不支持的组件：' + component.type);
            if (component.type === 'particle2d')
                particles += Number(component.maxParticles);
        }
    if (particles > 2048)
        throw new Error('HYA 粒子数量超过 2048');
    for (const resource of animation.resources) {
        if (shader && isShaderProject(resource))
            continue;
        if (resource.type === 'image' && /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(resource.uri))
            continue;
        if (resource.type === 'audio' && /^data:audio\/(mpeg|mp3|ogg|wav|webm);base64,[A-Za-z0-9+/]+={0,2}$/.test(resource.uri))
            continue;
        throw new Error('HYA 素材必须使用内嵌图片或音频');
    }
    const plan = planHyaRendering(animation);
    if (shader) {
        const limit = shaderPlaybackLimit(shader, 4096);
        const playback = limit < Math.max(plan.width, plan.height) ? planHyaRendering(animation, limit) : plan;
        checkShaderImages(shader, animation.resources, HYA_INTERMEDIATE_BYTE_LIMIT - playback.intermediateBytes);
    }
    return animation;
}
/** Worker-side serialization after the caller has already parsed and admitted these exact bytes. */
function encodeSavedHya(bytes) {
    if (bytes.byteLength > MAX_NATIVE_HYA_BYTES)
        throw new Error('HYA 动画素材超过 24 MB');
    return { dataUrl: h(bytes, 'application/vnd.haiyue.animation') };
}
function readHyaWallpaper(data) {
    const decoded = $(data.dataUrl, MAX_NATIVE_HYA_BYTES);
    if (decoded.mediaType !== 'application/vnd.haiyue.animation')
        throw new Error('HYA 素材媒体类型无效');
    return parseHyaWallpaper(decoded.bytes);
}

const JIGSAW_HYA_EXTENSION = 'org.haiyue.jigsaw-wallpaper@1';
const MAX_HYA_BYTES = MAX_HYA_IMPORT_BYTES;
const extensions = shaderRegistry();
extensions.register({ id: JIGSAW_HYA_EXTENSION, validateDocument(data, context) { if (!isJigsawSaveData(data))
        context.fail('拼图 HYA 内容无效'); } });
const options = { ...HYA_DOCUMENT_LIMITS, maxInputBytes: MAX_HYA_BYTES, maxMetadataBytes: MAX_HYA_BYTES, extensions };
function encodeJigsawHya(data) {
    return new Uint8Array(St({ format: r, version: n, name: '星拼图动态壁纸',
        canvas: { width: data.image.width, height: data.image.height, coordinateSystem: 'screen-y-down' }, duration: 60, frameRate: 30, endBehavior: 'loop',
        nodes: [{ id: 'wallpaper' }], extensionsUsed: [JIGSAW_HYA_EXTENSION], extensionsRequired: [JIGSAW_HYA_EXTENSION],
        extensions: { [JIGSAW_HYA_EXTENSION]: data } }, options));
}
function readPuzzleSave(document) {
    if (!document.extensionsRequired.includes(JIGSAW_HYA_EXTENSION))
        throw new Error('请选择星拼图导出的 HYA 文件');
    const data = document.extensions[JIGSAW_HYA_EXTENSION];
    if (!isJigsawSaveData(data))
        throw new Error('拼图 HYA 内容无效');
    return data;
}
function decodePuzzleHya(bytes) {
    if (bytes.byteLength > MAX_HYA_BYTES)
        throw new Error('HYA 文件超过 60 MB');
    const document = decodeWallpaper(hyaBuffer(bytes), buffer => Rt(buffer, options));
    if (document.extensionsRequired?.includes(JIGSAW_HYA_EXTENSION))
        return { kind: 'puzzle', saved: readPuzzleSave(document) };
    validateHyaWallpaper(document);
    return { kind: 'animation', animation: encodeSavedHya(bytes), document };
}

/** Pure worker task; the browser host never calls this as a synchronous fallback. */
function runHyaImportTask(input) {
    const request = input;
    if (!request || request.version !== HYA_IMPORT_PROTOCOL || !Number.isSafeInteger(request.id) || Number(request.id) < 1
        || !['import', 'restore', 'export'].includes(String(request.operation)))
        throw new Error('HYA worker 协议无效');
    const base = { version: HYA_IMPORT_PROTOCOL, id: request.id, operation: request.operation };
    try {
        if (request.operation === 'import') {
            if (!(request.bytes instanceof ArrayBuffer) || request.bytes.byteLength > MAX_HYA_BYTES)
                throw new Error('HYA 文件超过 60 MB 或输入无效');
            const decoded = decodePuzzleHya(new Uint8Array(request.bytes));
            return { ...base, ok: true, result: decoded.kind === 'puzzle' && decoded.saved.animation
                    ? { ...decoded, document: readHyaWallpaper(decoded.saved.animation) } : decoded };
        }
        if (request.operation === 'restore') {
            if (!isSavedHya(request.animation))
                throw new Error('HYA 素材存档无效');
            return { ...base, ok: true, result: { kind: 'restored', document: readHyaWallpaper(request.animation) } };
        }
        if (request.operation !== 'export' || !isJigsawSaveData(request.saved))
            throw new Error('拼图 HYA 内容无效');
        const bytes = encodeJigsawHya(request.saved);
        return { ...base, ok: true, result: { kind: 'exported', bytes: bytes.buffer } };
    }
    catch (error) {
        return { ...base, ok: false, error: (error instanceof Error ? error.message : String(error)).slice(0, 400) };
    }
}
function hyaImportTransfers(response) {
    if (!response.ok)
        return [];
    const result = response.result;
    if (result.kind === 'exported')
        return [result.bytes];
    const document = result.document;
    // All parsed track views share this canonical backing buffer. Transfer it once with its owner.
    return document?.backingBuffer ? [document.backingBuffer] : [];
}

const scope = globalThis;
scope.onmessage = event => {
    // An invalid envelope terminates the worker with onerror; it never enters the expensive parser.
    const response = runHyaImportTask(event.data);
    scope.postMessage(response, hyaImportTransfers(response));
};
//# sourceMappingURL=hya-import.worker.js.map
