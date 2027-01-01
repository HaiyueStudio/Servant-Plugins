/** One isolated WASM instance per game/worker. No filesystem, network or WASI imports. */
async function createScorer(bytes) {
    const { instance } = await WebAssembly.instantiate(bytes, {});
    const api = instance.exports;
    const data = new Int32Array(api.memory.buffer, api.input(), 128);
    const decoder = new TextDecoder();
    const catalog = Array.from({ length: api.fan_count() - 1 }, (_, n) => {
        const id = n + 1, start = api.fan_name(id), memory = new Uint8Array(api.memory.buffer);
        let end = start;
        while (memory[end])
            end++;
        return { id, name: decoder.decode(memory.subarray(start, end)), value: api.fan_value(id), count: 1 };
    });
    return {
        catalog,
        analyze(hand) {
            if (![1, 4, 7, 10, 13].includes(hand.length))
                throw new Error('Analysis requires a hand after discarding');
            data.set(hand);
            const shanten = api.shanten(hand.length);
            return { shanten, effective: Array.from({ length: 34 }, (_, i) => i).filter(i => data[64 + i]) };
        },
        shanten(hand) {
            if (![1, 4, 7, 10, 13].includes(hand.length))
                throw new Error('Shanten requires a hand after discarding');
            data.set(hand);
            return api.shanten(hand.length);
        },
        score(hand, melds, win, flowers, flags, round, seat) {
            if (hand.length + melds.length * 3 !== 13 || hand.some(t => !Number.isInteger(t) || t < 0 || t > 33) || !Number.isInteger(win) || win < 0 || win > 33)
                return null;
            data.set(hand);
            melds.forEach((m, i) => {
                const kind = m.kind === 'chow' ? 1 : m.kind === 'pung' ? 2 : 3;
                data.set([kind, m.tiles[m.kind === 'chow' ? 1 : 0], m.concealed ? 0 : 1, +m.promoted], 32 + i * 4);
            });
            const total = api.score(hand.length, melds.length, win, flowers, flags, round, seat);
            if (total < 0)
                return null;
            const counts = new Uint16Array(api.memory.buffer, api.fans(), api.fan_count());
            const items = catalog.filter(f => counts[f.id]).map(f => ({ ...f, count: counts[f.id] }));
            return { fan: total - flowers, flowers, total, items };
        },
    };
}

const WINDS = ['东', '南', '西', '北'];
const TILE_NAMES = Array.from({ length: 42 }, (_, t) => t < 27 ? `${t % 9 + 1}${['万', '条', '筒'][Math.floor(t / 9)]}` : ['东', '南', '西', '北', '中', '发', '白', '春', '夏', '秋', '冬', '梅', '兰', '竹', '菊'][t - 27]);
const seat = (n) => ((n + 4) % 4);
const actionKey = (a) => `${a.type}:${a.tile ?? ''}:${a.tiles?.join(',') ?? ''}`;

/** Incomplete hands have no official score. This preview counts recognized existing features only. */
function formedFans(hand, melds, round, wind, catalog) {
    const byName = new Map(catalog.map(f => [f.name, f]));
    const all = [...hand, ...melds.flatMap(m => m.tiles)], suit = new Set(all.filter(t => t < 27).map(t => Math.floor(t / 9)));
    if (!all.length)
        return [];
    const honors = all.some(t => t >= 27), terminal = (t) => t >= 27 || t % 9 === 0 || t % 9 === 8;
    const composition = [];
    const pureHonors = all.every(t => t >= 27), pureTerminals = all.every(t => t < 27 && terminal(t)), mixedTerminals = all.every(terminal);
    if (pureHonors)
        composition.push('字一色');
    else if (pureTerminals)
        composition.push('清幺九');
    else if (mixedTerminals)
        composition.push('混幺九');
    if (all.every(t => [10, 11, 12, 14, 16, 32].includes(t)))
        composition.push('绿一色');
    if (suit.size === 1) {
        if (!honors)
            composition.push('清一色');
        else if (!composition.includes('绿一色'))
            composition.push('混一色');
    }
    if (!honors) {
        const ranks = all.map(t => t % 9 + 1);
        if (ranks.every(n => n >= 7))
            composition.push('全大');
        else if (ranks.every(n => n >= 4 && n <= 6))
            composition.push('全中');
        else if (ranks.every(n => n <= 3))
            composition.push('全小');
        else if (ranks.every(n => n >= 6))
            composition.push('大于五');
        else if (ranks.every(n => n <= 4))
            composition.push('小于五');
        if (ranks.every(n => n > 1 && n < 9) && !composition.includes('全中'))
            composition.push('断幺');
        if (!composition.some(n => ['清一色', '清幺九', '全大', '全中', '全小', '大于五', '小于五'].includes(n)))
            composition.push('无字');
    }
    if (suit.size === 2)
        composition.push('缺一门');
    if (suit.size === 3 && all.some(t => t >= 27 && t <= 30) && all.some(t => t >= 31 && t <= 33))
        composition.push('五门齐');
    function scoreGroups(groups) {
        const items = new Map();
        const add = (name, count = 1) => { if (byName.has(name))
            items.set(name, (items.get(name) ?? 0) + count); };
        composition.forEach(n => add(n));
        const pungs = groups.filter(m => m.kind !== 'chow'), chows = groups.filter(m => m.kind === 'chow');
        const windPungs = pungs.filter(m => m.tiles[0] >= 27 && m.tiles[0] <= 30), dragons = pungs.filter(m => m.tiles[0] >= 31);
        const bigWinds = windPungs.length === 4, bigDragons = dragons.length === 3;
        if (bigWinds)
            add('大四喜');
        else {
            if (windPungs.length === 3)
                add('三风刻');
            if (windPungs.some(m => m.tiles[0] === 27 + round))
                add('圈风刻');
            if (windPungs.some(m => m.tiles[0] === 27 + wind))
                add('门风刻');
        }
        if (bigDragons)
            add('大三元');
        else if (dragons.length === 2)
            add('双箭刻');
        else if (dragons.length)
            add('箭刻');
        const concealed = pungs.filter(m => m.concealed).length, kongs = pungs.filter(m => m.kind === 'kong');
        // A closed hand is a discard-win reference; self-draw and exclusions use the complete scorer.
        if (melds.every(m => m.concealed) && concealed < 4)
            add('门前清');
        if (concealed === 4)
            add('四暗刻');
        else if (concealed === 3)
            add('三暗刻');
        else if (concealed === 2)
            add('双暗刻');
        if (kongs.length === 4)
            add('四杠');
        else if (kongs.length === 3)
            add('三杠');
        else if (kongs.length === 2)
            add(kongs.every(m => m.concealed) ? '双暗杠' : kongs.every(m => !m.concealed) ? '双明杠' : '明暗杠');
        else if (kongs.length)
            add(kongs[0].concealed ? '暗杠' : '明杠');
        if (pungs.length === 4 && !bigWinds && concealed < 4 && kongs.length < 4 && !mixedTerminals)
            add('碰碰和');
        if (!mixedTerminals && !bigWinds && windPungs.length < 3)
            for (const m of pungs) {
                const t = m.tiles[0];
                if (t < 27 && terminal(t) || t >= 27 && t <= 30 && t !== 27 + round && t !== 27 + wind)
                    add('幺九刻');
            }
        for (let rank = 0; rank < 9; rank++) {
            const n = pungs.filter(m => m.tiles[0] < 27 && m.tiles[0] % 9 === rank).length;
            if (n === 3)
                add('三同刻');
            else if (n === 2)
                add('双同刻');
        }
        const usedChows = new Set();
        for (let color = 0; color < 3; color++) {
            const sameSuit = chows.filter(m => Math.floor(m.tiles[0] / 9) === color);
            if ([0, 3, 6].every(rank => sameSuit.some(m => m.tiles[0] % 9 === rank))) {
                add('清龙');
                sameSuit.forEach(m => usedChows.add(m));
            }
            for (let rank = 0; rank < 7; rank++) {
                const same = sameSuit.filter(m => m.tiles[0] % 9 === rank);
                if (same.length >= 3) {
                    add(same.length === 4 ? '一色四同顺' : '一色三同顺');
                    same.forEach(m => usedChows.add(m));
                }
            }
        }
        for (let rank = 0; rank < 7; rank++) {
            const sameRank = chows.filter(m => m.tiles[0] % 9 === rank);
            if (new Set(sameRank.map(m => Math.floor(m.tiles[0] / 9))).size === 3) {
                add('三色三同顺');
                sameRank.forEach(m => usedChows.add(m));
            }
        }
        // At most three partial chows remain; using two already-used sets again is excluded.
        const consumed = new Set();
        for (let i = 0; i < chows.length; i++)
            for (let j = i + 1; j < chows.length; j++) {
                const a = chows[i], b = chows[j];
                if (usedChows.has(a) && usedChows.has(b) || consumed.has(a) && consumed.has(b))
                    continue;
                const x = a.tiles[0], y = b.tiles[0], sameSuit = Math.floor(x / 9) === Math.floor(y / 9);
                const name = x === y ? '一般高' : !sameSuit && x % 9 === y % 9 ? '喜相逢' : sameSuit && Math.abs(x - y) === 3 ? '连六' : sameSuit && Math.min(x, y) % 9 === 0 && Math.abs(x - y) === 6 ? '老少副' : null;
                if (name) {
                    add(name);
                    consumed.add(a);
                    consumed.add(b);
                }
            }
        return [...items].map(([name, count]) => ({ ...byName.get(name), count }));
    }
    const counts = Array(34).fill(0);
    hand.forEach(t => counts[t]++);
    let best = scoreGroups(melds), bestScore = best.reduce((s, f) => s + f.value * f.count, 0);
    const groups = [...melds];
    function visit(start) {
        while (start < 34 && counts[start] === 0)
            start++;
        if (start >= 34 || groups.length === 4) {
            const items = scoreGroups(groups), total = items.reduce((s, f) => s + f.value * f.count, 0);
            if (total > bestScore) {
                best = items;
                bestScore = total;
            }
            return;
        }
        if (counts[start] >= 3) {
            counts[start] -= 3;
            groups.push({ kind: 'pung', tiles: [start, start, start], from: 0, concealed: true, promoted: false });
            visit(start);
            groups.pop();
            counts[start] += 3;
        }
        if (start < 27 && start % 9 <= 6 && counts[start + 1] && counts[start + 2]) {
            counts[start]--;
            counts[start + 1]--;
            counts[start + 2]--;
            groups.push({ kind: 'chow', tiles: [start, start + 1, start + 2], from: 0, concealed: true, promoted: false });
            visit(start);
            groups.pop();
            counts[start]++;
            counts[start + 1]++;
            counts[start + 2]++;
        }
        const saved = counts[start];
        counts[start] = 0;
        visit(start + 1);
        counts[start] = saved;
    }
    visit(0);
    return best.sort((a, b) => b.value * b.count - a.value * a.count || a.id - b.id);
}

/** Only hand-shape results are reusable. Visible counts, fan, risk and action values are never cached. */
class HandAnalysisCache {
    scorer;
    capacity;
    method;
    entries = new Map();
    hits = 0;
    misses = 0;
    evictions = 0;
    constructor(scorer, capacity = 10000) { if (!Number.isInteger(capacity) || capacity < 1)
        throw Error('Invalid hand-analysis cache capacity'); this.scorer = scorer; this.capacity = capacity; this.method = scorer.analyze; }
    analyze(hand) {
        if (this.method !== this.scorer.analyze) {
            this.entries.clear();
            this.method = this.scorer.analyze;
        }
        const key = hand.join(','), cached = this.entries.get(key);
        if (cached) {
            this.hits++;
            this.entries.delete(key);
            this.entries.set(key, cached);
            return { shanten: cached.shanten, effective: [...cached.effective] };
        }
        this.misses++;
        const result = this.scorer.analyze(hand), stored = { shanten: result.shanten, effective: [...result.effective] };
        if (this.entries.size >= this.capacity) {
            this.entries.delete(this.entries.keys().next().value);
            this.evictions++;
        }
        this.entries.set(key, stored);
        return result;
    }
    snapshot() { return { entries: this.entries.size, capacity: this.capacity, hits: this.hits, misses: this.misses, evictions: this.evictions }; }
}
const caches = new WeakMap();
function handAnalysisCache(scorer) { let cache = caches.get(scorer); if (!cache) {
    cache = new HandAnalysisCache(scorer);
    caches.set(scorer, cache);
} return cache; }

const PERMUTATIONS = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
const KNITTED_PATTERNS = PERMUTATIONS.map(p => p.flatMap((s, g) => [g, g + 3, g + 6].map(r => s * 9 + r)));
const HONORS = [27, 28, 29, 30, 31, 32, 33], ORPHANS = [0, 8, 9, 17, 18, 26, ...HONORS];
/** An upper bound on other players' concealed copies, never a peek at their actual hands. */
function unseenCopies(o) {
    const known = Array(34).fill(0);
    for (const t of o.hand)
        known[t]++;
    o.players.forEach((p, i) => { for (const t of p.river)
        known[t]++; for (const m of p.melds)
        if (i === o.seat || !m.concealed)
            for (const t of m.tiles)
                if (t !== null)
                    known[t]++; });
    if (known.some(n => n > 4))
        throw Error('Impossible visible tile counts');
    return known.map(n => 4 - n);
}
/** Conservative impossibility proof for a fourth visible copy, including every MCR shape family. */
function cannotComplete(tile, meldCount, unseen) {
    if (unseen[tile] !== 0)
        return false;
    if (meldCount === 4)
        return true; // The remaining concealed tile must pair with the discard.
    if (tile < 27)
        for (let start = Math.max(0, tile % 9 - 2); start <= Math.min(6, tile % 9); start++) {
            const others = [0, 1, 2].map(d => Math.floor(tile / 9) * 9 + start + d).filter(t => t !== tile);
            if (others.every(t => unseen[t] > 0))
                return false;
        }
    if (meldCount === 0) {
        const otherOrphans = ORPHANS.filter(t => t !== tile);
        if (ORPHANS.includes(tile) && otherOrphans.every(t => unseen[t] > 0) && otherOrphans.some(t => unseen[t] >= 2))
            return false;
        for (const pattern of KNITTED_PATTERNS) {
            const domain = [...pattern, ...HONORS];
            if (domain.includes(tile) && domain.filter(t => t !== tile && unseen[t] > 0).length >= 13)
                return false;
        }
    }
    // A knitted straight may coexist with one declared meld. Ignore its pair/group requirements
    // here: overestimating possibility is safe; declaring an impossible safety is not.
    if (meldCount <= 1 && tile < 27 && KNITTED_PATTERNS.some(p => p.includes(tile) && p.filter(t => t !== tile).every(t => unseen[t] > 0)))
        return false;
    return true;
}
function guaranteedSafe(o, tile, unseen = unseenCopies(o)) {
    return o.players.every((p, i) => i === o.seat || cannotComplete(tile, p.melds.length, unseen));
}
/** At zero wall there can be no future draw or meld; a safe discard cannot surrender any own win. */
function lastTileAlternative(o, preferred, ordered = o.legalActions) {
    if (o.phase !== 'turn' || o.turn !== o.seat || o.wallRemaining !== 0 || preferred.type !== 'discard' || o.legalActions.some(a => a.type === 'hu'))
        return null;
    const unseen = unseenCopies(o);
    if (guaranteedSafe(o, preferred.tile, unseen))
        return null;
    return ordered.find(a => a.type === 'discard' && o.legalActions.some(l => l.type === 'discard' && l.tile === a.tile) && guaranteedSafe(o, a.tile, unseen)) ?? null;
}

const TARGET_SETTINGS = Object.freeze({ maxAnalyses: 64, maxTargets: 24, maxDraws: 2 });
function choose$1(n, k) { if (k < 0 || k > n)
    return 0; let result = 1; for (let i = 1; i <= k; i++)
    result = result * (n - i + 1) / i; return result; }
/** Chance of collecting this one target's missing copies in uniform draws. Not a game win probability. */
function collectionChance(pool, counts, needs, draws) {
    if (!Number.isInteger(pool) || pool < 0 || !Number.isInteger(draws) || draws < 0 || needs.length < 1 || needs.length > 2 || counts.length !== 34 || counts.some(c => !Number.isInteger(c) || c < 0 || c > 4) || counts.reduce((a, b) => a + b, 0) !== pool || needs.some(t => !Number.isInteger(t) || t < 0 || t >= 34))
        throw Error('Invalid target pool');
    const h = Math.min(draws, pool), den = choose$1(pool, h);
    if (!den || h < needs.length)
        return 0;
    const a = counts[needs[0]];
    if (needs.length === 1)
        return Math.max(0, Math.min(1, 1 - choose$1(pool - a, h) / den));
    const value = needs[0] === needs[1] ? 1 - (choose$1(pool - a, h) + a * choose$1(pool - a, h - 1)) / den : 1 - (choose$1(pool - a, h) + choose$1(pool - counts[needs[1]], h) - choose$1(pool - a - counts[needs[1]], h)) / den;
    return Math.max(0, Math.min(1, value));
}
/** Bounded improving-path target search. All completed targets pass the actual eight-fan referee. */
function searchTargets(o, discard, scorer) {
    const hand = [...o.hand], at = hand.indexOf(discard);
    if (at < 0 || o.phase !== 'turn' || o.turn !== o.seat)
        throw Error('Target search requires an own discard');
    hand.splice(at, 1);
    hand.sort((a, b) => a - b);
    const result = { routes: [], analyses: 0, truncated: false, selfLive: 0, ronLive: 0, bestValue: 0 }, cache = handAnalysisCache(scorer), unknown = unseenCopies(o), pool = unknown.reduce((a, b) => a + b, 0), melds = o.players[o.seat].melds, wind = seat(o.seat - o.dealer), seen = new Set();
    const exposed = Array(34).fill(0);
    for (const p of o.players)
        for (const m of p.melds)
            if (!m.concealed)
                for (const t of m.tiles)
                    if (t !== null)
                        exposed[t]++;
    for (const p of o.players)
        for (const t of p.river)
            exposed[t]++;
    exposed[discard]++;
    const queue = [{ hand, needs: [], discards: [discard], used: Array(34).fill(0) }], horizon = Math.min(8, Math.floor(o.wallRemaining / 4));
    for (let q = 0; q < queue.length; q++) {
        const node = queue[q];
        if (result.analyses >= TARGET_SETTINGS.maxAnalyses) {
            result.truncated = true;
            break;
        }
        result.analyses++;
        const shape = cache.analyze(node.hand);
        if (shape.shanten > 1)
            continue;
        for (const t of shape.effective) {
            if (unknown[t] - node.used[t] <= 0)
                continue;
            const flags = (exposed[t] + node.discards.slice(1).filter(d => d === t).length === 3 ? 2 : 0), self = scorer.score(node.hand, melds, t, 0, flags | 1, o.roundWind, wind), ron = scorer.score(node.hand, melds, t, 0, flags, o.roundWind, wind), canSelf = !!self && self.fan >= 8, canRon = !!ron && ron.fan >= 8;
            if (!node.needs.length) {
                if (canSelf)
                    result.selfLive += unknown[t];
                if (canRon)
                    result.ronLive += unknown[t];
            }
            if (canSelf || canRon) {
                const needs = [...node.needs, t].sort((a, b) => a - b), key = [...node.hand, t].sort((a, b) => a - b).join(',');
                if (!seen.has(key)) {
                    seen.add(key);
                    const chance = collectionChance(pool, unknown, needs, horizon), route = { needs, discards: [...node.discards], selfFan: canSelf ? self.fan : null, ronFan: canRon ? ron.fan : null, fans: [...new Set([...(canSelf ? self.items : []), ...(canRon ? ron.items : [])].map(f => f.name))], collectionChance: chance };
                    result.routes.push(route);
                    result.bestValue = Math.max(result.bestValue, chance * (route.selfFan ?? 0));
                }
                if (result.routes.length >= TARGET_SETTINGS.maxTargets) {
                    result.truncated = true;
                    break;
                }
            }
            if (shape.shanten <= 0 || node.needs.length + 1 >= TARGET_SETTINGS.maxDraws)
                continue;
            const drawn = [...node.hand, t].sort((a, b) => a - b), used = [...node.used];
            used[t]++;
            for (const d of new Set(drawn)) {
                if (result.analyses >= TARGET_SETTINGS.maxAnalyses) {
                    result.truncated = true;
                    break;
                }
                const next = [...drawn];
                next.splice(next.indexOf(d), 1);
                result.analyses++;
                if (cache.analyze(next).shanten >= shape.shanten)
                    continue;
                queue.push({ hand: next, needs: [...node.needs, t], discards: [...node.discards, d], used });
            }
        }
        if (result.routes.length >= TARGET_SETTINGS.maxTargets)
            break;
    }
    result.routes.sort((a, b) => b.collectionChance * (b.selfFan ?? 0) - a.collectionChance * (a.selfFan ?? 0) || a.needs.join(',').localeCompare(b.needs.join(',')));
    return result;
}

const CANDIDATE_FEATURE_VERSION = 1;
const RISK_NAMES = ['honor', 'terminal', 'dragon', 'round-wind', 'seat-wind', 'unseen', 'own-copies', 'public-copies', 'open-melds', 'all-melds', 'chows', 'pungs', 'concealed-size', 'river-size', 'river-copy', 'river-age', 'recent-same-suit', 'recent-neighbor', 'exposed-same-suit', 'exposed-honors', 'single-suit', 'wall', 'late', 'turn', 'flowers', 'suit-neighbors', 'round', 'fan-gap'];
const QUALITY_NAMES = ['shanten', 'ukeire', 'self-live', 'ron-live', 'target-value', 'target-fan', 'target-count', 'target-truncated', 'pair-count', 'honor-count', 'max-suit', 'closed', 'wall', 'turn', 'round', 'rounds-left', 'fan-gap', 'own-rank', 'target-two-draw', 'discard-drawn', 'discard-honor', 'discard-terminal', 'unseen-discard', 'risk-max', 'risk-sum', 'risk-fan'];
const normGap = (gap) => Math.tanh(gap / 64);
/** Every feature is a deterministic function of one seat's public observation. */
function riskFeatures(o, t, opponent, unknown = unseenCopies(o)) {
    if (opponent === o.seat || !o.players[opponent] || !Number.isInteger(t) || t < 0 || t >= 34)
        throw Error('Invalid risk query');
    const p = o.players[opponent], open = p.melds.filter(m => !m.concealed), tiles = open.flatMap(m => m.tiles.filter((v) => v !== null)), suits = tiles.filter(v => v < 27).map(v => Math.floor(v / 9)), history = o.events.filter(e => e.type === 'discard' && e.seat === opponent && e.hand === o.handIndex && e.tile !== undefined).map(e => e.tile), recent = (history.length ? history : p.river).slice(-5), same = (v) => t < 27 && v < 27 && Math.floor(v / 9) === Math.floor(t / 9), last = (history.length ? history : p.river).lastIndexOf(t), own = o.hand.filter(v => v === t).length, publicCount = 4 - unknown[t] - own - o.players[o.seat].melds.filter(m => m.concealed).flatMap(m => m.tiles).filter(v => v === t).length;
    return [+(t >= 27), +(t < 27 && (t % 9 === 0 || t % 9 === 8)), +(t >= 31), +(t === 27 + o.roundWind), +(t === 27 + seat(opponent - o.dealer)), unknown[t] / 4, own / 4, publicCount / 4, open.length / 4, p.melds.length / 4, open.filter(m => m.kind === 'chow').length / 4, open.filter(m => m.kind !== 'chow').length / 4, p.handCount / 13, p.river.length / 24, p.river.filter(v => v === t).length / 4, last < 0 ? 1 : Math.min(1, ((history.length || p.river.length) - last - 1) / 12), recent.filter(same).length / 5, recent.filter(v => same(v) && Math.abs(v - t) <= 2).length / 5, tiles.filter(same).length / 12, tiles.filter(v => v >= 27).length / 12, +(suits.length > 0 && new Set(suits).size === 1), o.wallRemaining / 144, +(o.wallRemaining <= 16), o.players[o.seat].river.length / 24, p.flowers.length / 8, t < 27 ? [-2, -1, 1, 2].reduce((n, d) => n + (t + d >= 0 && t + d < 27 && Math.floor((t + d) / 9) === Math.floor(t / 9) ? unknown[t + d] : 0), 0) / 16 : 0, o.roundWind / 3, normGap(p.fan - o.players[o.seat].fan)];
}

const candidateModel = { "schemaVersion": 1, "featureVersion": 1, "risk": { "mean": [0.11299139745455059, 0.16164027516844887, 0.055641094458491656, 0.01346178294464142, 0.013664251173609443, 0.5570006921588293, 0.3075939711553402, 0.13540533668583052, 0.16954477608426446, 0.17032404333761814, 0.09182522754132942, 0.07771954854293503, 0.8427778144758449, 0.2732171421492612, 0.029024762335259136, 0.9209200690843216, 0.1595176578466001, 0.07096181941282527, 0.037632801103330574, 0.03367682308366531, 0.28481158683297314, 0.41997904254670526, 0.024169056262624836, 0.25344254892379064, 0.1467806374453218, 0.5300585863009054, 0.4910513830634036, 0.00008491577685386021], "scale": [0.3165822824414872, 0.36812049197476143, 0.22922731745103475, 0.11524132654833805, 0.1160928051753617, 0.21731642171330437, 0.11953225085541765, 0.20121485571605044, 0.21549128990151817, 0.21600145698301465, 0.16129925393007244, 0.14768089763159087, 0.19938595135425713, 0.1910276415222924, 0.08620893575715065, 0.23836114433789, 0.18667828310221327, 0.12270156013725725, 0.10033123312636655, 0.09258873197031457, 0.45132465791165594, 0.1338451203892917, 0.15357380304590612, 0.1895936600467924, 0.12955065335623742, 0.2778286532236295, 0.3643644426651578, 0.4057769816159988], "w1": [[-0.0614603943393453, -0.1487810146968032, -0.08367518843030193, -0.045991900806837405, 0.0169734736650272, 0.15580121736706348, 0.10455420679950564, -0.04365116937449732, -0.14679905602463938, 0.049086449567596745, -0.01588795780550913, -0.04420355780730063, -0.06674736747812077, 0.05633830428318628, -0.14985155924130533, 0.2022127641904473], [0.12925417459517016, -0.11455262801149814, 0.1223525692136561, -0.11595390452449043, 0.0824245793875112, 0.20599422314200955, 0.2337089948007478, -0.09285797228716985, -0.07669156504527343, -0.03534530179917535, -0.08926637124017922, 0.10982391325677825, -0.12930607035769542, 0.20052343910595347, -0.109846339896603, -0.009881408358364797], [-0.02138542310701094, -0.12386525359045149, 0.03347212021386335, -0.14258205249887923, -0.04666117943498597, 0.0396271970587082, 0.12304398884025791, 0.10689147028623736, -0.03491731010772442, 0.015651744186057453, -0.07388789860115087, -0.3347023647129494, 0.13223654760533898, 0.01939025765578138, -0.012625588861072916, 0.06206119606266833], [-0.05279463566612516, 0.030983293702678466, -0.024143481463046772, -0.005339000117150974, -0.23395091851640787, 0.36323028987006867, 0.04317945898412687, 0.015184964163350433, -0.16518067645344714, -0.029166945320687143, 0.09505234304497495, -0.13424025695759673, -0.06947807260800806, 0.38866274575799287, -0.04320502422009865, 0.29434400692699947], [-0.19278982334143288, -0.08414822168002464, -0.06748931907367285, 0.11543289974815658, -0.2967784100563951, 0.09409516112144158, -0.5379749188910458, -0.33001507060526136, -0.13515668841276807, 0.20662815299053786, -0.27533891013918066, 0.15835855882666974, -0.017375370498677274, 0.30193900329049617, -0.22725528435104123, 0.15883016015625884], [-13380959707336146e-20, 0.23177240528136786, -0.07948825603286039, 0.1936727713318873, 0.06242882701620753, -0.09405878370055452, 0.12406754359349029, 0.25871148414070094, -0.061933037707650414, -0.09564723857531855, 0.06727074230624974, 0.11711839368850775, 0.2417848545861281, -0.12058822772745136, 0.020163608571965842, -0.0803147932634584], [-0.08110836068390986, 0.1326468932764727, 0.12191070529292733, -0.1255858755338142, -0.39670140048835506, -0.03382251011889796, 0.07041171136508757, 0.11935833145901713, -0.12717116072391174, 0.1939502023936805, -0.014554538439485355, -0.2598057244459486, 0.22637118316614296, 0.235008911174207, 0.025225283524341408, 0.1946988738867504], [-0.33960883092154615, 0.02061893564311986, -0.09244386773614628, 0.040702619548424725, 0.20288244742984302, 0.10080029645366109, 0.01480453053741112, -0.24230931910930445, 0.13598690807804512, -0.06366210845176923, -0.11443888223811884, 0.16995282311070736, -0.33719570051732656, 0.23883227879330898, -0.2711991361002739, 0.062469359832843574], [0.11353246544178539, -0.1150852013136514, 0.2035448583384557, 0.09188768635365739, 0.022466526197987103, 0.22229876647607935, -0.14315484687421748, 0.010973471077487166, 0.218345825757994, -0.17849290568222237, 0.14187732607352202, -0.12400693832452388, 0.027951769124267646, 0.021826341174491767, -0.10319965087649205, 0.034995627142446105], [-0.023745046393076754, -0.23713180205926168, 0.07102457098305852, 0.1437922098011638, -0.08796816442662063, 0.1612048254867753, -0.04596458090462864, 0.15279633595775552, -0.13725179703143364, -0.22974657853362895, -0.07087675796148321, -0.29104074994176454, -0.04166431137907792, 0.1352341792557662, 0.13899712259803035, -0.04247713071788994], [0.18941768369067577, 0.33325649798340384, 0.08366586929290856, 0.08305523662165845, -0.06770272815471305, 0.19273362040307176, 0.03634162233541701, 0.10961606732037414, -0.0123814006507953, -0.21435302602625347, 0.15190923763255335, -0.22314110174144372, -0.013109554651508037, 0.2141989249486947, -0.055721472196523694, 0.054908320329108015], [-0.01754857128153885, -0.18034055242332897, -0.20969488282817758, -0.11872148237336239, 0.08453954538916, -0.07024607397781898, 0.047310032682809915, 0.007433056152692878, 0.13468112147478675, 0.28179061338461653, 0.0008165601982039203, -0.1645784851838984, 0.06015427281924426, 0.11141036089734217, -0.0251562487721281, -0.1641144529331595], [-0.06481644811491619, 0.175792307204754, -0.0903858106607948, 0.11909061866926772, -0.04114580068446304, 0.057418300340449854, -0.028955325873289382, -0.0568620093590978, 0.2664323880550433, 0.18948499579507605, 0.053342614473958855, 0.16560320299686276, 0.05038760796869042, -0.08723177269078602, -0.257710347622096, 0.025172524585651893], [0.1599813930465897, -0.009333510552615772, 0.10709689123973441, -0.1811510301276132, -0.25067939745754775, -0.13075089417712038, -0.27300696572451477, 0.30780965758487583, -0.25490966184923175, -0.46363611027872076, 0.19817745690241959, -0.42119868315762876, 0.4515485853458869, -0.11203659845246887, 0.32251156769952977, -0.23967325594858094], [-0.21907994733638614, -0.28494991294911026, -0.06225985591847192, 0.029669110805504415, 0.30021530068550395, 0.48537556739768095, 0.06660856532923914, -0.38202226348860135, 0.005426253317682805, -0.0652209450584484, -0.35126150125255484, 0.12980923146511902, -0.3168880348631406, 0.30637908187097984, -0.21801863364002136, 0.39243441151948294], [0.24639441955394584, 0.12132901301251335, 0.16421646105751486, 0.0336673071254174, -0.30197659941740457, -0.31436394558981534, -0.01720593013268131, 0.30446650304825323, -0.2841981043301714, 0.13999438135481648, 0.22004582596756553, -0.1968207393487619, 0.173928478855946, -0.595933336149048, 0.2923976405004554, -0.4311642490096986], [0.03974687020318003, 0.13736370048706165, 0.061251358492679264, 0.053084877665320766, -0.17461580053147704, 0.13147851352973852, -0.6050591657804335, -0.11782743055275308, 0.2954819604058332, -0.16416770429676375, 0.11453440289237748, -0.14930825616509488, -0.10272076234504038, -0.053253473403795125, 0.136118505735065, 0.2920811868988946], [0.051209540573520014, -0.027953663500561395, 0.01992276505332303, -0.058341267642747385, 0.11306194417507671, -0.001983339621248985, -0.3399590393328547, 0.19304476245650368, 0.012318982503764293, -0.05493553495008534, 0.047076931185669205, -0.11595259650695046, 0.12815595028778962, 0.02984573350062171, -0.040494504029280176, -0.08297439561265776], [-0.06076953029129633, -0.10457228328330434, 0.10566349504260356, 0.173156706092799, -0.201670034542928, 0.22281253088018066, 0.10664369365164346, 0.1380947139394449, -0.41744195054960476, 0.13573216759827797, -0.03305007819839478, -0.03893639245653276, -0.11431081313938422, 0.1401248269072595, -0.1661596278555122, 0.1422264921383869], [0.06267461977443493, -0.3255138565608562, 0.10225877531844567, 0.06535198993565718, -0.013572908556735727, -0.17289456616732643, -0.04341284530873058, 0.0821169609143861, 0.047378618762834286, 0.07375084648479455, 0.20266895533665122, -0.24285533411013288, 0.14723828511375006, -0.059188592447369605, 0.023271556202496057, 0.08049645591086246], [0.030759668660768645, -0.02553828399141469, 0.07384410524524496, 0.26603280545526303, 0.096815437789638, 0.20306459357447781, 0.16369780661528094, -0.0527174915249184, -0.049272569298231886, -0.13238392625903966, 0.12377846233824116, -27838483724502863e-21, -0.12361727267725343, -0.09093155509429378, 0.017490257128311433, 0.07925311017616575], [-0.25701781053596084, -0.22383495940211817, -0.09312642198380579, -0.11112118432410978, 0.1802126118648737, 0.109478343867047, 0.38349498661008, -0.30042849471944966, 0.2239550244629564, 0.33722276631795317, -0.24785612482034886, 0.23614666317404745, -0.08586796299520186, 0.09819078941437807, -0.1917284024544995, 0.004435382219505254], [0.004894803606289098, -0.12432985425238563, 0.07629479622158855, 0.009888058679914866, -0.2974496763526372, -0.05434340941795961, 0.0028691192224794184, -0.2071346696470034, -0.1294552357213496, -0.5155558146176661, -0.04353656772145985, -0.09766632673715311, -0.08928683064789177, -0.08576236687635695, 0.10378862439602708, 0.018151998763645986], [0.12849198524464636, 0.2023976248705231, 0.0918009534505457, 0.06575939322317022, -0.35288201635890437, -0.37719191795677, -0.40502399820938517, 0.34611755211041423, -0.19831079998196927, -0.3818425316274019, 0.25322247803817255, -0.5441099579861708, 0.21518457708041705, -0.13925683574408382, 0.29162105598842364, -0.352873314039658], [0.07212762974289294, -0.16907977797817164, -0.051415226485283835, 0.03002217226477424, 0.09529448859523176, 0.18249953120020954, -0.3399544870815953, 0.11248658944014622, -0.07357124056494099, 0.05335261436586932, -0.008113012794897852, -0.0635829472213112, 0.1344804321710564, -0.02408611724159689, 0.22062514266952524, -0.024703679885432643], [0.18680090709920788, 0.09801593488769833, 0.16561702618541746, -0.26553300671435787, -0.02940309075935755, -0.37262090880862087, 0.11452987355654438, 0.19681794766771374, 0.13370667601579636, -0.15043666639836753, 0.24978864323290595, 0.4501548069034237, 0.1260341173502172, -0.17339360366027376, 0.22042372262629484, -0.12564252165044032], [0.018681109780397484, 0.05230987515311896, 0.1716391458051312, -0.05160011493566162, -0.26162733485676204, -0.025740030140396455, 0.10353458829250929, -0.015733963871074376, -0.27141318648037616, 0.5202754790925637, -0.006751078318141747, 0.02315490995359994, 0.0702967075164745, 0.07011768858107262, -0.054504101328731756, -0.23743215948033805], [0.05189476952715348, 0.18797416131938624, 0.052352663244660945, 0.04119586743304969, 0.14698567954950043, -0.0468878883620904, -0.02130064493622813, 0.05678030223609425, -0.22195462864438695, 0.004411780377349735, 0.11507863478321971, -0.06551734535092926, 0.032865664228667386, -0.15080455305840013, 0.09788250277539368, -0.007037654258165985]], "b1": [0.10094138891981645, -20547538413639229e-20, 0.06034109681096273, -0.032923059678034126, 0.35671282808250726, 0.15212783324859958, 0.34670072292453435, 0.1378381309856989, 0.17847950311823088, 0.538292252170764, 0.09567559442785362, 0.22665201160311596, 0.06010692105084212, 0.1637146530010102, 0.11915177708872059, 0.17290202097929408], "w2": [[0.1622615920796555, -1833347286890795e-19], [0.14851022192313182, 0.009358981598808849], [0.028222220559933193, -0.002685616747647035], [-0.06391932059964041, 0.02146703665906838], [-0.31381587669995686, 0.004810611559949322], [-0.24130038890179775, 0.021254306393476304], [-0.30275734546046995, -0.021968944845442318], [0.22421023724672826, -0.010906296929656518], [-0.34484978725462123, -0.027093255149466648], [-0.3597354748685539, 0.017718820104636036], [0.14763437212001865, -0.03825208517248965], [-0.41411684181458935, 0.009478514359967877], [0.19023072038218602, 0.02318310960927258], [-0.23363709835539118, -0.019342993191453606], [0.17688277085297915, 0.022473109753283343], [-0.2979882653055796, -0.014087676882889822]], "b2": [-5.156131497079248, 0.5256820869616649], "calibration": [0.9995041539925207, 0.0475550274381455] }, "preference": { "mean": [0.37061345935066126, 0.6129452174674015, 0.00469283276450512, 0.003987266999212391, 0.0131824535303033, 0.04193193751640851, 0.018924477115603383, 0.04358099238645314, 0.241345685031676, 0.142472714998311, 0.3954262461088239, 0.6525334733525859, 0.4453760829614026, 0.21640631836877666, 0.49334908549925843, 0.5052769755841393, 0.007357404991633319, 0.2501531460575829, 0.15844053557364138, 0.09280651089524809, 0.13179312155421372, 0.1648726699921239, 0.5702284064058808, 0.0064315348833318626, 0.013333385249466295, 0.0055050648963134085], "scale": [0.17382928815790447, 0.4564721239023207, 0.05, 0.05, 0.05, 0.10033087591448607, 0.05, 0.20416094016503133, 0.14960945791975364, 0.14531780616298234, 0.11092097582460611, 0.4761654539201605, 0.1258063007014174, 0.17974017532551267, 0.360199115494629, 0.2968291828885184, 0.46617557325830605, 0.32951836753044017, 0.36515357352871186, 0.2901610973764431, 0.33826571606534306, 0.37106559080812457, 0.21562056782507974, 0.05, 0.05, 0.05], "w1": [[0.20881201805489918, 0.10088276427483045, 0.12779386340931975, -0.14705530955032947, 0.1452522776490206, 0.10440748542018574, -0.20769053328603648, 0.09412567607803787], [-0.009504913203854215, -0.016659679673765637, -0.057088509172979904, -0.039970345231253576, 0.0017947491040368716, -0.038495717447109126, -0.061871114309170964, 0.0883514069345969], [-0.007421802928252638, -0.005311659469870782, -0.050112766398667775, 0.23221456019435674, -0.0218037964713284, -0.021108223705400646, 0.12318830677445683, -0.05525900638558394], [-0.00523193308548247, -0.006335193318971673, -0.036471677967324215, -0.034957760387792976, -0.020521762876242453, -0.003429065580997483, -0.01625437241044523, -0.04353422465628678], [-0.10761797058616268, -0.010736644534727136, 0.031230883501392102, 0.10619501223487304, -0.11936683983732559, -0.07223518783664892, 0.0038834353650593414, -0.14590910917793598], [-0.044510880067862, -0.0031425263927843208, 0.141345476850302, 0.06686372759138583, -0.07015141423249165, -0.05907407323003629, -0.0040508961326525, -0.01447967488837264], [-0.07087797122153412, -0.03563415886091485, -0.002964030664672668, 0.14921511058215103, -0.10818306034971176, -0.10851443186230003, 0.131419953260518, -0.01682505605056425], [-0.08702971061268269, -0.027528514775924766, 0.06176695069084645, -0.08671637469053016, -0.05533533473173072, -0.001202881999805189, 0.03780860152653678, 0.007728641072991557], [-0.21803896397843925, -0.03144778256851092, 0.07735305090909105, 0.016449385782231245, -0.17634832539261042, 0.0263645234556175, 0.11360708501709839, 0.14532134691740636], [0.012494092122300404, 0.0014612049883231983, 0.057386329199071454, 0.016988120933472416, 0.009646199651377313, -0.06416000875459736, -0.013835555092243332, -0.023880618399140012], [0.03701229287938941, -0.017892085449536785, 0.092771563230397, 0.06179616128881263, -0.10024797970865032, -0.028631468904488297, 0.08757729357410592, 0.09806545869789275], [-0.026258443460540952, 0.08009611504878086, 0.11677647061802165, 0.1177949408627368, -0.1557239720295441, 0.12917806408199825, 0.006601958515572149, -0.016072001987535993], [0.0984364600982876, 0.024308918176285756, 0.030507425012068372, 0.018199807232057465, 0.11693885309552571, 0.025975708646972923, 0.028157457087143775, -0.07500882456879737], [-0.11113389125336627, -0.06038043981868031, -0.049828690402602085, -0.03895239350049419, -0.09838638629237668, -0.06403687056961302, -0.03568887562678904, 0.09848579589073565], [-0.0436592650009168, -0.07798198206822195, -0.09263302369683905, -0.022389999862067946, -0.03173159349581965, 0.06785596860569586, -0.05644056949950094, -0.04844396443491757], [0.07174347564729215, 0.008591672887266769, 0.09055900232145396, 0.10495546973901705, -0.08444002119813147, 0.02464618308898094, 0.004986710932984206, -0.03450380757320522], [0.032329234538411994, -0.004444521322311075, 0.02895037520430718, 0.06095396517147169, 0.06630631600645723, -0.026937943523517104, 0.0624245871114903, 0.135454040333858], [-0.06293454606976212, 0.03814038550786729, -0.08085133415558293, -0.08209132235549117, -0.13029946914641818, -0.07515106088331247, 0.027477243386716418, -0.10261123101282836], [-0.009804369264570404, -0.01662615110818434, 0.0531680257698696, -0.026041403757397625, 0.03942876934092168, -0.11259884811975582, -0.0420153852986854, -0.002641283426730801], [-0.009335831831307139, -0.03770655389791684, 0.10537610302518909, 0.05894855534254446, 0.01910435761582449, -0.08211735796671672, 0.054009967168626404, -0.17043005651610374], [0.039820331622829316, -0.02791648218589816, -0.07218568615624271, 0.004312709659847972, 0.024403665661436365, -0.27971313680942217, 0.0571189474170888, -0.21284893126817747], [-7685448936347e-16, -0.0904235624790476, 0.1064098234983023, -0.1781425143889756, 0.0861109684874571, -0.15918252962284224, -0.09800248459393483, -0.05008151361613369], [-0.16041875585044763, 0.04729963504105615, 0.14333060412047952, -0.06042763655659843, -0.16409532277792477, 0.10250175587853128, -0.09214685265847714, 0.07711515600476097], [-0.047668193529855574, 0.007273590789346416, -0.0347347170821454, 0.002223030256693243, -0.015925533315434386, -0.004744401506972839, 0.008985538873291031, -0.03636147345500982], [-0.10448165875625526, 0.004438909383062952, -0.018769554698063493, -0.042908861479822744, -0.05251262752362378, -0.030021926047687733, 0.0066406784539329, -0.03300755757501819], [-0.04645950756389412, 0.005613908688435421, -0.01719038939383474, -0.012327394677084753, -0.022646952255084743, -0.022055658282906197, 0.0073984119723046445, -0.032099330007797904]], "b1": [0.1287593912003583, 0.03856592141477157, -0.02693482815865994, 0.10601391308576455, 0.03223676599820203, 0.06181400873934366, 0.10550119565350925, 0.12633286909296423], "w2": [[-0.23096899504295187], [-0.0755424157695395], [-0.16535683346487648], [0.20396046538254517], [-0.1670589723856488], [-0.22621240763282663], [0.1753500117293148], [-0.24864754172931722]], "b2": [-0.008609476925815793], "limit": 0.8 }, "settings": { "topCandidates": 3, "minimumPrior": 0.08, "priorRatio": 0.25, "minimumMargin": 0.05, "maximumRiskIncrease": 0.015 }, "riskNames": ["honor", "terminal", "dragon", "round-wind", "seat-wind", "unseen", "own-copies", "public-copies", "open-melds", "all-melds", "chows", "pungs", "concealed-size", "river-size", "river-copy", "river-age", "recent-same-suit", "recent-neighbor", "exposed-same-suit", "exposed-honors", "single-suit", "wall", "late", "turn", "flowers", "suit-neighbors", "round", "fan-gap"], "qualityNames": ["shanten", "ukeire", "self-live", "ron-live", "target-value", "target-fan", "target-count", "target-truncated", "pair-count", "honor-count", "max-suit", "closed", "wall", "turn", "round", "rounds-left", "fan-gap", "own-rank", "target-two-draw", "discard-drawn", "discard-honor", "discard-terminal", "unseen-discard", "risk-max", "risk-sum", "risk-fan"] };

function validateCandidateModel(model) {
    if (model.schemaVersion !== 1 || model.featureVersion !== CANDIDATE_FEATURE_VERSION || JSON.stringify(model.riskNames) !== JSON.stringify(RISK_NAMES) || JSON.stringify(model.qualityNames) !== JSON.stringify(QUALITY_NAMES))
        throw Error('Candidate model schema mismatch');
    const check = (n, width, outputs) => {
        const finite = (a) => a.every(v => Number.isFinite(v) && Math.abs(v) < 10000), hidden = n.b1.length;
        if (hidden < 1 || hidden > 64 || n.mean.length !== width || n.scale.length !== width || n.w1.length !== width || n.w2.length !== hidden || n.b2.length !== outputs || !finite(n.mean) || !finite(n.b1) || !finite(n.b2) || n.scale.some(v => !Number.isFinite(v) || v < 1e-6) || n.w1.some(r => r.length !== hidden || !finite(r)) || n.w2.some(r => r.length !== outputs || !finite(r)))
            throw Error('Invalid candidate network');
    };
    check(model.risk, RISK_NAMES.length, 2);
    check(model.preference, QUALITY_NAMES.length, 1);
    const s = model.settings;
    if (model.risk.calibration.length !== 2 || model.risk.calibration.some(v => !Number.isFinite(v)) || model.risk.calibration[0] <= 0 || model.preference.limit <= 0 || model.preference.limit > 1 || !Number.isInteger(s.topCandidates) || s.topCandidates < 1 || s.topCandidates > 3 || ![s.minimumPrior, s.priorRatio, s.minimumMargin, s.maximumRiskIncrease].every(v => Number.isFinite(v) && v >= 0 && v <= 1) || s.maximumRiskIncrease > .05)
        throw Error('Invalid candidate settings');
}
validateCandidateModel(candidateModel);
function densePredict(input, network) {
    if (input.length !== network.mean.length || input.some(v => !Number.isFinite(v)))
        throw Error('Invalid dense features');
    const hidden = [...network.b1];
    for (let i = 0; i < input.length; i++) {
        const x = Math.max(-5, Math.min(5, (input[i] - network.mean[i]) / network.scale[i]));
        for (let j = 0; j < hidden.length; j++)
            hidden[j] += x * network.w1[i][j];
    }
    const output = [...network.b2];
    for (let j = 0; j < hidden.length; j++) {
        const h = Math.max(0, hidden[j]);
        for (let k = 0; k < output.length; k++)
            output[k] += h * network.w2[j][k];
    }
    return output;
}
function predictRiskVector(input, model = candidateModel) {
    const [logit, fan] = densePredict(input, model.risk), c = model.risk.calibration, z = Math.max(-40, Math.min(40, logit * c[0] + c[1]));
    return { probability: 1 / (1 + Math.exp(-z)), conditionalFan: Math.exp(Math.max(Math.log(9), Math.min(Math.log(97), fan * 5))) - 1 };
}
function predictDiscardRisk(o, tile, model = candidateModel) {
    const opponents = [1, 2, 3].map(n => { const opponent = seat(o.seat + n); return { seat: opponent, ...predictRiskVector(riskFeatures(o, tile, opponent), model) }; });
    return { opponents, maximum: Math.max(...opponents.map(p => p.probability)), sum: opponents.reduce((n, p) => n + p.probability, 0), expectedFan: opponents.reduce((n, p) => n + p.probability * p.conditionalFan, 0) };
}

/** Bounded own-draw route coverage. This is not a win probability or an incomplete-hand score. */
function eightFanReachability(o, hand, melds, scorer, flags, discards, depth = 1, maximumStates = 48, maximumScores = 384) {
    if (!Number.isInteger(depth) || depth < 0 || depth > 2 || !Number.isInteger(maximumStates) || maximumStates < 1 || maximumStates > 256 || !Number.isInteger(maximumScores) || maximumScores < 2 || maximumScores > 4096)
        throw Error('Invalid bounded fan search');
    const unseen = unseenCopies(o), cache = handAnalysisCache(scorer), consumed = Array(34).fill(0);
    let states = 0, scoreCalls = 0, truncated = false, bestFan = 0;
    const live = (t) => Math.max(0, unseen[t] - consumed[t]);
    function visit(h, left, river) {
        if (states >= maximumStates) {
            truncated = true;
            return 0;
        }
        states++;
        const a = cache.analyze(h);
        if (a.shanten === 0) {
            let total = 0, qualified = 0;
            for (const t of a.effective) {
                const n = live(t);
                if (!n)
                    continue;
                total += n;
                if (scoreCalls + 2 > maximumScores) {
                    truncated = true;
                    continue;
                }
                scoreCalls += 2;
                const self = scorer.score(h, melds, t, 0, flags(t, true, river), o.roundWind, seat(o.seat - o.dealer)), ron = scorer.score(h, melds, t, 0, flags(t, false, river), o.roundWind, seat(o.seat - o.dealer)), fan = Math.max(self?.fan ?? 0, ron?.fan ?? 0);
                bestFan = Math.max(bestFan, fan);
                if (fan >= 8)
                    qualified += n;
            }
            return total ? qualified / total : 0;
        }
        if (left <= 0 || a.shanten > left)
            return 0;
        const draws = a.effective.filter(t => live(t) > 0), total = draws.reduce((n, t) => n + live(t), 0);
        let support = 0;
        for (const t of draws) {
            const n = live(t);
            consumed[t]++;
            const drawn = [...h, t].sort((a, b) => a - b), choices = [...new Set(drawn)].map(discard => { const next = [...drawn]; next.splice(next.indexOf(discard), 1); const analysis = cache.analyze(next); return { discard, hand: next, shanten: analysis.shanten, ukeire: analysis.effective.reduce((s, t) => s + live(t), 0) }; }).filter(c => c.shanten < a.shanten).sort((a, b) => a.shanten - b.shanten || b.ukeire - a.ukeire || a.discard - b.discard);
            // One-shanten leaves are all examined; deeper paths use a deterministic four-state beam.
            const limit = left > 1 ? 4 : choices.length;
            let best = 0;
            for (const c of choices.slice(0, limit)) {
                best = Math.max(best, visit(c.hand, left - 1, [...river, c.discard]));
                if (best === 1)
                    break;
            }
            support += n * best;
            consumed[t]--;
            if (states >= maximumStates || scoreCalls >= maximumScores) {
                truncated = true;
                break;
            }
        }
        return total ? support / total : 0;
    }
    const support = visit([...hand], Math.max(0, Math.min(2, depth)), discards);
    return { support, bestFan, states, scoreCalls, truncated, depth };
}
/** Exact marginal expectation over available nonflower supplements; flowers trigger another supplement. */
function kongReplacement(o, hand, melds, scorer, flags, bestDiscard) {
    const unseen = unseenCopies(o), total = unseen.reduce((a, b) => a + b, 0), result = { value: 0, shanten: 0, ukeire: 0, legalWaits: 0, winProbability: 0, winFan: 0, branches: 0, exhausted: false };
    if (!total || o.wallRemaining <= 0)
        throw Error('Kong has no possible supplement');
    if (o.wallRemaining <= 8 - o.players.reduce((n, p) => n + p.flowers.length, 0)) {
        result.exhausted = true;
        result.shanten = handAnalysisCache(scorer).analyze(hand).shanten;
        return result;
    }
    unseen.forEach((count, tile) => {
        if (!count)
            return;
        result.branches++;
        const weight = count / total, win = scorer.score(hand, melds, tile, 0, flags(tile, true, [], true), o.roundWind, seat(o.seat - o.dealer));
        if (win && win.fan >= 8) {
            result.winProbability += weight;
            result.winFan += weight * win.fan;
            result.value += weight * (40 + 4 * Math.log1p(win.fan / 8));
            result.shanten -= weight;
            result.legalWaits += weight;
            return;
        }
        const c = bestDiscard([...hand, tile].sort((a, b) => a - b), tile);
        result.value += weight * c.value;
        result.shanten += weight * c.shanten;
        result.ukeire += weight * c.ukeire;
        result.legalWaits += weight * c.legalWaits;
    });
    return result;
}
/** Added kongs can be robbed. Public impossibility is exact; the remaining hazard is a heuristic estimate. */
function robKongHazard(o, tile) {
    const unseen = unseenCopies(o), possible = o.players.map((p, i) => i !== o.seat && !cannotComplete(tile, p.melds.length, unseen)), risk = predictDiscardRisk(o, tile);
    let probability = 0, expectedFan = 0;
    for (const r of risk.opponents) {
        if (!possible[r.seat])
            continue;
        const p = o.players[r.seat], floor = Math.min(.2, .01 + .015 * p.melds.length + .002 * Math.max(0, p.river.length - 6)), hazard = Math.max(r.probability, floor);
        probability += hazard;
        expectedFan += hazard * (Math.max(8, r.conditionalFan) + 8);
    }
    return { possible: possible.some(Boolean), probability: Math.min(1, probability), expectedFan, penalty: .5 * expectedFan, interpretation: 'public structural bound plus conservative rob-kong hazard; not calibrated rob probability' };
}
/** Retain the established near-ready shape prior for every candidate, including unsearched ones. */
function fanRoutePrior(shanten) { return shanten === 1 ? -6 : shanten === 2 ? -2 : 0; }
/** Partial search only earns found support. Truncation cannot erase the common shape prior. */
function fanRouteAdjustment(route, shanten = 0) { if (!Number.isFinite(route.support) || route.support < 0 || route.support > 1)
    throw Error('Invalid route support'); return (4 - fanRoutePrior(shanten)) * route.support; }

const without = (hand, tile) => { const next = [...hand]; next.splice(next.indexOf(tile), 1); return next; };
const DEFAULT_TACTICS = Object.freeze({ replacement: true, robKong: true, fanRoute: true });
/** Exact shanten for all MCR hand forms, live ukeire, score-gated waits, two-ply efficiency and public-information defense. */
function decide(o, scorer, depth = 2, candidateLimit = 8) { return decidePolicy(o, scorer, depth, candidateLimit); }
function decidePolicy(o, scorer, depth, candidateLimit, experimental, tactics = DEFAULT_TACTICS) {
    const started = performance.now(), hu = o.legalActions.find(a => a.type === 'hu');
    if (hu)
        return { action: hu, candidates: [], explanation: '满足 8 番，立即和牌', elapsedMs: performance.now() - started };
    const mine = o.players[o.seat], melds = mine.melds;
    const visible = Array(34).fill(0);
    for (const t of o.hand)
        visible[t]++;
    for (const p of o.players) {
        for (const t of p.river)
            visible[t]++;
        for (const m of p.melds)
            for (const t of m.tiles)
                if (t !== null)
                    visible[t]++;
    }
    const available = (t, drawn = null) => Math.max(0, 4 - visible[t] - +(drawn === t));
    const publicVisible = Array(34).fill(0);
    for (const p of o.players) {
        for (const t of p.river)
            publicVisible[t]++;
        for (const m of p.melds)
            if (!m.concealed)
                for (const t of m.tiles)
                    if (t !== null)
                        publicVisible[t]++;
    }
    function flags(tile, self, sets, discards, kong = false) {
        let exposed = publicVisible[tile];
        for (const m of melds)
            if (!m.concealed)
                exposed -= m.tiles.filter(t => t === tile).length;
        for (const m of sets)
            if (!m.concealed)
                exposed += m.tiles.filter(t => t === tile).length;
        if (o.phase === 'response' && sets.length > melds.length && o.last?.tile === tile)
            exposed--;
        exposed += discards.filter(t => t === tile).length;
        return +self | (exposed === 3 ? 2 : 0) | (kong && self ? 4 : 0);
    }
    const shared = handAnalysisCache(scorer), cache = new Map();
    const analyze = (h) => { const key = h.join(','); let a = cache.get(key); if (!a) {
        a = shared.analyze(h);
        cache.set(key, a);
    } return a; };
    function potential(hand, sets) {
        const tiles = [...hand, ...sets.flatMap(m => m.tiles)], suits = [0, 0, 0], counts = Array(34).fill(0);
        let honors = 0;
        for (const t of tiles) {
            counts[t]++;
            if (t < 27)
                suits[Math.floor(t / 9)]++;
            else
                honors++;
        }
        const maxSuit = Math.max(...suits), groups = counts.filter(n => n >= 2).length;
        let p = Math.max(0, maxSuit + honors - 8) * .55 + groups * .18;
        for (const t of [31, 32, 33, 27 + o.roundWind, 27 + seat(o.seat - o.dealer)])
            p += Math.max(0, counts[t] - 1) * .55;
        for (let rank = 0; rank < 7; rank++) {
            let mixed = 0;
            for (let suit = 0; suit < 3; suit++)
                for (let d = 0; d < 3; d++)
                    mixed += Math.min(1, counts[suit * 9 + rank + d]);
            p = Math.max(p, mixed * .35);
        }
        for (let suit = 0; suit < 3; suit++)
            p = Math.max(p, counts.slice(suit * 9, suit * 9 + 9).filter(Boolean).length * .4);
        if (sets.every(m => m.concealed))
            p += 1.1;
        return p;
    }
    function risk(tile) {
        let total = 0;
        o.players.forEach((p, i) => {
            if (i === o.seat)
                return;
            const pressure = Math.max(0, p.melds.filter(m => !m.concealed).length - 1) * .75 + Math.max(0, p.river.length - 8) * .08;
            if (!pressure)
                return;
            // Discarded tiles are a soft signal only: MCR has no riichi-style furiten.
            let danger = tile >= 27 ? .45 : tile % 9 === 0 || tile % 9 === 8 ? .7 : 1;
            const unseen = available(tile);
            // Keep the original weights by default; fix only the zero-copy sequence oversight.
            let sequences = 0, capacity = unseen / 4;
            if (tile < 27 && (unseen === 0))
                for (let start = Math.max(0, tile % 9 - 2); start <= Math.min(6, tile % 9); start++) {
                    const others = [0, 1, 2].map(d => Math.floor(tile / 9) * 9 + start + d).filter(t => t !== tile);
                    if (others.every(t => available(t) > 0)) {
                        sequences++;
                    }
                }
            if (!capacity && sequences)
                capacity = .25;
            danger *= capacity;
            if (p.river.includes(tile))
                danger *= .55;
            const openSuits = p.melds.flatMap(m => m.tiles).filter((t) => t !== null && t < 27).map(t => Math.floor(t / 9));
            if (openSuits.length && new Set(openSuits).size === 1 && (tile >= 27 || Math.floor(tile / 9) === openSuits[0]))
                danger *= 1.6;
            total += danger * pressure;
        });
        return total;
    }
    function metric(hand, sets, action, discards = [], drawn = null) {
        const a = analyze(hand), live = a.effective.filter(t => available(t, drawn) > 0);
        let ukeire = live.reduce((n, t) => n + available(t, drawn), 0), legalWaits = 0, fanValue = 0;
        if (a.shanten === 0) {
            ukeire = 0;
            for (const t of live) {
                const self = scorer.score(hand, sets, t, 0, flags(t, true, sets, discards, action.type.includes('kong')), o.roundWind, seat(o.seat - o.dealer));
                const ron = scorer.score(hand, sets, t, 0, flags(t, false, sets, discards), o.roundWind, seat(o.seat - o.dealer));
                const canSelf = !!self && self.fan >= 8, canRon = !!ron && ron.fan >= 8;
                if (canSelf || canRon) {
                    const weight = available(t, drawn) * (+canSelf + .5 * +canRon);
                    ukeire += weight;
                    fanValue += weight * Math.max(canSelf ? self.fan : 0, canRon ? ron.fan : 0);
                    legalWaits++;
                }
            }
        }
        const danger = action.type === 'discard' ? risk(action.tile) : 0;
        const deadWait = a.shanten === 0 && legalWaits === 0;
        // Reference structure helps preserve a route to eight fan; it is never used as official scoring.
        const reference = 0;
        const fanBonus = 0;
        const value = -a.shanten * 24 + Math.log1p(ukeire) * 4 + potential(hand, sets) * 1.6 - danger * (a.shanten >= 2 ? 5 : 2) - (deadWait ? 30 : 0) + Math.min(8, reference) * .35 + (0) + fanBonus;
        return { action, value, shanten: a.shanten, ukeire, legalWaits, risk: danger };
    }
    const discards = (hand, sets, previous = [], drawn = null) => [...new Set(hand)].map(tile => metric(without(hand, tile), sets, { type: 'discard', tile }, [...previous, tile], drawn)).sort((a, b) => b.value - a.value || a.action.tile - b.action.tile);
    let candidates;
    if (o.phase === 'turn') {
        candidates = discards(o.hand, melds);
        if (depth >= 2)
            for (const c of candidates.slice(0, 3)) {
                const hand = without(o.hand, c.action.tile), a = analyze(hand);
                if (a.shanten <= 0)
                    continue;
                let future = 0, weight = 0;
                for (const t of a.effective) {
                    const n = available(t);
                    if (!n)
                        continue;
                    const drawn = [...hand, t].sort((x, y) => x - y), best = discards(drawn, melds, [c.action.tile], t)[0];
                    future += n * (best.value - c.value);
                    weight += n;
                }
                const pool = visible.reduce((n, count) => n + 4 - count, 0);
                if (weight && pool)
                    c.value += future / weight * .18;
            }
        for (const a of o.legalActions.filter(a => a.type === 'concealed-kong' || a.type === 'add-kong')) {
            const h = [...o.hand], sets = structuredClone(melds);
            const n = a.type === 'concealed-kong' ? 4 : 1;
            for (let i = 0; i < n; i++)
                h.splice(h.indexOf(a.tile), 1);
            if (n === 4)
                sets.push({ kind: 'kong', tiles: Array(4).fill(a.tile), from: o.seat, concealed: true, promoted: false });
            else {
                const m = sets.find(m => m.kind === 'pung' && m.tiles[0] === a.tile);
                m.kind = 'kong';
                m.tiles.push(a.tile);
                m.promoted = true;
            }
            const c = metric(h, sets, a);
            {
                if (tactics.replacement) {
                    c.kong = kongReplacement(o, h, sets, scorer, (t, self, river, kong) => flags(t, self, sets, river, kong), (hand, drawn) => discards(hand, sets, [], drawn)[0]);
                    c.value = c.kong.value;
                }
                else
                    c.value += 2;
                if (tactics.robKong && a.type === 'add-kong') {
                    c.robKong = robKongHazard(o, a.tile);
                    c.risk = c.robKong.probability;
                    c.value -= c.robKong.penalty;
                }
            }
            candidates.push(c);
        }
    }
    else {
        const pass = metric(o.hand, melds, { type: 'pass' });
        candidates = [pass];
        for (const a of o.legalActions.filter(a => ['chow', 'pung', 'kong'].includes(a.type))) {
            const h = [...o.hand], tiles = a.tiles ?? Array(a.type === 'kong' ? 4 : 3).fill(a.tile);
            const need = without(tiles, a.tile);
            for (const t of need)
                h.splice(h.indexOf(t), 1);
            const sets = [...melds, { kind: a.type, tiles, from: o.last.seat, concealed: false, promoted: false }];
            const best = a.type === 'kong' ? null : discards(h, sets)[0], c = a.type === 'kong' ? metric(h, sets, a) : { ...best, action: a, followUpDiscard: best.action.tile };
            if (tactics.replacement && a.type === 'kong') {
                c.kong = kongReplacement(o, h, sets, scorer, (t, self, river, kong) => flags(t, self, sets, river, kong), (hand, drawn) => discards(hand, sets, [], drawn)[0]);
                c.value = c.kong.value;
            }
            c.value -= melds.every(m => m.concealed) ? 2.8 : .4;
            if (c.shanten === 0 && c.legalWaits === 0)
                c.value -= 12;
            candidates.push(c);
        }
    }
    candidates.sort((a, b) => b.value - a.value || (a.action.tile ?? -1) - (b.action.tile ?? -1));
    if (tactics.fanRoute && o.wallRemaining > 0) {
        const eligible = (c) => c.shanten >= 1 && c.shanten <= Math.min(depth, 2) && !['kong', 'concealed-kong', 'add-kong'].includes(c.action.type);
        // Apply the same reference prior before pruning; budget state never changes it.
        for (const c of candidates)
            if (eligible(c))
                c.value += fanRoutePrior(c.shanten);
        candidates.sort((a, b) => b.value - a.value || (a.action.tile ?? -1) - (b.action.tile ?? -1));
        const review = (c) => {
            let hand = [...o.hand], sets = melds;
            if (c.action.type === 'discard')
                hand = without(hand, c.action.tile);
            else if (c.action.type === 'chow' || c.action.type === 'pung') {
                const tiles = c.action.tiles ?? Array(3).fill(c.action.tile), need = without(tiles, c.action.tile);
                need.forEach(t => hand = without(hand, t));
                sets = [...melds, { kind: c.action.type, tiles, from: o.last.seat, concealed: false, promoted: false }];
                hand = without(hand, c.followUpDiscard);
            }
            const river = c.action.type === 'discard' ? [c.action.tile] : c.followUpDiscard === undefined ? [] : [c.followUpDiscard];
            c.fanReachability = eightFanReachability(o, hand, sets, scorer, (t, self, discards) => flags(t, self, sets, discards), river, Math.min(depth, 2));
            c.value += fanRouteAdjustment(c.fanReachability, c.shanten);
        };
        for (const c of candidates.filter(eligible).slice(0, 3))
            review(c);
        candidates.sort((a, b) => b.value - a.value || (a.action.tile ?? -1) - (b.action.tile ?? -1));
        // Positive-only route bonuses make this final review bounded to one extra candidate.
        const top = candidates[0];
        if (top && eligible(top) && !top.fanReachability)
            review(top);
    }
    const safe = candidates[0] ? lastTileAlternative(o, candidates[0].action, candidates.map(c => c.action)) : null;
    if (safe) {
        const index = candidates.findIndex(c => c.action.type === 'discard' && c.action.tile === safe.tile);
        candidates.unshift(...candidates.splice(index, 1));
    }
    const best = candidates[0];
    if (!best)
        throw new Error('No legal decision available');
    return { action: best.action, candidates: candidates.slice(0, Math.max(1, Math.min(128, candidateLimit))), explanation: safe ? '末张防守 · 牌墙已空且不能胡牌，改打可确认不会放铳的牌' : best.kong ? `杠后补牌参考 · 可胡补牌比例 ${Math.round(best.kong.winProbability * 100)}%${best.robKong?.possible ? ' · 已计入抢杠风险' : ''}` : `${best.shanten === 0 ? '听牌' : best.shanten + ' 向听'} · 有效进张 ${Math.round(best.ukeire)} · ${best.fanReachability ? '八番路径参考 ' + Math.round(best.fanReachability.support * 100) + '%' : best.legalWaits ? '满足起胡' : '兼顾番型与安全'}`, elapsedMs: performance.now() - started };
}

/** Whitelist one seat's observation. Spectator faces, wall order and past private hands never cross this boundary. */
function coachingObservation(o) {
    if (o.protocol !== 'haiyue.mcr/1' || o.players.length !== 4 || !Number.isInteger(o.seat) || o.seat < 0 || o.seat > 3)
        throw Error('分析观测无效');
    if (!o.hand.length || o.hand.length > 14 || o.hand.some(t => !Number.isInteger(t) || t < 0 || t > 33) || o.players[o.seat].melds.some(m => m.tiles.some(t => t === null || !Number.isInteger(t) || t < 0 || t > 33)))
        throw Error('分析手牌无效');
    return { protocol: o.protocol, revision: o.revision, seat: o.seat, handIndex: o.handIndex, roundWind: o.roundWind, dealer: o.dealer, turn: o.turn, phase: o.phase, wallRemaining: o.wallRemaining,
        hand: [...o.hand], drawn: o.drawn, replacement: o.replacement, last: o.last ? { seat: o.last.seat, tile: o.last.tile, robKong: o.last.robKong } : null,
        legalActions: o.legalActions.map(a => ({ type: a.type, ...(a.tile === undefined ? {} : { tile: a.tile }), ...(a.tiles ? { tiles: [...a.tiles] } : {}) })),
        players: o.players.map((p, i) => ({ name: p.name, handCount: p.handCount, flowers: [...p.flowers], river: [...p.river], score: p.score, fan: p.fan, wins: p.wins,
            melds: p.melds.map(m => ({ kind: m.kind, from: m.from, concealed: m.concealed, promoted: m.promoted, tiles: i !== o.seat && m.concealed ? m.tiles.map(() => null) : [...m.tiles] })) })),
        events: o.events.map(e => { const hidden = e.seat !== o.seat && ['concealed-kong', 'draw'].includes(e.type); return { index: e.index, hand: e.hand, type: e.type, seat: e.seat, text: hidden ? (e.type === 'draw' ? '摸牌' : '暗杠') : e.text, ...(e.tile === undefined || hidden ? {} : { tile: e.tile }), ...(e.tiles && !hidden ? { tiles: [...e.tiles] } : {}) }; }),
        results: o.results.map(r => ({ hand: r.hand, winner: r.winner, from: r.from, selfDrawn: r.selfDrawn, deltas: [...r.deltas], hands: [], melds: [], win: r.win ? { fan: r.win.fan, flowers: r.win.flowers, total: r.win.total, items: r.win.items.map(f => ({ id: f.id, name: f.name, value: f.value, count: f.count })) } : null })) };
}
function positionKey(o) {
    return JSON.stringify([o.seat, o.handIndex, o.roundWind, o.dealer, o.phase, o.turn, o.wallRemaining, o.hand, o.drawn, o.replacement, o.last,
        o.legalActions.map(actionKey).sort(), o.players.map(p => [p.handCount, p.melds.map(m => [m.kind, m.concealed, m.promoted, m.concealed && p !== o.players[o.seat] ? null : m.tiles]), p.river, p.flowers.length])]);
}
function visibleCounts(o) {
    const known = Array(34).fill(0);
    for (const t of o.hand)
        known[t]++;
    o.players.forEach((p, i) => { for (const t of p.river)
        known[t]++; for (const m of p.melds)
        if (i === o.seat || !m.concealed)
            for (const t of m.tiles)
                if (t !== null)
                    known[t]++; });
    if (known.some(n => n > 4 || n < 0))
        throw Error('公开牌张数不守恒');
    return known;
}
function publicCounts(o) {
    const counts = Array(34).fill(0);
    for (const p of o.players) {
        for (const t of p.river)
            counts[t]++;
        for (const m of p.melds)
            if (!m.concealed)
                for (const t of m.tiles)
                    if (t !== null)
                        counts[t]++;
    }
    return counts;
}
/** Transfer a called discard into the new meld once, then expose the planned discard. */
function actionPublicCounts(o, action, melds, followUpDiscard) {
    const counts = publicCounts(o);
    for (const m of o.players[o.seat].melds)
        if (!m.concealed)
            for (const t of m.tiles)
                if (t !== null)
                    counts[t]--;
    for (const m of melds)
        if (!m.concealed)
            for (const t of m.tiles)
                counts[t]++;
    if (['chow', 'pung', 'kong'].includes(action.type))
        counts[action.tile]--;
    const discard = action.type === 'discard' ? action.tile : followUpDiscard;
    if (discard !== null)
        counts[discard]++;
    return counts;
}
function forecastFlags(o, tile, self, kong = false, exposed = publicCounts(o)) {
    return +self | (exposed[tile] === 3 ? 2 : 0) | (kong && self ? 4 : 0);
}
function forecastHorizon(o, action, limit) {
    const wall = Math.max(0, o.wallRemaining);
    let count;
    if (action?.type.includes('kong'))
        count = wall ? 1 + Math.floor((wall - 1) / 4) : 0;
    else if (action && ['discard', 'chow', 'pung'].includes(action.type))
        count = Math.floor(wall / 4);
    else {
        const next = o.phase === 'response' && o.last ? (o.last.robKong ? o.last.seat : seat(o.last.seat + 1)) : seat(o.turn + 1), distance = seat(o.seat - next);
        count = wall > distance ? 1 + Math.floor((wall - distance - 1) / 4) : 0;
    }
    return Math.max(0, Math.min(limit, count));
}
const clamp = (n) => Math.max(0, Math.min(100, Math.round(n)));
function readOpponents(o, known = visibleCounts(o)) {
    return o.players.flatMap((p, i) => {
        if (i === o.seat)
            return [];
        const who = i, exposed = p.melds.filter(m => !m.concealed), tiles = exposed.flatMap(m => m.tiles.filter((t) => t !== null)), suits = [...new Set(tiles.filter(t => t < 27).map(t => Math.floor(t / 9)))], chows = exposed.filter(m => m.kind === 'chow'), pungs = exposed.filter(m => m.kind !== 'chow');
        const patterns = [], evidence = [], knownFan = [];
        if (exposed.length)
            evidence.push(`${exposed.length}组明副露，暗手${p.handCount}张`);
        else
            evidence.push('未见明副露，暗手牌型尚不明确');
        if (p.melds.length === 4)
            evidence.push('四组面子已公开结构；若够番，可能单钓');
        if (suits.length === 1 && exposed.length >= 2) {
            const honor = tiles.some(t => t >= 27), name = honor ? '混一色' : '清一色 / 混一色';
            patterns.push({ name, confidence: exposed.length >= 3 ? '强' : '中', reason: `明副露的数牌均为${['万', '条', '筒'][suits[0]]}` });
        }
        if (!chows.length && pungs.length >= 2)
            patterns.push({ name: '碰碰和', confidence: pungs.length >= 3 ? '强' : '中', reason: `已有${pungs.length}组明刻或杠；仍需看其余面子和番数` });
        if (chows.length)
            evidence.push('已有顺子，排除碰碰和、七对等路线');
        for (const m of pungs) {
            const t = m.tiles[0];
            if (t === null || t === undefined)
                continue;
            if (t >= 31)
                knownFan.push(`箭刻 ${TILE_NAMES[t]}`);
            if (t === 27 + o.roundWind)
                knownFan.push('圈风刻');
            if (t === 27 + seat(i - o.dealer))
                knownFan.push('门风刻');
        }
        for (let rank = 0; rank < 7; rank++)
            if ([0, 1, 2].every(suit => chows.some(m => m.tiles[0] === suit * 9 + rank)))
                knownFan.push('三色三同顺 8番');
        for (let suit = 0; suit < 3; suit++)
            if ([0, 3, 6].every(rank => chows.some(m => m.tiles[0] === suit * 9 + rank)))
                knownFan.push('清龙 16番');
        const history = o.events.filter(e => e.type === 'discard' && e.seat === i).map(e => e.tile).filter(t => t !== undefined);
        if (!p.melds.length && history.length >= 7 && history.filter(t => t < 27 && t % 9 > 0 && t % 9 < 8).length / history.length >= .85)
            patterns.push({ name: '幺九类和型', confidence: '弱', reason: '多次舍出中张，需留意幺九和字牌；也可能只是普通拆牌' });
        if (!exposed.length && history.length >= 6) {
            const discardedSuits = [0, 1, 2].map(s => history.filter(t => t < 27 && Math.floor(t / 9) === s).length), max = Math.max(...discardedSuits);
            if (max / history.length >= .65)
                patterns.push({ name: '缺一门倾向', confidence: '弱', reason: `舍牌集中于${['万', '条', '筒'][discardedSuits.indexOf(max)]}，仅是整理花色的弱信号` });
        }
        if (!patterns.length)
            patterns.push({ name: !p.melds.length ? '门清手 / 七对等尚难区分' : '尚难定位', confidence: '弱', reason: '弃牌只能提供倾向，无法据此确定暗手或听牌' });
        const dragonTypes = new Set(pungs.map(m => m.tiles[0]).filter(t => t !== null && t !== undefined && t >= 31)), windTypes = new Set(pungs.map(m => m.tiles[0]).filter(t => t !== null && t !== undefined && t >= 27 && t <= 30));
        if (dragonTypes.size === 3) {
            for (let n = knownFan.length - 1; n >= 0; n--)
                if (knownFan[n].includes('箭刻'))
                    knownFan.splice(n, 1);
            knownFan.push('大三元 88番');
        }
        if (windTypes.size === 4) {
            for (let n = knownFan.length - 1; n >= 0; n--)
                if (['圈风刻', '门风刻'].includes(knownFan[n]))
                    knownFan.splice(n, 1);
            knownFan.push('大四喜 88番');
        }
        const recent = o.events.filter(e => e.type === 'discard' && e.seat === i).slice(-4).map(e => e.tile);
        if (recent.length >= 3 && recent.every(t => t >= 27))
            evidence.push('最近主要舍出字牌，可能整理数牌面子');
        const pressure = clamp(12 + p.melds.length * 13 + Math.min(16, p.river.length * .8) + Math.max(0, 65 - o.wallRemaining) * .3 + (knownFan.some(f => f.includes('8番') || f.includes('16番') || f.includes('88番')) ? 12 : 0));
        const read = { seat: who, wind: WINDS[seat(i - o.dealer)], pressure, level: pressure >= 62 ? '高' : pressure >= 37 ? '中' : '低', evidence, patterns, watch: [], knownFan };
        read.watch = Array.from({ length: 34 }, (_, tile) => ({ tile, score: dangerAgainst(o, tile, read, known).score })).sort((a, b) => b.score - a.score || a.tile - b.tile).slice(0, 4).map(v => v.tile);
        return [read];
    });
}
function dangerAgainst(o, tile, read, known) {
    const p = o.players[read.seat], unseen = known.map(n => Math.max(0, 4 - n)), reasons = [];
    let shapes = unseen[tile] >= 2 ? .35 : unseen[tile] >= 1 ? .18 : .08;
    if (tile < 27) {
        let sequences = 0;
        for (let start = Math.max(0, tile % 9 - 2); start <= Math.min(6, tile % 9); start++) {
            const others = [0, 1, 2].map(d => Math.floor(tile / 9) * 9 + start + d).filter(t => t !== tile);
            if (others.every(t => unseen[t] > 0))
                sequences++;
        }
        shapes += sequences * .24;
        if (!sequences)
            reasons.push('相关顺子搭子受可见牌限制');
    }
    let value = (18 + read.pressure * .75) * Math.min(1.35, shapes + .2);
    const exposed = p.melds.filter(m => !m.concealed).flatMap(m => m.tiles.filter((t) => t !== null)), suits = [...new Set(exposed.filter(t => t < 27).map(t => Math.floor(t / 9)))];
    if (suits.length === 1 && p.melds.filter(m => !m.concealed).length >= 2) {
        if (tile >= 27 || Math.floor(tile / 9) === suits[0]) {
            value *= 1.5;
            reasons.push('符合其同花副露或字牌路线');
        }
        else {
            value *= .72;
            reasons.push('与其明示花色不一致，仅降低相对风险');
        }
    }
    if (tile >= 27 && (tile >= 31 || tile === 27 + o.roundWind || tile === 27 + seat(read.seat - o.dealer)) && unseen[tile] >= 1) {
        value *= 1.18;
        reasons.push('可能补足箭刻或风刻番数');
    }
    if (read.patterns.some(r => r.name === '幺九类和型') && (tile >= 27 || tile % 9 === 0 || tile % 9 === 8)) {
        value *= 1.18;
        reasons.push('连续舍中张可能保留幺九字牌，但信号较弱');
    }
    if (p.river.includes(tile)) {
        value *= .8;
        reasons.push('其弃过此牌仅为弱信号；国标没有振听保护');
    }
    if (tile < 27 && unseen[tile] === 0)
        reasons.push('同牌虽已见全，仍可能被用作顺子和张');
    if (!reasons.length)
        reasons.push(tile < 27 ? '中张搭子较灵活，结合副露和局面判断' : '字牌风险取决于其对子及特殊和型');
    return { seat: read.seat, score: Math.max(1, clamp(value)), reasons };
}
function tileDanger(o, tile, opponents = readOpponents(o), known = visibleCounts(o)) {
    const reads = opponents.map(r => dangerAgainst(o, tile, r, known)).sort((a, b) => b.score - a.score || a.seat - b.seat);
    return { tile, score: clamp((reads[0]?.score ?? 0) + (reads[1]?.score ?? 0) * .2 + (reads[2]?.score ?? 0) * .1), opponents: reads };
}
function remove(hand, tile) { const i = hand.indexOf(tile); if (i < 0)
    throw Error('分析动作缺少手牌'); hand.splice(i, 1); }
/** Counterfactual state after the action and, for chow/pung, its best follow-up discard. */
function prepareAction(o, a, scorer) {
    const hand = [...o.hand], melds = structuredClone(o.players[o.seat].melds);
    let followUpDiscard = null;
    if (a.type === 'discard')
        remove(hand, a.tile);
    else if (a.type === 'chow' || a.type === 'pung' || a.type === 'kong') {
        const tiles = a.tiles ? [...a.tiles] : Array(a.type === 'kong' ? 4 : 3).fill(a.tile), need = [...tiles];
        remove(need, a.tile);
        need.forEach(t => remove(hand, t));
        melds.push({ kind: a.type, tiles, from: o.last.seat, concealed: false, promoted: false });
    }
    else if (a.type === 'concealed-kong') {
        for (let i = 0; i < 4; i++)
            remove(hand, a.tile);
        melds.push({ kind: 'kong', tiles: Array(4).fill(a.tile), from: o.seat, concealed: true, promoted: false });
    }
    else if (a.type === 'add-kong') {
        remove(hand, a.tile);
        const m = melds.find(m => m.kind === 'pung' && m.tiles[0] === a.tile);
        if (!m)
            throw Error('分析加杠缺少碰牌');
        m.kind = 'kong';
        m.tiles.push(a.tile);
        m.promoted = true;
    }
    if (hand.length % 3 === 2) {
        let best = Infinity;
        for (const t of [...new Set(hand)]) {
            const h = [...hand];
            remove(h, t);
            const n = scorer.shanten(h);
            if (n < best) {
                best = n;
                followUpDiscard = t;
            }
        }
        if (followUpDiscard !== null)
            remove(hand, followUpDiscard);
    }
    return { hand: hand.sort((a, b) => a - b), melds, followUpDiscard };
}
function fanRoutes(hand, melds, o, known, scorer) {
    const counts = Array(34).fill(0);
    hand.forEach(t => counts[t]++);
    const all = [...hand, ...melds.flatMap(m => m.tiles)], openSuits = new Set(melds.flatMap(m => m.tiles).filter(t => t < 27).map(t => Math.floor(t / 9))), routes = [];
    const add = (name, score, evidence, needs = [], keyRequired = needs.length) => { const f = scorer.catalog.find(f => f.name === name); if (f && score >= 35 && needs.filter(t => known[t] < 4).length >= keyRequired)
        routes.push({ name, fan: f.value, fit: score >= 68 ? '优先' : '备选', score: clamp(score), evidence, needs: [...new Set(needs)], keyRequired, keyProbability: null }); };
    const closed = melds.every(m => m.concealed), pairCount = counts.reduce((n, c) => n + Math.floor(c / 2), 0);
    if (!melds.length && pairCount >= 3)
        add('七对', 34 + pairCount * 8, `已有${pairCount}对，保持不副露；七对为24番`, counts.flatMap((c, t) => c % 2 === 1 ? [t] : []), 7 - pairCount);
    for (let suit = 0; suit < 3; suit++) {
        if ([...openSuits].some(s => s !== suit))
            continue;
        const suited = all.filter(t => t < 27 && Math.floor(t / 9) === suit).length, honors = all.filter(t => t >= 27).length;
        if (!melds.some(m => m.tiles.some(t => t >= 27)))
            add('清一色', suited * 6 - 7 * (all.length - suited), `${suited}张${['万', '条', '筒'][suit]}；成和后清一色24番，先看进张是否足够`);
        if (honors)
            add('混一色', (suited + honors) * 5 - 7 * (all.length - suited - honors), `${suited}张同花数牌、${honors}张字牌；混一色6番${closed ? '可结合门前清2番' : '需另补风刻、箭刻等番数'}`);
    }
    if (!melds.some(m => m.kind === 'chow')) {
        const pungs = melds.length + counts.filter(c => c >= 3).length;
        if (pungs >= 1 || pairCount >= 3)
            add('碰碰和', 30 + pungs * 13 + pairCount * 5, `已有${pungs}组刻杠结构、${pairCount}对；碰碰和6番${closed ? '可保门清补番' : '本身不足8番，须保留补番条件'}`);
    }
    const sequenceRoute = (name, groups) => {
        const matched = new Set();
        melds.forEach(m => { const i = groups.findIndex(g => m.kind === 'chow' && g.join() === m.tiles.join()); if (i >= 0)
            matched.add(i); });
        if (groups.length - matched.size > 4 - melds.length)
            return;
        const need = groups.flatMap((g, i) => matched.has(i) ? [] : g.filter(t => counts[t] === 0)), have = 9 - need.length;
        add(name, have * 10 - need.length * 6, `已有${have}/9种关键牌${need.length ? '，待补' + need.slice(0, 4).map(t => TILE_NAMES[t]).join('、') : '，尽量保留对应顺子'}；最终仍须完整成和`, need);
    };
    for (let start = 0; start < 7; start++)
        sequenceRoute('三色三同顺', [0, 1, 2].map(s => [s * 9 + start, s * 9 + start + 1, s * 9 + start + 2]));
    for (let suit = 0; suit < 3; suit++)
        sequenceRoute('清龙', [0, 3, 6].map(n => [suit * 9 + n, suit * 9 + n + 1, suit * 9 + n + 2]));
    const categories = new Set(all.map(t => t < 27 ? Math.floor(t / 9) : t < 31 ? 3 : 4));
    if (categories.size === 5)
        add('五门齐', closed ? 78 : 60, `三门数牌、风牌和箭牌齐备；五门齐6番${closed ? '可结合门前清2番' : '仍需其他番种补足8番'}`);
    return routes.sort((a, b) => b.score - a.score || b.fan - a.fan).filter((r, i, rs) => rs.findIndex(v => v.name === r.name) === i).slice(0, 4);
}
function baseReport(o, scorer, options) {
    const start = performance.now(), key = positionKey(o), known = visibleCounts(o), opponents = readOpponents(o, known), danger = [...new Set(o.hand)].map(t => tileDanger(o, t, opponents, known)).sort((a, b) => b.score - a.score || a.tile - b.tile);
    const base = { protocol: 'haiyue.mcr.coach/1', key, revision: o.revision, handIndex: o.handIndex, roundWind: o.roundWind, seat: o.seat, stage: '基础', opponents, danger, horizon: forecastHorizon(o, null, options.horizon), samples: options.samples,
        assumptions: ['仅使用当前座位手牌及公开信息；对手牌型为推测', '风险分为相对指标，不是放铳概率；国标没有振听', '未见进张包括可能在对手暗手中的牌，不代表牌墙实存', '试算假设未知牌等可能，忽略对手抢先和、后续吃碰和补花；不是整局胜率'] };
    const handBase = o.hand.length % 3 === 1 ? o.hand : prepareAction(o, { type: 'pass' }, scorer).hand, baseShanten = scorer.shanten(handBase), maxPressure = Math.max(...opponents.map(p => p.pressure));
    let mode = maxPressure >= 62 && baseShanten >= 2 ? '防守' : maxPressure >= 40 ? '攻守平衡' : '进攻';
    if (o.phase.endsWith('over'))
        return { ...base, stage: '完成', mode, summary: '本局结束；可查看本局分析日志复盘', recommendation: null, candidates: [], routes: [], elapsedMs: performance.now() - start };
    if (o.legalActions.some(a => a.type === 'hu'))
        return { ...base, stage: '完成', mode: '进攻', summary: '已有合法和牌机会，满足起胡条件，建议立即胡牌', recommendation: { type: 'hu' }, candidates: [], routes: [], elapsedMs: performance.now() - start };
    const active = o.legalActions.some(a => a.type !== 'pass'), decision = active ? decide(o, scorer, 2, 128) : null;
    const priorReference = formedFans(o.hand, o.players[o.seat].melds, o.roundWind, seat(o.seat - o.dealer), scorer.catalog).reduce((n, f) => n + f.value * f.count, 0);
    const candidates = (decision?.candidates ?? []).filter(c => o.legalActions.some(a => actionKey(a) === actionKey(c.action))).map(c => {
        const state = prepareAction(o, c.action, scorer), a = scorer.analyze(state.hand), effective = a.effective.filter(t => known[t] < 4), waits = [], exposed = actionPublicCounts(o, c.action, state.melds, state.followUpDiscard);
        if (a.shanten === 0)
            for (const t of effective) {
                const self = scorer.score(state.hand, state.melds, t, 0, forecastFlags(o, t, true, false, exposed), o.roundWind, seat(o.seat - o.dealer)), ron = scorer.score(state.hand, state.melds, t, 0, forecastFlags(o, t, false, false, exposed), o.roundWind, seat(o.seat - o.dealer));
                if (self && self.fan >= 8 || ron && ron.fan >= 8)
                    waits.push({ tile: t, copies: 4 - known[t], selfFan: self && self.fan >= 8 ? self.fan : null, ronFan: ron && ron.fan >= 8 ? ron.fan : null, fans: [...new Set([...(self?.items ?? []), ...(ron?.items ?? [])].filter(f => f.name !== '花牌').map(f => f.name))] });
            }
        const eligible = a.shanten === 0 ? waits.map(w => w.tile) : effective, ukeire = eligible.reduce((n, t) => n + 4 - known[t], 0), discard = c.action.type === 'discard' ? c.action.tile : state.followUpDiscard, risk = discard === null ? c.action.type === 'add-kong' ? tileDanger(o, c.action.tile, opponents, known).score : 0 : tileDanger(o, discard, opponents, known).score;
        const reference = formedFans(state.hand, state.melds, o.roundWind, seat(o.seat - o.dealer), scorer.catalog).reduce((n, f) => n + f.value * f.count, 0);
        const reasons = [`${a.shanten === 0 ? '听牌' : a.shanten + '向听'}，未见进张${ukeire}张${a.shanten === 0 ? '可满足起胡' : '可改善牌形'}（不代表牌墙实存）`, `相对危险度${risk}/100${discard !== null ? '，针对弃牌' + TILE_NAMES[discard] : ''}`];
        if (reference >= 8)
            reasons.push(`保留约${reference}番参考结构；最终成和仍须完整裁判确认`);
        else if (priorReference >= 8)
            reasons.push('会拆掉当前起胡参考结构，后续需要重新凑番');
        if (state.followUpDiscard !== null)
            reasons.push(`副露后建议再打${TILE_NAMES[state.followUpDiscard]}`);
        if (['chow', 'pung', 'kong'].includes(c.action.type) && o.players[o.seat].melds.every(m => m.concealed))
            reasons.push('此操作会失去门前清2番，须重新检查8番来源');
        if (a.shanten === 0 && !waits.length)
            reasons.push('牌形已听但暂无常规8番和张，不能把花牌当作起胡番数');
        return { action: c.action, followUpDiscard: state.followUpDiscard, shanten: a.shanten, ukeire, effective: eligible, waits, risk, value: c.value + (reference >= 8 ? 3 : priorReference >= 8 ? -2 : 0) - risk * (mode === '防守' ? .22 : mode === '攻守平衡' ? .09 : .025), reasons, forecast: null };
    }).sort((a, b) => b.value - a.value || actionKey(a.action).localeCompare(actionKey(b.action)));
    const safe = candidates[0] ? lastTileAlternative(o, candidates[0].action, candidates.map(c => c.action)) : null;
    if (safe) {
        const index = candidates.findIndex(c => actionKey(c.action) === actionKey(safe));
        candidates.unshift(...candidates.splice(index, 1));
    }
    if (o.wallRemaining === 0 && o.phase === 'turn' && o.turn === o.seat && candidates[0]?.action.type === 'discard' && guaranteedSafe(o, candidates[0].action.tile)) {
        mode = '防守';
        const best = candidates[0], reason = '公开牌已排除所有对手的成和牌形';
        best.risk = 0;
        best.reasons[1] = reason;
        best.reasons.unshift('牌墙已空且不能胡牌；仅凭公开牌可确认此牌不会放铳，不再为后续进张冒险');
        const safeDanger = danger.find(d => d.tile === best.action.tile);
        if (safeDanger) {
            safeDanger.score = 0;
            for (const p of safeDanger.opponents) {
                p.score = 0;
                p.reasons = [reason];
            }
        }
        danger.sort((a, b) => b.score - a.score || a.tile - b.tile);
    }
    candidates.splice(3);
    const best = candidates[0], state = best ? prepareAction(o, best.action, scorer) : { hand: handBase, melds: o.players[o.seat].melds };
    const label = best ? best.action.type === 'discard' ? '打' + TILE_NAMES[best.action.tile] : best.action.type === 'pass' ? '过' : best.action.type === 'chow' ? '吃' : best.action.type === 'pung' ? '碰' : '杠' : null;
    const summary = best ? `${mode}：建议${label}。${best.reasons[0]}；危险度${best.risk}/100。` : `等待轮到你；当前${baseShanten === 0 ? '牌形已听' : baseShanten + '向听'}，持续关注对手副露和弃牌。`;
    if (best && candidates[1]) {
        const other = candidates[1];
        best.reasons.push(best.shanten < other.shanten ? '相比备选，优先降低向听' : best.ukeire > other.ukeire ? `相比备选多${best.ukeire - other.ukeire}张进张` : best.risk < other.risk ? `相比备选降低${other.risk - best.risk}点相对风险` : '综合进张、起胡番数和风险取舍；评分并非胜率');
    }
    const learnedDanger = candidates.filter(c => c.action.type === 'discard').map(c => ({ tile: c.action.tile, opponents: predictDiscardRisk(o, c.action.tile).opponents })), targetRoutes = best?.action.type === 'discard' && o.phase === 'turn' && o.turn === o.seat ? searchTargets(o, best.action.tile, scorer).routes.slice(0, 3) : [];
    return { ...base, horizon: forecastHorizon(o, best?.action ?? null, options.horizon), mode, summary, recommendation: best?.action ?? null, candidates, routes: fanRoutes(state.hand, state.melds, o, known, scorer), learnedDanger, targetRoutes, targetHorizon: Math.min(8, Math.floor(o.wallRemaining / 4)), elapsedMs: performance.now() - start };
}

const DEFAULT_COACH_OPTIONS = { samples: 64, horizon: 6 };

function validateCoachOptions(options) { if (!Number.isInteger(options.samples) || options.samples < 16 || options.samples > 256 || !Number.isInteger(options.horizon) || options.horizon < 1 || options.horizon > 8)
    throw Error('分析参数无效'); }
function wilson(successes, trials) {
    if (trials <= 0)
        return { low: 0, high: 1 };
    const z = 1.96, p = successes / trials, d = 1 + z * z / trials, center = (p + z * z / (2 * trials)) / d, half = z * Math.sqrt((p * (1 - p) + z * z / (4 * trials)) / trials) / d;
    return { low: Math.max(0, center - half), high: Math.min(1, center + half) };
}
/** Exact conditional chance of drawing at least one of W live tiles in H uniform draws, without replacement. */
function drawChance(pool, winning, horizon) {
    if (!Number.isInteger(pool) || !Number.isInteger(winning) || !Number.isInteger(horizon) || horizon < 0 || pool < 0 || winning < 0 || winning > pool)
        throw Error('试算盘面无效');
    let miss = 1;
    for (let i = 0; i < Math.min(horizon, pool); i++)
        miss *= Math.max(0, pool - winning - i) / (pool - i);
    return Math.max(0, Math.min(1, 1 - miss));
}
function choose(n, k) { if (k < 0 || k > n)
    return 0; let result = 1; for (let i = 1; i <= k; i++)
    result = result * (n - i + 1) / i; return result; }
/** Multivariate hypergeometric occupancy: at least K of the required tile types appear in H draws. */
function keyTileChance(pool, copies, required, horizon) {
    if (!Number.isInteger(pool) || pool < 0 || !Number.isInteger(horizon) || horizon < 0 || copies.some(n => !Number.isInteger(n) || n < 0) || copies.reduce((a, b) => a + b, 0) > pool || !Number.isInteger(required) || required < 0)
        throw Error('关键牌试算参数无效');
    if (required === 0)
        return 1;
    if (required > copies.length || horizon < required)
        return 0;
    const h = Math.min(horizon, pool), width = copies.length + 1;
    let dp = Array.from({ length: h + 1 }, () => Array(width).fill(0));
    dp[0][0] = 1;
    for (const count of copies) {
        const next = Array.from({ length: h + 1 }, () => Array(width).fill(0));
        for (let drawn = 0; drawn <= h; drawn++)
            for (let hits = 0; hits < width; hits++)
                if (dp[drawn][hits])
                    for (let take = 0; take <= Math.min(count, h - drawn); take++)
                        if (hits + (take > 0 ? 1 : 0) < width)
                            next[drawn + take][hits + (take > 0 ? 1 : 0)] += dp[drawn][hits] * choose(count, take);
        dp = next;
    }
    const other = pool - copies.reduce((a, b) => a + b, 0), total = choose(pool, h);
    let ways = 0;
    for (let drawn = 0; drawn <= h; drawn++)
        for (let hits = required; hits < width; hits++)
            ways += dp[drawn][hits] * choose(other, h - drawn);
    return total ? Math.max(0, Math.min(1, ways / total)) : 0;
}
const fanItems = (win) => win.items.filter(f => !['花牌', '自摸'].includes(f.name));
function exactWaits(o, hand, melds, known, exposed, horizon, scorer) {
    const waits = Array.from({ length: 34 }, (_, tile) => ({ tile, copies: 4 - known[tile], win: scorer.score(hand, melds, tile, 0, forecastFlags(o, tile, true, false, exposed), o.roundWind, seat(o.seat - o.dealer)) })).filter(v => v.copies > 0 && v.win && v.win.fan >= 8), total = known.reduce((n, c) => n + 4 - c, 0), live = waits.reduce((n, w) => n + w.copies, 0), probability = drawChance(total, live, horizon);
    const facts = new Map();
    for (const w of waits)
        for (const f of fanItems(w.win)) {
            const item = facts.get(f.name) ?? { name: f.name, fan: f.value, hits: 0, probability: 0 };
            item.hits += w.copies;
            item.probability += live ? probability * w.copies / live : 0;
            facts.set(f.name, item);
        }
    return { method: 'exact-waits', samples: 0, wins: 0, probability, interval: null, horizon, improved: 0, improvementProbability: probability, fans: [...facts.values()].sort((a, b) => b.probability - a.probability || b.fan - a.fan).slice(0, 4) };
}
function hash(text) { let h = 2166136261; for (let i = 0; i < text.length; i++)
    h = Math.imul(h ^ text.charCodeAt(i), 16777619); return h >>> 0; }
function random(seed) { return () => { seed += 0x6d2b79f5; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t ^= t + Math.imul(t ^ (t >>> 7), 61 | t); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
function futureTiles(known, horizon, seed) { const pool = known.map(c => 4 - c), rng = random(seed), result = []; let total = pool.reduce((a, b) => a + b, 0); for (let i = 0; i < horizon && total; i++) {
    let n = Math.floor(rng() * total), chosen = 0;
    for (; chosen < 34; chosen++) {
        n -= pool[chosen];
        if (n < 0)
            break;
    }
    pool[chosen]--;
    total--;
    result.push(chosen);
} return result; }
/** Independent from the referee RNG and model providers; only the supplied redacted observation is read. */
async function analyzePosition(input, scorer, options = DEFAULT_COACH_OPTIONS, work = { check() { }, yield: async () => { } }) {
    validateCoachOptions(options);
    const started = performance.now(), o = coachingObservation(input);
    work.check();
    const report = baseReport(o, scorer, options), routeKnown = visibleCounts(o), pool = routeKnown.reduce((n, c) => n + 4 - c, 0);
    for (const route of report.routes)
        route.keyProbability = route.keyRequired > 0 ? keyTileChance(pool, route.needs.map(t => 4 - routeKnown[t]), route.keyRequired, report.horizon) : ['清龙', '三色三同顺'].includes(route.name) ? 1 : null;
    work.check();
    work.report?.(structuredClone(report));
    if (report.stage === '完成' || !report.candidates.length)
        return { ...report, stage: '完成', elapsedMs: performance.now() - started };
    const known = visibleCounts(o), wind = seat(o.seat - o.dealer), cache = new Map();
    const analyze = (hand) => { const key = hand.join(','); let a = cache.get(key); if (!a) {
        a = scorer.analyze(hand);
        if (cache.size >= 12000)
            cache.clear();
        cache.set(key, a);
    } return a; };
    const states = report.candidates.map(c => prepareAction(o, c.action, scorer)), exposed = report.candidates.map((c, i) => actionPublicCounts(o, c.action, states[i].melds, states[i].followUpDiscard)), horizons = report.candidates.map(c => forecastHorizon(o, c.action, options.horizon));
    const accumulators = states.map(() => ({ wins: 0, improved: 0, fans: new Map() }));
    report.candidates.forEach((c, i) => { if (c.shanten === 0 && !c.action.type.includes('kong'))
        c.forecast = exactWaits(o, states[i].hand, states[i].melds, known, exposed[i], horizons[i], scorer); });
    const active = report.candidates.map((c, i) => c.forecast === null ? i : -1).filter(i => i >= 0), seed = hash(report.key), maxHorizon = Math.max(0, ...horizons);
    if (active.length && maxHorizon > 0)
        for (let trial = 0; trial < options.samples; trial++) {
            work.check();
            const future = futureTiles(known, maxHorizon, (seed ^ Math.imul(trial + 1, 0x9e3779b1)) >>> 0);
            for (const index of active) {
                const state = states[index], candidate = report.candidates[index], acc = accumulators[index], initial = analyze(state.hand).shanten, publicTiles = [...exposed[index]];
                let hand = [...state.hand], bestShanten = initial;
                for (let step = 0; step < Math.min(future.length, horizons[index]); step++) {
                    work.check();
                    const tile = future[step], win = scorer.score(hand, state.melds, tile, 0, forecastFlags(o, tile, true, step === 0 && candidate.action.type.includes('kong'), publicTiles), o.roundWind, wind);
                    if (win && win.fan >= 8) {
                        acc.wins++;
                        bestShanten = -1;
                        for (const f of fanItems(win)) {
                            const item = acc.fans.get(f.name) ?? { name: f.name, fan: f.value, hits: 0, probability: 0 };
                            item.hits++;
                            acc.fans.set(f.name, item);
                        }
                        break;
                    }
                    const current = analyze(hand);
                    if (current.shanten > 0 && !current.effective.includes(tile)) {
                        publicTiles[tile]++;
                        continue;
                    }
                    const drawn = [...hand, tile].sort((a, b) => a - b), counts = Array(34).fill(0);
                    drawn.forEach(t => counts[t]++);
                    const keep = (t) => counts[t] * 3 + (t < 27 ? ([1, -1].reduce((n, d) => n + (t + d >= 0 && t + d < 27 && Math.floor((t + d) / 9) === Math.floor(t / 9) ? counts[t + d] * 1.1 : 0), 0)) : (t >= 31 || t === 27 + o.roundWind || t === 27 + wind ? .7 : 0));
                    const discards = [...new Set(drawn)].sort((a, b) => keep(a) - keep(b) || a - b);
                    let next = hand, nextShanten = current.shanten, discarded = tile;
                    for (const discard of discards) {
                        const proposed = [...drawn];
                        proposed.splice(proposed.indexOf(discard), 1);
                        const a = analyze(proposed);
                        if (a.shanten < nextShanten) {
                            next = proposed;
                            nextShanten = a.shanten;
                            discarded = discard;
                            if (nextShanten < current.shanten)
                                break;
                        }
                    }
                    publicTiles[discarded]++;
                    hand = next;
                    bestShanten = Math.min(bestShanten, nextShanten);
                }
                if (bestShanten < initial)
                    acc.improved++;
            }
            if ((trial + 1) % 4 === 0) {
                work.progress?.(trial + 1, options.samples);
                await work.yield();
                work.check();
            }
        }
    report.candidates.forEach((c, i) => { if (c.forecast)
        return; const a = accumulators[i], samples = horizons[i] > 0 ? options.samples : 0; c.forecast = { method: 'sampling', samples, wins: a.wins, probability: samples ? a.wins / samples : 0, interval: wilson(a.wins, samples), horizon: horizons[i], improved: a.improved, improvementProbability: samples ? a.improved / samples : 0, fans: [...a.fans.values()].map(f => ({ ...f, probability: samples ? f.hits / samples : 0 })).sort((a, b) => b.hits - a.hits || b.fan - a.fan).slice(0, 4) }; });
    return { ...report, stage: '完成', elapsedMs: performance.now() - started };
}

let scorer = null, current = null;
const reply = (message) => globalThis.postMessage(message);
globalThis.onmessage = async ({ data }) => {
    if (data.kind === 'cancel') {
        if (current?.id === data.id)
            current.cancelled = true;
        return;
    }
    if (data.kind === 'init') {
        try {
            scorer = await createScorer(data.bytes);
            reply({ id: data.id, kind: 'ready' });
        }
        catch (e) {
            reply({ id: data.id, kind: 'error', error: String(e) });
        }
        return;
    }
    if (current)
        current.cancelled = true;
    const task = current = { id: data.id, cancelled: false };
    try {
        if (!scorer)
            throw Error('分析模块尚未就绪');
        const check = () => { if (task.cancelled)
            throw new DOMException('分析已取消', 'AbortError'); };
        const report = await analyzePosition(data.observation, scorer, data.options, { check, yield: () => new Promise(r => setTimeout(r, 0)), report: r => { if (!task.cancelled)
                reply({ id: data.id, kind: 'report', report: r }); }, progress: (done, total) => { if (!task.cancelled)
                reply({ id: data.id, kind: 'progress', done, total }); } });
        check();
        reply({ id: data.id, kind: 'report', report });
    }
    catch (e) {
        if (!task.cancelled)
            reply({ id: data.id, kind: 'error', error: String(e) });
    }
    finally {
        if (current === task)
            current = null;
    }
};
//# sourceMappingURL=coach.worker.js.map
