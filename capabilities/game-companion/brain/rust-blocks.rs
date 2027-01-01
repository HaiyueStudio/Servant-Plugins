// Standalone surface evaluation for the offline ABI regression.
pub fn play(s: &[i32]) -> Vec<i32> {
    let best = s[3..].chunks_exact(204).enumerate().max_by_key(|(_, e)| {
        let mut heights = [0; 10];
        let mut holes = 0;
        for x in 0..10 {
            for y in 0..20 {
                if e[4 + y*10 + x] == 1 {
                    heights[x] = heights[x].max(20-y as i32);
                } else if heights[x] > 0 {
                    holes += 1;
                }
            }
        }
        let rough = heights.windows(2).map(|w|(w[0]-w[1]).abs()).sum::<i32>();
        e[0]*13 - 45*holes - heights.iter().sum::<i32>()*4 - rough*5
            - heights.iter().max().unwrap()*4 - e[2]*10000
    }).unwrap();
    vec![best.0 as i32]
}
