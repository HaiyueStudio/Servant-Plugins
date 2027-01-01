(function () {
    'use strict';

    /** Stable pigment fields: art variation never consumes the gameplay random stream. */
    function inkHash(x, y, seed = 0) {
        let n = (Math.imul(x | 0, 374761393) + Math.imul(y | 0, 668265263) + Math.imul(seed | 0, 1274126177)) | 0;
        n = Math.imul(n ^ (n >>> 13), 1274126177);
        return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
    }
    function inkNoise(x, y, seed = 0) {
        const ix = Math.floor(x), iy = Math.floor(y);
        let fx = x - ix, fy = y - iy;
        fx = fx * fx * (3 - 2 * fx);
        fy = fy * fy * (3 - 2 * fy);
        const a = inkHash(ix, iy, seed), b = inkHash(ix + 1, iy, seed);
        const c = inkHash(ix, iy + 1, seed), d = inkHash(ix + 1, iy + 1, seed);
        return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy;
    }

    const HEX_RADIUS = 117;
    function hexPoint(index, radius = HEX_RADIUS, center = 128) {
        const angle = (-30 + index * 60) * Math.PI / 180;
        return { x: center + Math.cos(angle) * radius, y: center + Math.sin(angle) * radius };
    }

    const cornerLand = (mask, corner) => (mask >> (corner % 6)) & 1;
    const edgeSocket = (mask, side) => cornerLand(mask, side) * 2 + cornerLand(mask, side + 1);
    Array.from({ length: 64 }, (_, corners) => ({ id: `shore-${corners}`, corners,
        sockets: Array.from({ length: 6 }, (_, side) => edgeSocket(corners, side)) }));
    /** Shared edge values are exact and reverse on the opposing cell; interior noise vanishes at edges. */
    function terrainHeight(node, x, y, seed) {
        const dx = x - 128, dy = y - 128;
        let side = 0, projection = -Infinity;
        for (let d = 0; d < 6; d++) {
            const p = dx * Math.cos(d * Math.PI / 3) + dy * Math.sin(d * Math.PI / 3);
            if (p > projection) {
                side = d;
                projection = p;
            }
        }
        const a = hexPoint(side), b = hexPoint(side + 1), ax = a.x - 128, ay = a.y - 128, bx = b.x - 128, by = b.y - 128;
        const det = ax * by - ay * bx, u = (dx * by - dy * bx) / det, v = (dy * ax - dx * ay) / det;
        const radial = Math.max(0, Math.min(1, u + v)), along = Math.max(0, Math.min(1, v / (u + v || 1)));
        let edge = cornerLand(node.corners, side) * (1 - along) + cornerLand(node.corners, side + 1) * along;
        if (node.ridges & (1 << side))
            edge = Math.max(edge, Math.max(0, 1 - Math.abs(along - .5) * 3.8));
        const center = node.ridges ? 1 : node.corners === 0 ? (node.variant % 17 === 0 ? .94 : 0) : node.kind === 'play' ? .92 : .64;
        const wx = x - 128 + (node.q + node.r / 2) * 117 * Math.sqrt(3), wy = y - 128 + node.r * 117 * 1.5;
        // World-space coastal waviness is shared by both neighbors, including at the socket itself.
        return center * (1 - radial) + edge * radial
            + (inkNoise(wx / 39, wy / 39, seed + 131) - .5) * (.11 + .3 * Math.sin(Math.PI * radial));
    }
    /** World-space mountain ink uses the same coast field at shared edges. Path-specific
     * valleys are cut into its interior by the painter, leaving these shared foothills intact. */
    function mountainCover(node, x, y, seed, height = terrainHeight(node, x, y, seed)) {
        const wx = x - 128 + (node.q + node.r / 2) * 117 * Math.sqrt(3), wy = y - 128 + node.r * 117 * 1.5;
        const t = Math.max(0, Math.min(1, (height - .40) / .30)), land = t * t * (3 - 2 * t);
        const fold = 1 - Math.abs(inkNoise(wx / 112, wy / 112, seed + 217) * 2 - 1), grain = inkNoise(wx / 34, wy / 34, seed + 229);
        return land * (.42 + fold * .38 + grain * .18);
    }

    const TERRAIN_RASTER_SIZE = 48;
    /** Pure CPU terrain field calculation, shared with Node tests and run in the dedicated terrain worker. */
    function rasterizeTerrain(node, seed) {
        const origin = { x: (node.q + node.r / 2) * HEX_RADIUS * Math.sqrt(3), y: node.r * HEX_RADIUS * 1.5 };
        const size = TERRAIN_RASTER_SIZE, pixels = new Uint8ClampedArray(size * size * 4), mountains = new Uint8ClampedArray(size * size * 4), waves = [];
        for (let y = 0; y < size; y++)
            for (let x = 0; x < size; x++) {
                const px = (x + .5) * 256 / size, py = (y + .5) * 256 / size, wx = px - 128 + origin.x, wy = py - 128 + origin.y;
                const height = terrainHeight(node, px, py, seed), t = Math.max(0, Math.min(1, (height - .37) / .21)), land = t * t * (3 - 2 * t);
                const grain = (inkNoise(wx / 19, wy / 19, seed) - .5) * 8, shore = Math.exp(-(((height - .46) / .07) ** 2)) * .45;
                const sea = [175, 201, 194], soil = [219, 222, 197], paper = [244, 239, 219], i = (y * size + x) * 4;
                for (let c = 0; c < 3; c++)
                    pixels[i + c] = (sea[c] * (1 - land) + soil[c] * land) * (1 - shore) + paper[c] * shore + grain;
                pixels[i + 3] = 255;
                const cover = mountainCover(node, px, py, seed, height);
                mountains[i] = 71 + grain;
                mountains[i + 1] = 96 + grain;
                mountains[i + 2] = 83 + grain;
                mountains[i + 3] = cover * 255;
            }
        for (let row = Math.floor((origin.y - 128) / 24); row < (origin.y + 128) / 24; row++) {
            waves.push(NaN, NaN);
            for (let x = -8; x <= 264; x += 8) {
                const y = row * 24 - origin.y + 128 + Math.sin((origin.x + x - 128) / 32 + seed) * 2.5;
                if (terrainHeight(node, x, y, seed) < .33)
                    waves.push(x, y);
                else
                    waves.push(NaN, NaN);
            }
        }
        return { key: `${node.q},${node.r}`, pixels, mountains, waves: new Float32Array(waves) };
    }

    const scope = self;
    scope.onmessage = ({ data }) => {
        const start = performance.now();
        try {
            const tiles = data.nodes.map(node => rasterizeTerrain(node, data.seed));
            scope.postMessage({ id: data.id, tiles, elapsedMs: performance.now() - start }, tiles.flatMap(tile => [tile.pixels.buffer, tile.mountains.buffer, tile.waves.buffer]));
        }
        catch (error) {
            scope.postMessage({ id: data.id, error: String(error), elapsedMs: performance.now() - start }, []);
        }
    };

})();
//# sourceMappingURL=terrain-raster.worker.js.map
