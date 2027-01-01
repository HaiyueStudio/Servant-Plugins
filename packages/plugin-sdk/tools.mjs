// Local controller for a pinned Servant toolbox. The owner supplies the trust
// anchor and the explicit tool subset. No model output is interpreted as code.
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {createReadStream, lstatSync} from 'node:fs';
import {basename, isAbsolute} from 'node:path';
import {setTimeout as wait} from 'node:timers/promises';
import {createInterface} from 'node:readline';

export class ToolError extends Error {
  constructor(code, message, progress) {
    super(message);
    this.name = 'ToolError';
    this.code = code;
    if (progress !== undefined) this.progress = Object.freeze({...progress});
  }
}

async function verify(executable, digest) {
  if (!isAbsolute(executable) || basename(executable).toLowerCase() !== 'servant-tools.exe'
      || typeof digest !== 'string' || !/^[0-9a-f]{64}$/i.test(digest)) {
    throw new ToolError('integrity', '需要完整的工具箱程序路径和可信的 SHA-256');
  }
  const stat = lstatSync(executable);
  if (!stat.isFile() || stat.size > 64 * 1024 * 1024) {
    throw new ToolError('integrity', '无效的工具箱程序');
  }
  const hash = createHash('sha256');
  for await (const part of createReadStream(executable)) hash.update(part);
  if (hash.digest('hex') !== digest.toLowerCase()) {
    throw new ToolError('integrity', '工具箱程序与预期版本不符');
  }
}

export async function withToolbox({executable, sha256, scope, allow}, run) {
  if (typeof run !== 'function' || !Array.isArray(allow) || !allow.length ||
      allow.some(id => typeof id !== 'string') || typeof scope !== 'string' || !scope.trim()) {
    throw new ToolError('invalid_grant', '请指定档案、工具范围和处理函数');
  }
  const grant = [...allow];
  await verify(executable, sha256);
  const proc = spawn(executable, ['--tool-api'], {windowsHide:true, stdio:['pipe','pipe','ignore']});
  const lines = createInterface({input:proc.stdout, crlfDelay:Infinity});
  const replies = lines[Symbol.asyncIterator]();
  let failure;
  const disconnected = () => {failure = new ToolError('disconnected','工具箱连接已关闭');};
  const exit = new Promise(resolve => proc.once('close',resolve));
  proc.once('error',disconnected);
  proc.stdin.on('error',disconnected);
  proc.stdout.on('error',disconnected);
  let closed = false;
  let busy = false;
  const request = async packet => {
    if (failure) throw failure;
    if (closed) throw new ToolError('closed','连接已释放');
    const line = JSON.stringify({v:1, ...packet}) + '\n';
    if (Buffer.byteLength(line) > 65536) throw new ToolError('size','请求超过单行大小限制');
    const timer = setTimeout(() => {
      failure = new ToolError('timeout','等待工具箱响应超时，请检查实际操作结果');
      proc.kill();
    }, 8000);
    try {
      proc.stdin.write(line);
      const reply = await replies.next();
      if (failure) throw failure;
      if (reply.done || Buffer.byteLength(reply.value) > 256 * 1024) {
        throw new ToolError('protocol','工具箱未返回有效结果');
      }
      const out = JSON.parse(reply.value);
      if (out.v !== 1 || typeof out.ok !== 'boolean') throw new ToolError('protocol','版本或返回格式有误');
      if (!out.ok) throw new ToolError(out.error.code, out.error.message, out.error.progress);
      return out;
    } finally {
      clearTimeout(timer);
    }
  };
  try {
    await request({op:'open',scope,allow:grant});
    const {tools} = await request({op:'list'});
    const registry = new Map(tools.map(tool => [tool.id, tool]));
    if (registry.size !== grant.length || grant.some(id => !registry.has(id))) {
      throw new ToolError('protocol','会话开放的工具与请求不一致');
    }
    async function call(tool, input, {signal} = {}) {
      if (closed) throw new ToolError('closed','连接已释放');
      if (busy) throw new ToolError('busy','请等待当前任务完成');
      const info = registry.get(tool);
      if (!info) throw new ToolError('forbidden','未开放该工具');
      signal?.throwIfAborted();
      busy = true;
      try {
        const {job} = await request({op:'call',tool,input});
        const deadline = performance.now() + info.timeoutMs + 4000;
        let stopping = false;
        for (;;) {
          if (performance.now() > deadline) {
            closed = true;
            throw new ToolError('timeout','任务已超时，请检查实际操作结果');
          }
          const cancel = signal?.aborted && !stopping && info.cancel !== 'none';
          const out = await request({op:cancel?'cancel':'poll',job});
          if (out.job !== job) throw new ToolError('protocol','任务编号不匹配');
          if (out.state === 'finished') {
            if (out.tool !== tool) throw new ToolError('protocol','工具不匹配');
            return {message:out.message, data:out.data};
          }
          stopping ||= cancel;
          await wait(30);
        }
      } finally {
        busy = false;
      }
    }
    return await run({tools:structuredClone(tools), call});
  } finally {
    closed = true;
    proc.stdin.end();
    const kill = setTimeout(() => proc.kill(), 9000);
    try {await exit;} finally {clearTimeout(kill); lines.close();}
  }
}
