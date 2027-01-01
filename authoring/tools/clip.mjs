import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import assert from "node:assert/strict";

// Resolve only the public package entry from a chosen authoring workspace.
const base = resolve(process.argv[2] ?? ".", "package.json");
const require = createRequire(base);
const { parseAnimation, encodeAnimationBinary } =
  await import(pathToFileURL(require.resolve("@haiyue/animation-spec")).href);
export function clip(name, duration, endBehavior, steps, movement, id="whale", uri="atlas.png", stride=512, output="assets") {
  const image=readFileSync(existsSync(resolve(output,uri))?resolve(output,uri):"assets/"+uri);
  assert.equal(image.readUInt32BE(16),1536);
  assert.equal(image.readUInt32BE(20),1024);
  const uvRectTrack = {
    times: steps.map(([time]) => time),
    values: steps.flatMap(([,i]) => [i%3 * stride / 1536, Math.floor(i/3)/2, 1/3, 1/2]),
    valueSize: 4, interpolation: "step"
  };
  const source = {
    format:"haiyue-animation", version:"1.0", name,
    canvas:{ width:512, height:512, coordinateSystem:"screen-y-down" },
    duration, frameRate:24, endBehavior,
    resources:[{ id, type:"image", uri, width:1536, height:1024, mimeType:"image/png", colorSpace:"srgb" }],
    nodes:[{ id:"body",transform:{position:[256,256]},
      components:[{type:"sprite2d",resource:id,size:[512,512],uvRectTrack}] }],
    tracks:[{node:"body",property:"position",interpolation:"linear",
      times:movement.map(([t])=>t),values:movement.flatMap(([,y])=>[256,256+y])}]
  };
  const bytes=encodeAnimationBinary(parseAnimation(source));
  const parsed=parseAnimation(bytes);
  assert.equal(parsed.nodes[0].components[0].uvRectTrack.times.length,steps.length);
  const target=output+'/'+name+'.hya';
  if (process.argv.includes('--check')) assert.deepEqual(readFileSync(target),Buffer.from(bytes));
  else writeFileSync(target,new Uint8Array(bytes));
  console.log(target, bytes.byteLength, parsed.duration, parsed.endBehavior);
}

