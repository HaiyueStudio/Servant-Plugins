;; ABI 1. Public clue constraints: a row is [remaining, length, up to 8 indices].
;; Memory 0..1023 has one i32 per tile: 0 unknown, 1 mine, 2 open/safe.
;; All decisions, propagation and branching happen inside this import-free module.
(module
 (memory (export "memory") 1 1)
 (global $rows (mut i32) (i32.const 0))
 (func $state (param $i i32) (result i32) (i32.load (i32.mul (local.get $i) (i32.const 4))))
 (func $row (param $i i32) (result i32) (i32.add (i32.const 1024) (i32.mul (local.get $i) (i32.const 40))))
 (func $at (param $p i32)(param $j i32)(result i32)
    (i32.load offset=8 (i32.add (local.get $p) (i32.mul (local.get $j) (i32.const 4)))))
 ;; Return -1 for contradiction, 0 for no deduction, 1+id for a reveal,
 ;; 257+id for a flag. Scratch assignments never touch the input after return.
 (func $scan (param $infer i32)(result i32)
   (local $r i32)(local $p i32)(local $j i32)(local $v i32)(local $need i32)
   (local $count i32)(local $k i32)(local $last i32)(local $changed i32)(local $flag i32)
   (block $end (loop $each
     (br_if $end (i32.ge_u (local.get $r)(global.get $rows)))
     (local.set $p (call $row (local.get $r)))
     (local.set $need (i32.load (local.get $p)))
     (local.set $count (i32.const 0))
     (local.set $j (i32.load offset=4 (local.get $p)))
     (if (i32.gt_u (i32.sub(local.get $j)(i32.const 1))(i32.const 7))(then(return(i32.const -1))))
     (loop $members
       (local.set $j (i32.sub (local.get $j)(i32.const 1)))
       (local.set $k (call $at (local.get $p)(local.get $j)))
       (local.set $v (call $state (local.get $k)))
       (if (i32.eqz (local.get $v))(then
         (local.set $last (local.get $k))
         (local.set $count (i32.add (local.get $count)(i32.const 1)))))
       (local.set $need (i32.sub (local.get $need)(i32.eq (local.get $v)(i32.const 1))))
       (br_if $members (local.get $j)))
     (if (i32.gt_u (local.get $need)(local.get $count))(then (return (i32.const -1))))
     (local.set $flag (i32.eq (local.get $need)(local.get $count)))
     (if (i32.and (i32.gt_u (local.get $count)(i32.const 0))
           (i32.or (local.get $flag)(i32.eqz (local.get $need)))) (then
       (if (i32.eqz (local.get $infer)) (then
         (return (i32.add (i32.add (local.get $last)(i32.const 1))(i32.mul (local.get $flag)(i32.const 256))))))
       (local.set $changed (i32.const 1))
       (local.set $j (i32.load offset=4 (local.get $p)))
       (loop $mark
         (local.set $j (i32.sub (local.get $j)(i32.const 1)))
         (local.set $k (call $at (local.get $p)(local.get $j)))
         (if (i32.eqz (call $state (local.get $k))) (then
           (i32.store (i32.mul (local.get $k)(i32.const 4))(i32.sub (i32.const 2)(local.get $flag)))))
         (br_if $mark (local.get $j)))))
     (local.set $r (i32.add (local.get $r)(i32.const 1)))
     (br $each)))
   (local.get $changed))
 (func $contradiction (param $id i32)(param $value i32)(param $depth i32)(result i32)
   (local $v i32)
   (memory.copy (i32.const 12288)(i32.const 0)(i32.const 1024))
   (i32.store (i32.mul (local.get $id)(i32.const 4))(local.get $value))
   (loop $propagate
     (local.set $v (call $scan (i32.const 1)))
     (local.set $depth (i32.sub (local.get $depth)(i32.const 1)))
     (br_if $propagate (i32.and (i32.eq (local.get $v)(i32.const 1))(i32.gt_s (local.get $depth)(i32.const 0)))))
   (memory.copy (i32.const 0)(i32.const 12288)(i32.const 1024))
   (i32.lt_s (local.get $v)(i32.const 0)))
 ;; A second branch on an unresolved frontier variable. The inner
 ;; contradiction checks share scratch 12288 and restore the outer state.
 (func $split (param $id i32)(param $value i32)(param $depth i32)(result i32)
   (local $v i32)(local $i i32)(local $answer i32)
   (memory.copy (i32.const 13312)(i32.const 0)(i32.const 1024))
   (i32.store (i32.mul (local.get $id)(i32.const 4))(local.get $value))
   (loop $propagate
     (local.set $v (call $scan (i32.const 1)))
     (local.set $depth (i32.sub (local.get $depth)(i32.const 1)))
     (br_if $propagate (i32.and (i32.eq (local.get $v)(i32.const 1))(i32.gt_s (local.get $depth)(i32.const 0)))))
   (local.set $answer (i32.lt_s (local.get $v)(i32.const 0)))
   (block $end
     (br_if $end (local.get $answer))
     (loop $frontier
       (if (i32.and (i32.eqz (call $state (local.get $i)))
           (i32.ge_u (i32.load (i32.add (i32.const 16384)(i32.mul (local.get $i)(i32.const 16)))) (i32.const 2)))
         (then
           (if (call $contradiction (local.get $i)(i32.const 1)(i32.const 4))
             (then (local.set $answer (call $contradiction (local.get $i)(i32.const 2)(i32.const 4)))))
           (br $end)))
       (local.set $i (i32.add (local.get $i)(i32.const 1)))
       (br_if $frontier (i32.lt_u (local.get $i)(i32.const 256)))))
   (memory.copy (i32.const 0)(i32.const 13312)(i32.const 1024))
   (local.get $answer))
 (func (export "choose") (param $n i32)(param $clues i32)(param $prior i32)(result i32)
   (local $i i32)(local $v i32)(local $p i32)(local $risk i32)(local $score i32)
   (local $best i32)(local $choice i32)(local $sum i32)(local $max i32)(local $min i32)(local $degree i32)
   (if (i32.or (i32.gt_u (local.get $n)(i32.const 256))(i32.gt_u (local.get $clues)(i32.const 256)))(then(return(i32.const 0))))
   (global.set $rows (local.get $clues))
   (local.set $v (call $scan (i32.const 0)))
   (if (local.get $v)(then(return(local.get $v))))
   (local.set $best (i32.const 2147483647))
   (block $end (loop $cells
     (br_if $end (i32.ge_u(local.get $i)(local.get $n)))
     (if (i32.eqz (call $state(local.get $i))) (then
       ;; Per-cell public risk summary at 16384: support, sum, min, max.
       (local.set $p (i32.add(i32.const 16384)(i32.mul(local.get $i)(i32.const 16))))
       (local.set $degree (i32.load(local.get $p)))
       (local.set $risk (local.get $prior))
       (if (local.get $degree)(then
         (local.set $sum (i32.load offset=4(local.get $p)))
         (local.set $min (i32.load offset=8(local.get $p)))
         (local.set $max (i32.load offset=12(local.get $p)))
         (local.set $risk (i32.div_u(local.get $sum)(local.get $degree)))
         @BRANCHES@
         @ESTIMATE@
       ))
       (local.set $score @SCORE@)
       (if (i32.lt_s (local.get $score)(local.get $best))(then
         (local.set $best(local.get $score))
         (local.set $choice(i32.add(local.get $i)(i32.const 1)))))
     ))
     (local.set $i(i32.add(local.get $i)(i32.const 1)))
     (br $cells)))
   (local.get $choice)))
