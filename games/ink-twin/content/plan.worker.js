function policyBytes() { return globalThis.petPolicyBytes; }
function compilePolicy(code, bytes = policyBytes()) {
    const rust = /^R[a-f0-9]{64}$/.test(code);
    if (!rust && !/^[0-3]{7}(K[0-7]{4}[123])?$/.test(code))
        return undefined;
    const plugin = bytes ? new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.from(bytes))).exports
        : globalThis.petCompile?.(code);
    if (plugin) {
        const choose = plugin.choose;
        if (typeof choose !== 'function')
            throw Error('Missing policy export');
        return f => choose(+f[0] + 2 * +f[1] + 4 * +f[2] + 8 * +f[3]);
    }
    if (rust)
        return undefined;
    const ops = Array.from(code, Number);
    return features => {
        const child = features[ops[0]] ? 1 : 2;
        const fallback = child * 2 + (features[ops[child]] ? 1 : 2);
        if (code.length === 7)
            return ops[fallback];
        const view = +features[1] + 2 * +features[2] + 4 * +features[3];
        let best = Infinity, action = 0;
        for (let i = 0; i < 4; i++) {
            const delta = view ^ ops[8 + i];
            const distance = (delta & 1) + ((delta >> 1) & 1) + (delta >> 2)
                + ((i < 2) === features[0] ? 0 : ops[12]);
            const score = distance * 2 + Number(i + 3 !== fallback);
            if (score < best) {
                best = score;
                action = ops[i + 3];
            }
        }
        return action;
    };
}

/** Bounded joint search, with the player's existing path fixed. Operates only on visible information. */
function planInk(board, style, policy, limit = 45000, strict = false) {
    const { size, clues, paths } = board, n = size * size;
    const routes = [[...paths.black], [...paths.white]];
    const order = [clues.black.map(c => c.cell), clues.white.map(c => c.cell)];
    const distance = (a, b) => Math.abs(a % size - b % size) + Math.abs(Math.floor(a / size) - Math.floor(b / size));
    const edges = Array.from({ length: n }, (_, c) => [c - size, c + 1, c + size, c - 1].filter(x => x >= 0 && x < n && distance(x, c) === 1));
    const used = new Uint8Array(n), marked = new Uint8Array(n);
    for (const path of routes)
        for (const c of path)
            used[c] = 1;
    for (const seq of order)
        for (const c of seq)
            marked[c] = 1;
    const index = order.map((seq, i) => seq.filter(c => routes[i].includes(c)).length);
    const goals = order.map(seq => seq.at(-1));
    const free = (c) => !used[c];
    const seen = new Int32Array(n);
    const queue = new Int32Array(n);
    // With two open tips, the remaining cells form at most two connected
    // regions. Each must contain an end clue, and all pending clues of a
    // given colour must stay in that end's region.
    const region = new Uint8Array(n);
    function connected(ends) {
        region.fill(0);
        let groups = 0;
        for (let c = 0; c < n; c++) {
            if (!free(c) || region[c])
                continue;
            if (++groups > ends)
                return false;
            let tail = 1;
            queue[0] = c;
            region[c] = groups;
            for (let j = 0; j < tail; j++)
                for (const t of edges[queue[j]]) {
                    if (free(t) && !region[t]) {
                        region[t] = groups;
                        queue[tail++] = t;
                    }
                }
        }
        if (groups === 2 && region[goals[0]] === region[goals[1]])
            return false;
        for (let i = 0; i < 2; i++) {
            const seq = order[i];
            for (let k = index[i]; k < seq.length; k++) {
                if (region[seq[k]] !== region[goals[i]])
                    return false;
            }
        }
        return true;
    }
    // Every still unconnected numbered pair needs a route that does not
    // pass through any other clue. Check disconnected pairs before recursing.
    const forced = new Uint8Array(n);
    const components = new Uint8Array(n);
    function segmentsReachable() {
        components.fill(0);
        let label = 0;
        for (let c = 0; c < n; c++) {
            if (used[c] || marked[c] || components[c])
                continue;
            let tail = 1;
            queue[0] = c;
            components[c] = ++label;
            for (let j = 0; j < tail; j++)
                for (const x of edges[queue[j]]) {
                    if (!used[x] && !marked[x] && !components[x]) {
                        components[x] = label;
                        queue[tail++] = x;
                    }
                }
        }
        for (const i of [0, 1]) {
            const seq = order[i];
            for (let j = index[i] + 1; j < seq.length; j++) {
                const a = seq[j - 1], b = seq[j];
                if (edges[a].includes(b))
                    continue;
                if (!edges[a].some(x => components[x] && edges[b].some(y => components[y] === components[x])))
                    return false;
            }
        }
        return true;
    }
    let nodes = 0;
    function search(left) {
        if (++nodes > limit)
            return false;
        const tips = routes.map(p => p.at(-1));
        const next = order.map((seq, i) => seq[index[i]]);
        if (!left)
            return next.every(x => x === undefined);
        const open = (x) => free(x) || (x === tips[0] && next[0] !== undefined) || (x === tips[1] && next[1] !== undefined);
        if (strict)
            forced.fill(0);
        // Every unfilled non-terminal must eventually have two neighbours.
        for (let c = 0; c < n; c++)
            if (free(c)) {
                let degree = 0;
                for (const t of edges[c])
                    if (open(t))
                        degree++;
                const required = goals.includes(c) ? 1 : 2;
                if (degree < required)
                    return false;
                // A cell with no spare exit commits every neighbour. An open tip
                // or a goal has room for one connection, other cells for two.
                if (strict && degree === required)
                    for (const x of edges[c])
                        if (open(x)) {
                            forced[x] = forced[x] + 1;
                            if (forced[x] > (used[x] || goals.includes(x) ? 1 : 2))
                                return false;
                        }
            }
        if (size >= 8 && !connected(Number(next[0] !== undefined) + Number(next[1] !== undefined)))
            return false;
        if (strict && !segmentsReachable())
            return false;
        const options = [];
        let minimum = 0;
        for (let i = 0; i < 2; i++) {
            const goal = next[i], tip = tips[i];
            if (goal === undefined) {
                options.push([]);
                continue;
            }
            const viable = (c) => free(c) && (!marked[c] || c === goal);
            const exits = edges[tip].filter(viable);
            if (!exits.length)
                return false;
            options.push(exits);
            let tail = 1;
            queue[0] = tip;
            const mark = 2 * nodes + i;
            seen[tip] = mark;
            for (let j = 0; j < tail && seen[goal] !== mark; j++) {
                for (const t of edges[queue[j]])
                    if (seen[t] !== mark && viable(t)) {
                        seen[t] = mark;
                        queue[tail++] = t;
                    }
            }
            if (seen[goal] !== mark)
                return false;
            let prev = tip;
            for (let j = index[i]; j < order[i].length; j++) {
                const c = order[i][j];
                // A future segment cannot cross an occupied cell or another clue.
                if (size >= 8 && j > index[i]) {
                    const mark = -1 - (nodes * 32 + 12 * i + j);
                    tail = 1;
                    queue[0] = prev;
                    seen[prev] = mark;
                    for (let q = 0; q < tail && seen[c] !== mark; q++) {
                        for (const t of edges[queue[q]]) {
                            if (t === c) {
                                seen[t] = mark;
                                break;
                            }
                            if (seen[t] !== mark && free(t) && !marked[t]) {
                                seen[t] = mark;
                                queue[tail++] = t;
                            }
                        }
                    }
                    if (seen[c] !== mark)
                        return false;
                }
                minimum += distance(prev, c);
                prev = c;
            }
        }
        if (minimum > left || !options.some(o => o.length))
            return false;
        const mode = policy?.([style === 'guard', left < n / 2, minimum + 4 >= left, options[1].length > 1])
            ?? (style === 'guard' ? 0 : 1);
        const [a, b] = [options[0].length, options[1].length];
        const i = !a ? 1 : !b ? 0 : a === b ? (mode === 2 ? 0 : 1) : a < b ? 0 : 1;
        const cost = (c) => {
            const d = distance(c, next[i]);
            const degree = edges[c].filter(free).length;
            return mode === 0 ? d : mode === 1 ? -d : mode === 2 ? degree * 5 + d : degree * 5 - d;
        };
        const path = routes[i];
        for (const cell of options[i].sort((x, y) => cost(x) - cost(y))) {
            if (nodes >= limit)
                break;
            const reached = Number(cell === next[i]);
            path.push(cell);
            used[cell] = 1;
            index[i] = index[i] + reached;
            if (search(left - 1))
                return true;
            index[i] = index[i] - reached;
            used[cell] = 0;
            path.pop();
        }
        return false;
    }
    const solved = search(n - paths.black.length - paths.white.length);
    return { nodes, plan: solved ? { black: routes[0], white: routes[1] } : null };
}
/** On budget exhaustion only, try two complementary move orderings in the gameplay worker.
 * Lab scoring always measures the chosen policy alone under its smaller, identical-per-trial budget. */
function livePlan(board, style, policy) {
    const { plan, nodes } = planInk(board, style, policy, 45000, board.size >= 8);
    if (plan || nodes < 45000)
        return plan;
    const alternate = planInk(board, style, () => 2, 40000, true).plan ?? planInk(board, style, () => 0, 5000, true).plan;
    if (alternate || board.size < 8)
        return alternate;
    // A long open region can be much tighter when entered from the end.
    // Reserve both existing prefixes, then reverse just the unresolved suffixes.
    const flip = (k) => {
        const prefix = board.paths[k], tip = prefix.at(-1);
        const clues = board.clues[k].filter(c => !prefix.includes(c.cell)).reverse();
        clues.push({ cell: tip, number: 0 });
        return { clues, path: [...prefix.slice(0, -1), clues[0].cell] };
    };
    const b = flip('black'), w = flip('white');
    const reverse = { size: board.size, paths: { black: b.path, white: w.path }, clues: { black: b.clues, white: w.clues } };
    const back = planInk(reverse, 'guard', undefined, 45000, true).plan ?? planInk(reverse, style, () => 2, 40000, true).plan;
    if (!back)
        return null;
    const restore = (k) => {
        const prefix = board.paths[k];
        return [...prefix.slice(0, -1), ...back[k].slice(prefix.length - 1).reverse()];
    };
    return { black: restore('black'), white: restore('white') };
}

self.onmessage = (e) => {
    const { board, style, code, serial } = e.data;
    const policy = compilePolicy(code, e.data.bytes);
    let plan = livePlan(board, style, policy);
    // Reconsider only our own prefix if the human took a different turn.
    if (!plan && board.paths.white.length > 1) {
        const paths = { ...board.paths, white: board.paths.white.slice(0, 1) };
        plan = livePlan({ ...board, paths }, style, policy);
    }
    self.postMessage({ serial, plan });
};
//# sourceMappingURL=plan.worker.js.map
