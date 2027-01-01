// 最少候选分支搜索
fn complete(b: &mut [i32]) -> bool {
    let mut best = None;
    let mut size = 10;
    for i in 0..81 {
        if b[i] != 0 {continue}
        let mut mask=0x3feu32;
        for j in 0..81 {
            if i/9 == j/9 || i%9 == j%9 || (i/27,i%9/3)==(j/27,j%9/3) {
                mask &= !(1<<b[j]);
            }
        }
        if mask==0 {return false}
        if mask.count_ones()<size {
            size=mask.count_ones();
            best=Some((i,mask));
        }
    }
    let Some((i,mask))=best else{return true};
    for d in 1..=9 {
        if mask&(1<<d)==0 {continue}
        b[i]=d;
        if complete(b) {return true}
        b[i]=0;
    }
    false
}
pub fn play(s:&[i32])->Vec<i32>{
    let mut board=s.to_vec();
    if !complete(&mut board){return vec![-1]}
    let i=s.iter().position(|&v|v==0).unwrap();
    vec![i as i32*10+board[i]]
}
