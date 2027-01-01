// Offline regression player. Simulates the deterministic half of a turn.
fn step(b: &[i32;36], d: usize) -> ([i32;36], i32) {
    let mut out = [0;36];
    let mut gain = 0;
    for line in 0..6 {
        let at = |k:usize| match d { 0 => 6*line+k, 1=>line+6*k, 2=>6*line+5-k, _=>line+6*(5-k) };
        let (mut next, mut pending) = (0,0);
        for i in 0..6 {
            let n=b[at(i)];
            if n==0 {continue}
            if pending==n {
                gain+=n*2;
                out[at(next)]=2*n;
                next+=1;
                pending=0;
            } else {
                if pending>0 {
                    out[at(next)]=pending;
                    next+=1;
                }
                pending=n;
            }
        }
        if pending!=0 {out[at(next)]=pending;}
    }
    (out,gain)
}
fn value(b:&[i32;36],depth:usize) -> i32 {
    if depth>0 {
        let mut best=-100000;
        for i in 0..4 {
            let (c,g)=step(b,i);
            if &c!=b {best=best.max(g*10+value(&c,depth-1)*9/10);}
        }
        return best;
    }
    let mut score=0;
    for i in 0..36 {
        let v=b[i];
        score+=v*(10-(i/6+i%6) as i32);
        if i%6!=5 {score-=(b[i+1]-v).max(0)*8;}
        if i<30 {score-=(b[i+6]-v).max(0)*8;}
    }
    score+3*b[0]
}
pub fn play(s:&[i32])->Vec<i32>{
    let b:&[i32;36]=s[2..38].try_into().unwrap();
    let d=(0..4).filter(|&d|s[38+d]!=0).max_by_key(|&d|{
        let (c,g)=step(b,d);
        g*10+value(&c,2)
    }).unwrap();
    vec![d as i32]
}
