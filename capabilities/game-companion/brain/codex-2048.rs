const N: usize = 6;
const CELLS: usize = 36;

struct Board {
    a: [i32; CELLS],
    score: i32,
}

fn index(d: usize, line: usize, p: usize) -> usize {
    match d {
        0 => line * N + p,
        1 => p * N + line,
        2 => line * N + 5 - p,
        _ => (5 - p) * N + line,
    }
}

fn slide(b: &[i32; CELLS], d: usize) -> Option<Board> {
    let mut a = [0i32; CELLS];
    let mut score = 0;
    let mut changed = false;
    let mut line = 0;
    while line < N {
        let mut pending = 0;
        let mut out = 0;
        let mut p = 0;
        while p < N {
            let v = b[index(d, line, p)];
            if v != 0 {
                if pending == 0 {
                    pending = v;
                } else if pending == v {
                    let w = v + v;
                    a[index(d, line, out)] = w;
                    score += w;
                    out += 1;
                    pending = 0;
                    changed = true;
                } else {
                    let k = index(d, line, out);
                    a[k] = pending;
                    if b[k] != pending {
                        changed = true;
                    }
                    out += 1;
                    pending = v;
                }
            }
            p += 1;
        }
        if pending != 0 {
            let k = index(d, line, out);
            a[k] = pending;
            if b[k] != pending {
                changed = true;
            }
        }
        line += 1;
    }
    if changed {
        Some(Board { a, score })
    } else {
        None
    }
}

fn pair_value(x: i32, y: i32) -> i32 {
    if x == y {
        10 * x + 20
    } else {
        let lo = x.min(y);
        let hi = x.max(y);
        if hi == lo * 2 {
            2 * lo + 3
        } else if hi == lo * 4 {
            -3
        } else {
            -8 - lo.min(16)
        }
    }
}

fn evaluate(a: &[i32; CELLS]) -> i32 {
    let mut count = 0;
    let mut largest = 0;
    let mut second = 0;
    let mut largest_pos = 0;
    let mut second_pos = 0;
    let mut horizontal = 0;
    let mut vertical = 0;
    let mut smooth = 0;
    let mut edge = 0;
    let mut mass_x = 0;
    let mut mass_y = 0;
    let mut mass = 0;
    let mut isolation = 0;
    let mut holes = 0;
    let mut rows = [0i32; N];
    let mut cols = [0i32; N];
    let mut row_prev = [0i32; N];
    let mut col_prev = [0i32; N];
    let mut row_pos = [0usize; N];
    let mut col_pos = [0usize; N];
    let mut row_used = [false; N];
    let mut col_used = [false; N];
    let mut i = 0;
    while i < CELLS {
        let v = a[i];
        if v != 0 {
            let x = i % N;
            let y = i / N;
            count += 1;
            if v > largest {
                second = largest;
                second_pos = largest_pos;
                largest = v;
                largest_pos = i;
            } else if v > second {
                second = v;
                second_pos = i;
            }

            let weight = if v >= 16 { v } else { v / 2 };
            mass += weight;
            mass_x += weight * x as i32;
            mass_y += weight * y as i32;

            let ex = x == 0 || x == 5;
            let ey = y == 0 || y == 5;
            if ex {
                edge += weight;
            }
            if ey {
                edge += weight;
            }
            if ex && ey {
                edge += weight;
            }

            let h = row_prev[y];
            if h != 0 {
                let gap = x - row_pos[y] - 1;
                if h == v && !row_used[y] {
                    horizontal += pair_value(h, v);
                    row_used[y] = true;
                } else {
                    if h != v {
                        smooth += pair_value(h, v);
                    }
                    row_used[y] = false;
                }
                if gap != 0 {
                    holes += gap as i32;
                }
            }
            row_prev[y] = v;
            row_pos[y] = x;

            let u = col_prev[x];
            if u != 0 {
                let gap = y - col_pos[x] - 1;
                if u == v && !col_used[x] {
                    vertical += pair_value(u, v);
                    col_used[x] = true;
                } else {
                    if u != v {
                        smooth += pair_value(u, v);
                    }
                    col_used[x] = false;
                }
                if gap != 0 {
                    holes += gap as i32;
                }
            }
            col_prev[x] = v;
            col_pos[x] = y;

            if v >= 8 {
                let mut best = 0;
                if x > 0 {
                    best = best.max(a[i - 1]);
                }
                if x < 5 {
                    best = best.max(a[i + 1]);
                }
                if y > 0 {
                    best = best.max(a[i - N]);
                }
                if y < 5 {
                    best = best.max(a[i + N]);
                }
                if best == 0 {
                    isolation += 14 + v.min(32);
                } else if best * 4 < v {
                    isolation += 6;
                }
            }

            rows[y] += v;
            cols[x] += v;
        }
        i += 1;
    }

    let mut concentration = 0;
    let mut j = 0;
    while j < N {
        concentration += rows[j] * rows[j] + cols[j] * cols[j];
        j += 1;
    }

    let dx = mass_x.min(5 * mass - mass_x);
    let dy = mass_y.min(5 * mass - mass_y);
    let mut value = largest * 35
        + horizontal.max(vertical)
        + horizontal.min(vertical) / 3
        + smooth
        + edge / 2
        - (dx + dy) / 3
        - isolation
        - holes * 5
        - count * 58;

    if mass > 0 {
        value += concentration / (mass * 3);
    }

    if second > 0 {
        let ax = (largest_pos % N) as i32;
        let ay = (largest_pos / N) as i32;
        let bx = (second_pos % N) as i32;
        let by = (second_pos / N) as i32;
        let dist = (ax - bx).abs() + (ay - by).abs();
        if largest == second {
            if ax == bx || ay == by {
                value += largest * 5;
            }
            value -= dist * largest * 2;
        } else if second * 2 == largest {
            value -= dist * second / 2;
        }
    }

    if count > 18 {
        let excess = count - 18;
        value -= excess * excess * 9;
    }

    value
}

fn best_continuation(a: &[i32; CELLS], depth: usize) -> i32 {
    let mut best = i32::MIN;
    let mut d = 0;
    while d < 4 {
        if let Some(next) = slide(a, d) {
            let reward = next.score * 16;
            let v = if depth == 1 {
                reward + evaluate(&next.a)
            } else {
                reward + best_continuation(&next.a, depth - 1)
            };
            if v > best {
                best = v;
            }
        }
        d += 1;
    }
    if best == i32::MIN {
        evaluate(a) - 50000
    } else {
        best
    }
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

fn sample_value(
    a: &mut [i32; CELLS],
    empty: &[usize; CELLS],
    n: usize,
    seed: u32,
    samples: usize,
) -> i32 {
    if n == 0 {
        return best_continuation(a, 2);
    }

    let m = samples.min(n);
    let mut sum = 0i64;
    let mut worst = i32::MAX;
    let mut k = 0;
    while k < m {
        let lo = k * n / m;
        let hi = (k + 1) * n / m;
        let r = mix(seed.wrapping_add((k as u32).wrapping_mul(0x9e3779b9)));
        let pos = empty[lo + r as usize % (hi - lo)];

        a[pos] = 2;
        let v = best_continuation(a, 2);
        a[pos] = 0;
        sum += v as i64;
        worst = worst.min(v);
        k += 1;
    }

    let mean = (sum / m as i64) as i32;
    let pos = empty[mix(seed ^ 0xa511e9b3) as usize % n];
    a[pos] = 4;
    let four = best_continuation(a, 2);
    a[pos] = 0;

    (mean * 86 + four * 10 + worst * 4) / 100
}

pub fn play(s: &[i32]) -> Vec<i32> {
    if s.len() < 42 {
        return vec![0];
    }

    let mut a = [0i32; CELLS];
    let mut seed = 0x243f6a88u32;
    let mut occupied = 0;
    let mut total = 0;
    let mut i = 0;
    while i < CELLS {
        let v = s[i + 2];
        a[i] = v;
        if v != 0 {
            occupied += 1;
            total += v;
        }
        seed = mix(seed ^ (v as u32).wrapping_add(i as u32 * 37));
        i += 1;
    }

    let mut legal = 0;
    let mut fallback = 0;
    let mut d = 0;
    while d < 4 {
        if s[38 + d] != 0 {
            fallback = d;
            legal += 1;
        }
        d += 1;
    }
    if legal <= 1 {
        return vec![fallback as i32];
    }

    let samples = if legal <= 2 {
        6
    } else if occupied <= 10 {
        5
    } else {
        4
    };

    let mut best_dir = fallback;
    let mut best_value = i64::MIN;
    let mut best_score = -1;
    let mut dir = 0;
    while dir < 4 {
        if s[38 + dir] != 0 {
            if let Some(mut next) = slide(&a, dir) {
                let mut empty = [0usize; CELLS];
                let mut n = 0;
                let mut j = 0;
                while j < CELLS {
                    if next.a[j] == 0 {
                        empty[n] = j;
                        n += 1;
                    }
                    j += 1;
                }

                let immediate = evaluate(&next.a);
                let future = sample_value(
                    &mut next.a,
                    &empty,
                    n,
                    seed,
                    samples,
                );

                let reward = next.score as i64 * 16;
                let mut value = reward * 100
                    + future as i64 * 87
                    + immediate as i64 * 13;

                if total >= 270 {
                    value += next.score as i64 * 80;
                }

                if value > best_value
                    || (value == best_value && next.score > best_score)
                {
                    best_value = value;
                    best_score = next.score;
                    best_dir = dir;
                }
            }
        }
        dir += 1;
    }

    vec![best_dir as i32]
}