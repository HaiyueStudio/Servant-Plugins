(function () {
    'use strict';

    // Standard 9x9 only. All witnesses derive from the visible board.
    const indexes = Array.from({ length: 81 }, (_, i) => i);
    const nine = indexes.slice(0, 9);
    const digits = nine.map(i => i + 1);
    const rows = nine.map(r => nine.map(c => 9 * r + c));
    const cols = nine.map(c => nine.map(r => 9 * r + c));
    const boxes = nine.map(b => nine.map(k => 27 * Math.floor(b / 3) + 3 * (b % 3) + 9 * Math.floor(k / 3) + (k % 3)));
    const units = [...rows, ...cols, ...boxes];
    const peers = indexes.map(i => [...new Set(units.filter(u => u.includes(i)).flat())].filter(j => j !== i));
    const bit = (d) => 1 << (d - 1);
    const values = (m) => digits.filter(d => m & bit(d));
    const counts = Array.from({ length: 512 }, (_, m) => values(m).length);
    const name = (i) => 'R' + (1 + Math.floor(i / 9)) + 'C' + ((i % 9) + 1);
    const unit = (u) => ['第' + ((units.indexOf(u) % 9) + 1), ['行', '列', '宫'][Math.floor(units.indexOf(u) / 9)]].join('');
    const cells = (ids) => ids.map(name).join('、');
    const union = (a, m) => a.reduce((v, i) => v | m[i], 0);
    function* choose(a, n, start = 0, set = []) {
        if (!n) {
            yield set;
            return;
        }
        for (let k = start; k <= a.length - n; k++)
            yield* choose(a, n - 1, k + 1, [...set, a[k]]);
    }
    function domains(b) {
        return b.map((v, i) => (v ? 0 : peers[i].reduce((m, j) => (b[j] ? m & ~bit(b[j]) : m), 511)));
    }
    function conflict(b, m) {
        return (indexes.some(i => (b[i] ? peers[i].some(j => b[j] === b[i]) : !m[i])) ||
            units.some(u => u.reduce((a, i) => a | (b[i] ? bit(b[i]) : m[i]), 0) !== 511));
    }
    function single(m, order) {
        for (const i of order)
            if (counts[m[i]] === 1) {
                const d = values(m[i])[0];
                return {
                    cell: i,
                    digit: d,
                    title: '唯一候选',
                    why: name(i) + ' 的行、列、宫排除后，只剩数字 ' + d + '。',
                };
            }
        for (const u of units)
            for (const d of digits) {
                const places = u.filter(i => m[i] & bit(d));
                if (places.length === 1)
                    return {
                        cell: places[0],
                        digit: d,
                        title: '隐性单数',
                        why: unit(u) + '里，只有 ' + name(places[0]) + ' 能放 ' + d + '。',
                    };
            }
    }
    function remove(m, targets, mask, title, why) {
        const removed = [];
        for (const i of targets)
            if (m[i] & mask)
                removed.push([i, m[i] & mask]);
        if (removed.length)
            return { title, why, removed };
    }
    function pattern(m) {
        for (const u of units)
            for (const d of digits) {
                const p = u.filter(i => m[i] & bit(d));
                if (p.length < 2 || p.length > 3)
                    continue;
                for (const v of units)
                    if (u !== v && p.every(i => v.includes(i))) {
                        const step = remove(m, v.filter(i => !u.includes(i)), bit(d), '区块排除', unit(u) + '的 ' + d + ' 只能在 ' + cells(p) + '，' + unit(v) + '的其他格可排除 ' + d + '。');
                        if (step)
                            return step;
                    }
            }
        for (const n of [2, 3, 4])
            for (const u of units) {
                const open = u.filter(i => m[i]);
                if (open.length <= n)
                    continue;
                for (const set of choose(open.filter(i => counts[m[i]] <= n), n)) {
                    const mask = union(set, m);
                    if (counts[mask] !== n)
                        continue;
                    const step = remove(m, open.filter(i => !set.includes(i)), mask, '显性' + ['', '', '数对', '三数组', '四数组'][n], cells(set) + ' 占用 ' + values(mask).join('、') + '，' + unit(u) + '其余格可排除这些数字。');
                    if (step)
                        return step;
                }
                for (const ds of choose(values(union(open, m)), n)) {
                    const mask = ds.reduce((a, d) => a | bit(d), 0);
                    const set = open.filter(i => m[i] & mask);
                    if (set.length !== n)
                        continue;
                    const step = remove(m, set, 511 ^ mask, '隐性' + ['', '', '数对', '三数组', '四数组'][n], unit(u) + '的 ' + ds.join('、') + ' 只能分配到 ' + cells(set) + '，这些格不再考虑其他数字。');
                    if (step)
                        return step;
                }
            }
        for (const n of [2, 3, 4])
            for (const base of [rows, cols])
                for (const d of digits) {
                    const ps = base.map(u => u.filter(i => m[i] & bit(d)));
                    const eligible = nine.filter(i => ps[i].length >= 2 && ps[i].length <= n);
                    for (const set of choose(eligible, n)) {
                        const cover = [
                            ...new Set(set.flatMap(i => ps[i]).map(i => (base === rows ? i % 9 : Math.floor(i / 9)))),
                        ];
                        if (cover.length !== n)
                            continue;
                        const cross = base === rows ? cols : rows;
                        const step = remove(m, cover.flatMap(i => cross[i]).filter(i => !set.some(j => base[j].includes(i))), bit(d), ['', '', 'X-Wing', 'Swordfish', 'Jellyfish'][n], set.map(i => unit(base[i])).join('、') +
                            ' 的 ' +
                            d +
                            ' 锁定在 ' +
                            cover.map(i => unit(cross[i])).join('、') +
                            '，可排除交叉线上的其他位置。');
                        if (step)
                            return step;
                    }
                }
        const pairs = indexes.filter(i => counts[m[i]] === 2);
        for (const h of indexes) {
            const size = counts[m[h]];
            if (size !== 2 && size !== 3)
                continue;
            for (const [a, b] of choose(pairs.filter(i => peers[h].includes(i)), 2)) {
                const x = m[a], y = m[b], z = x & y;
                if (!z || x === y || counts[x | y | m[h]] !== 3 || (size === 2 && m[h] & z))
                    continue;
                const seen = peers[a].filter(i => i !== h && peers[b].includes(i) && (size === 2 || peers[h].includes(i)));
                const step = remove(m, seen, z, size === 2 ? 'XY-Wing' : 'XYZ-Wing', name(h) + ' 为枢纽，搭配 ' + cells([a, b]) + '，无论枢纽填什么，三格中必有 ' + values(z)[0] + '。');
                if (step)
                    return step;
            }
        }
        // A bivalue chain proves at least one endpoint has the start digit.
        for (const a of pairs)
            for (const d of values(m[a])) {
                const q = [{ i: a, forced: m[a] ^ bit(d), path: [a] }], seen = new Set();
                for (const { i, forced, path } of q) {
                    if (path.length >= 10)
                        continue;
                    for (const j of pairs) {
                        if (!peers[i].includes(j) || !(m[j] & forced) || path.includes(j))
                            continue;
                        const next = m[j] ^ forced, key = 512 * j + next;
                        if (seen.has(key))
                            continue;
                        seen.add(key);
                        if (next === bit(d)) {
                            const step = remove(m, peers[a].filter(k => peers[j].includes(k)), bit(d), 'XY 链', cells([...path, j]) + ' 都只有两个候选。若首格不填 ' + d + '，沿链推到末格就必须填 ' + d + '。');
                            if (step)
                                return step;
                        }
                        else
                            q.push({ i: j, forced: next, path: [...path, j] });
                    }
                }
            }
        return als(m) ?? forcing(m);
    }
    function als(m) {
        const sets = [];
        for (const u of units)
            for (const n of [1, 2, 3]) {
                for (const ids of choose(u.filter(i => m[i] && counts[m[i]] <= n + 1), n)) {
                    const mask = union(ids, m);
                    if (counts[mask] === n + 1)
                        sets.push({ ids, mask });
                }
            }
        for (const [k, a] of sets.entries())
            for (const b of sets.slice(k + 1)) {
                const shared = a.mask & b.mask;
                if (counts[shared] < 2 || a.ids.some(i => b.ids.includes(i)))
                    continue;
                for (const x of values(shared)) {
                    if (a.ids.some(i => m[i] & bit(x) && b.ids.some(j => m[j] & bit(x) && !peers[i].includes(j))))
                        continue;
                    for (const z of values(shared ^ bit(x))) {
                        const places = [...a.ids, ...b.ids].filter(i => m[i] & bit(z));
                        const targets = indexes.filter(i => m[i] & bit(z) && places.every(j => peers[i].includes(j)));
                        if (targets.length)
                            return remove(m, targets, bit(z), 'ALS-XZ', '两组近锁集 ' +
                                cells(a.ids) +
                                ' 和 ' +
                                cells(b.ids) +
                                ' 不能同时用 ' +
                                x +
                                '，至少一组必须用 ' +
                                z +
                                '。');
                    }
                }
            }
    }
    // Prove contradictions by propagating singles only. No branch is a premise
    // for the next branch, and an unfinished probe never eliminates anything.
    function forcing(m) {
        for (const i of indexes)
            if (counts[m[i]] === 2)
                for (const d of values(m[i])) {
                    const copy = m.slice();
                    copy[i] = bit(d);
                    let reason = '';
                    for (let turn = 0; turn < 24; turn++) {
                        const j = copy.findIndex(v => counts[v] === 1);
                        if (j < 0)
                            break;
                        const digit = copy[j];
                        copy[j] = 0;
                        for (const p of peers[j])
                            if (copy[p] & digit) {
                                copy[p] = copy[p] ^ digit;
                                if (!copy[p]) {
                                    reason = name(p) + ' 没有可填数字';
                                    break;
                                }
                            }
                        if (reason)
                            break;
                    }
                    if (reason)
                        return remove(m, [i], bit(d), '强制推理链', '假设 ' + name(i) + ' 是 ' + d + '，连续填入唯一候选后，' + reason + '。所以排除 ' + d + '。');
                }
    }
    function lesson(board, preferred = -1) {
        const b = board.slice(), proof = [], m = domains(b);
        const order = preferred >= 0 && preferred < 81 ? [preferred, ...indexes.filter(i => i !== preferred)] : indexes;
        const stop = (kind, why) => ({
            kind,
            cell: -1,
            digit: 0,
            title: '',
            why,
            proof,
        });
        while (true) {
            if (conflict(b, m))
                return stop('invalid', '当前局面有矛盾，请先检查已填数字。');
            if (!m.some(Boolean))
                return stop('done', '完成');
            const move = single(m, order);
            if (move) {
                if (move.title === '唯一候选') {
                    const i = move.cell, r = Math.floor(i / 9), c = i % 9;
                    const seen = new Set();
                    const reasons = [];
                    for (const u of [rows[r], cols[c], boxes[Math.floor(r / 3) * 3 + Math.floor(c / 3)]]) {
                        const ds = u
                            .map(j => b[j])
                            .filter(d => d && !seen.has(d))
                            .sort();
                        ds.forEach(d => seen.add(d));
                        if (ds.length)
                            reasons.push(unit(u) + '排除 ' + ds.join('、'));
                    }
                    if (seen.size < 8)
                        reasons.push('结合前面的候选排除');
                    move.why = reasons.join('，') + '，' + name(i) + ' 只剩 ' + move.digit + '。';
                }
                return { kind: 'move', ...move, proof };
            }
            const step = pattern(m);
            if (!step)
                return stop('stuck', '常规技巧暂时找不到确定落点。');
            for (const [i, mask] of step.removed)
                m[i] = m[i] & ~mask;
            proof.push(step);
        }
    }
    // Independent exact check, limited to two completions. Never rely on a
    // previously saved answer or on the model's claim of a unique solution.
    function verify(board, proposal = -1) {
        const b = board.slice(), solutions = [];
        let budget = 120000;
        function dfs() {
            if (--budget < 0 || solutions.length > 1)
                return;
            const m = domains(b);
            if (conflict(b, m))
                return;
            const i = indexes.filter(k => m[k]).sort((a, c) => counts[m[a]] - counts[m[c]])[0];
            if (i === undefined) {
                solutions.push(b.slice());
                return;
            }
            for (const d of values(m[i])) {
                b[i] = d;
                dfs();
                b[i] = 0;
                if (solutions.length > 1 || budget < 0)
                    break;
            }
        }
        dfs();
        const empty = { proof: [], cell: -1, digit: 0, title: '' };
        if (budget < 0 || solutions.length !== 1)
            return {
                ...empty,
                kind: 'invalid',
                why: budget < 0
                    ? '验证超时，暂不填数。'
                    : solutions.length
                        ? '答案不唯一，暂不填数。'
                        : '题面无解，请检查已填数字。',
            };
        const solution = solutions[0], m = domains(b);
        const p = Math.floor(proposal / 10);
        const accepted = p >= 0 && p < 81 && !b[p] && solution[p] === proposal % 10;
        const i = accepted ? p : indexes.filter(k => m[k]).sort((a, c) => counts[m[a]] - counts[m[c]])[0];
        if (i === undefined)
            return { ...empty, kind: 'done', why: '完成', solution };
        const digit = solution[i];
        const alternatives = values(m[i]).filter(d => d !== digit);
        return {
            kind: 'move',
            solution,
            cell: i,
            digit,
            proof: [],
            title: accepted ? 'AI 提案 · 独立复核' : '分支反证',
            why: (proposal >= 0 && !accepted ? 'AI 提案未通过，改用本地验证。' : '') +
                name(i) +
                (alternatives.length ? ' 若填 ' + alternatives.join('、') + '，遍历分支均无解。' : ' 只有一个候选。') +
                '唯一完整解在这里填 ' +
                digit +
                '。',
        };
    }

    self.onmessage = ({ data }) => {
        const { id, board, mode, proposal, preferred } = data;
        const step = mode === 'check' ? verify(board, proposal) : lesson(board, preferred);
        if (mode === 'hint' && step.kind === 'stuck')
            self.postMessage({ id, step: verify(board) });
        else
            self.postMessage({ id, step });
    };

})();
//# sourceMappingURL=logic.worker.js.map
