import Engine
open Karel Direction Qty

def walls (mask : Nat) (e : Point × Bool) :=
  mask.testBit ((e.1.x + 3*e.1.y + 5*e.2.toNat) % 8)

def amount : Qty → String
  | infinite => "inf"
  | finite n => toString n

def outcome : Outcome → String
  | .ok => "ok"
  | .empty => "empty"
  | .full => "full"

def main : IO Unit := do
  let limit := 999999999
  let counts := [finite 0, finite 1, finite 2, finite (limit-1), finite limit, infinite]
  for s in counts do
    for d in counts do
      let (r,a,b) := transfer limit s d
      IO.println s!"{amount s} {amount d} {outcome r} {amount a} {amount b}"
  for mask in [:256] do
    for y in [1:6] do
      for x in [1:8] do
        for (id,d) in [("N",north),("E",east),("S",south),("W",west)] do
          let p : Point := ⟨x,y⟩
          let result := match move 7 5 (walls mask) p d with
            | some q => s!"{q.x} {q.y}"
            | none => if (neighbor 7 5 p d).isNone then "border" else "wall"
          IO.println s!"{mask} {x} {y} {id} {result}"
  for depth in [1:12] do
    for mem in [:22] do
      for args in [:4] do
        let limits : Limits := ⟨depth,mem,args⟩
        let mut s : Frames := ⟨[],0⟩
        let mut finished := true
        for argc in [0,2,2,2,2,2,2,2,2] do
          match pushFrame limits s argc with
          | none =>
            finished := false
            break
          | some t => s := t
        IO.println s!"{depth} {mem} {args} {finished} {s.costs.length} {s.memory}"
