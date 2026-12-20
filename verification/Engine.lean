import Rotation

namespace Karel
open Direction

-- Coordinates are one-based. A wall is identified by its south or west cell.
structure Point where
  x : Nat
  y : Nat
  deriving DecidableEq

def inside (w h : Nat) (p : Point) : Prop :=
  1 ≤ p.x ∧ p.x ≤ w ∧ 1 ≤ p.y ∧ p.y ≤ h

def neighbor (w h : Nat) (p : Point) : Direction → Option Point
  | north => if p.y < h then some ⟨p.x, p.y+1⟩ else none
  | south => if 1 < p.y then some ⟨p.x, p.y-1⟩ else none
  | east => if p.x < w then some ⟨p.x+1, p.y⟩ else none
  | west => if 1 < p.x then some ⟨p.x-1, p.y⟩ else none

def edge (p q : Point) : Direction → Point × Bool
  | north => (p,true)
  | south => (q,true)
  | east => (p,false)
  | west => (q,false)

def move (w h : Nat) (wall : Point × Bool → Bool) (p : Point) (d : Direction) :=
  (neighbor w h p d).bind fun q => if wall (edge p q d) then none else some q

theorem move_inside (w h : Nat) (wall : Point × Bool → Bool) (p q : Point)
    (d : Direction) (hp : inside w h p) (hm : move w h wall p d = some q) :
    inside w h q := by
  unfold move at hm
  cases hn : neighbor w h p d with
  | none => simp [hn] at hm
  | some r =>
    simp [hn] at hm
    obtain ⟨_, rfl⟩ := hm
    cases d <;> simp [neighbor] at hn <;> obtain ⟨_, rfl⟩ := hn <;> simp [inside] at * <;> omega

theorem bilateral (w h : Nat) (wall : Point × Bool → Bool) (p q : Point)
    (d : Direction) (hp : inside w h p) (hm : move w h wall p d = some q) :
    move w h wall q (left (left d)) = some p := by
  rcases p with ⟨x,y⟩
  simp [inside] at hp
  cases d <;> simp [move,neighbor] at hm <;> split at hm <;> simp at hm <;>
    obtain ⟨hw, rfl⟩ := hm <;>
    simp_all [move,neighbor,left,edge,show x-1+1=x by omega,show y-1+1=y by omega,
              show x-1<w by omega,show y-1<h by omega, show 0<x by omega, show 0<y by omega]

-- The slot is a word offset and a bit offset. The two orientations cannot alias.
def slot (width : Nat) (p : Point) (n : Bool) :=
  let i := 2*((p.y-1)*width+(p.x-1)) + n.toNat
  (i/64,i%64)

theorem slot_injective (w h : Nat) (p q : Point) (a b : Bool)
    (hp : inside w h p) (hq : inside w h q) (he : slot w p a = slot w q b) :
    p = q ∧ a = b := by
  rcases p with ⟨x,y⟩
  rcases q with ⟨u,v⟩
  simp [inside] at hp hq
  have row : y = v := by
    by_cases hne : y = v
    · exact hne
    rcases (show y < v ∨ v < y by omega) with hl|hl
    · have hs := Nat.mul_le_mul_right w (show y-1+1 ≤ v-1 by omega)
      rw [Nat.add_mul, Nat.one_mul] at hs
      cases a <;> cases b <;> simp [slot] at he <;> omega
    · have hs := Nat.mul_le_mul_right w (show v-1+1 ≤ y-1 by omega)
      rw [Nat.add_mul, Nat.one_mul] at hs
      cases a <;> cases b <;> simp [slot] at he <;> omega
  subst v
  cases a <;> cases b <;> simp [slot] at he ⊢ <;> omega

theorem slot_fits (w h : Nat) (p : Point) (a : Bool) (hp : inside w h p) :
    (slot w p a).1 < (w*h+31)/32 ∧ (slot w p a).2 < 64 := by
  unfold inside at hp
  have hs := Nat.mul_le_mul_right w hp.2.2.2
  rw [Nat.mul_comm h, show p.y*w=(p.y-1)*w+w by
        rw [← Nat.succ_mul, show (p.y-1).succ=p.y by omega]] at hs
  cases a <;> simp [slot] <;> omega

-- A rejected movement leaves the robot in place. The invariant holds for
-- any finite sequence, even when a caller retries after an error.
def travel (w h : Nat) (wall : Point × Bool → Bool) (p : Point) (ds : List Direction) :=
  ds.foldl (fun pos d => (move w h wall pos d).getD pos) p

theorem travel_inside (w h : Nat) (wall : Point × Bool → Bool) (p : Point)
    (ds : List Direction) (hp : inside w h p) : inside w h (travel w h wall p ds) := by
  induction ds generalizing p with
  | nil => exact hp
  | cons d ds ih =>
    apply ih ((move w h wall p d).getD p)
    cases hm : move w h wall p d with
    | none => exact hp
    | some q => exact move_inside w h wall p q d hp hm

-- A source/destination transfer models both pick and put. Infinite counts
-- never change. Failure is atomic, with source exhaustion taking priority.
inductive Qty where
  | finite (n : Nat)
  | infinite
  deriving DecidableEq

open Qty

inductive Outcome where
  | empty | full | ok
  deriving DecidableEq

def transfer (limit : Nat) (src dst : Qty) : Outcome × Qty × Qty :=
  match src with
  | finite 0 => (.empty, src, dst)
  | _ =>
    let rest := match src with
      | finite n => finite (n-1)
      | infinite => infinite
    match dst with
    | infinite => (.ok, rest, infinite)
    | finite n => if n < limit then (.ok, rest, finite (n+1)) else (.full, src, dst)

theorem atomic (limit : Nat) (s d : Qty) (hf : (transfer limit s d).1 ≠ .ok) :
    (transfer limit s d).2 = (s,d) := by
  cases s with
  | infinite => cases d <;> simp [transfer] at * <;> split <;> simp_all
  | finite n => cases n <;> cases d <;> simp [transfer] at * <;> split <;> simp_all

theorem conserved (limit a b : Nat) :
    ∃ x y, (transfer limit (.finite a) (.finite b)).2 = (.finite x,.finite y) ∧ x+y=a+b := by
  cases a <;> simp [transfer]
  · exact ⟨0,b,by simp⟩
  split <;> simp <;> rename_i n _
  · exact ⟨n,b+1,by simp; omega⟩
  · exact ⟨n+1,b,by simp⟩

theorem infinite_source (limit : Nat) (dst : Qty) :
    (transfer limit infinite dst).2.1 = infinite := by
  cases dst <;> simp [transfer]
  split <;> rfl

theorem infinite_dest (limit : Nat) (src : Qty) :
    (transfer limit src infinite).2.2 = infinite := by
  cases src with
  | infinite => rfl
  | finite n => cases n <;> rfl

-- At a fixed cell, any finite sequence of picks and puts preserves the total.
def exchange (limit : Nat) (state : Qty × Qty) (pick : Bool) : Qty × Qty :=
  if pick then (transfer limit state.1 state.2).2
  else (transfer limit state.2 state.1).2.swap

theorem exchange_total (limit a b : Nat) (actions : List Bool) :
    ∃ x y, actions.foldl (exchange limit) (finite a, finite b) = (finite x,finite y) ∧ x+y=a+b := by
  induction actions generalizing a b with
  | nil => exact ⟨a,b,rfl,rfl⟩
  | cons pick actions ih =>
    cases pick
    · obtain ⟨u,v,h,e⟩ := conserved limit b a
      obtain ⟨x,y,hx,ex⟩ := ih v u
      exact ⟨x,y,by simp [exchange,h,hx],by omega⟩
    · obtain ⟨u,v,h,e⟩ := conserved limit a b
      obtain ⟨x,y,hx,ex⟩ := ih u v
      exact ⟨x,y,by simp [exchange,h,hx],by omega⟩

-- State at a Read following the common statement marker and budget checks.
-- The only possible new budget fault between Read and Branch is operations.
structure State where
  pc : Nat
  stack : List Int
  ops : Nat
  instructions : Nat

inductive Result where
  | values (s : State)
  | operations (s : State)
  | next (s : State)

def branch (s : State) (target maxOps : Nat) : Result :=
  if s.ops ≥ maxOps then .operations s else
  match s.stack with
  | [] => .values s
  | n::xs => .next ⟨if n = 0 then target else s.pc+1, xs, s.ops+1, s.instructions+1⟩

def scalarPair (s : State) (n : Int) (target maxOps cap : Nat) : Result :=
  let charged := {s with ops := s.ops+1, pc := s.pc+1}
  if s.stack.length ≥ cap then .values charged else
  branch {charged with stack := n::s.stack} target maxOps

def fusedPair (s : State) (n : Int) (target maxOps cap : Nat) : Result :=
  if s.stack.length ≥ cap then .values {s with ops := s.ops+1, pc := s.pc+1}
  else if s.ops+1 < maxOps then
    .next ⟨if n = 0 then target else s.pc+2, s.stack, s.ops+2, s.instructions+1⟩
  else scalarPair s n target maxOps cap

theorem fusion (s : State) (n : Int) (target maxOps cap : Nat) :
    fusedPair s n target maxOps cap = scalarPair s n target maxOps cap := by
  unfold fusedPair
  split
  · simp_all [scalarPair]
  split
  · simp_all [scalarPair, branch, Nat.not_le.mpr]
  · rfl

-- Branch retains its full target for stepping. Fast Read uses a nonzero
-- relative displacement when it fits the 16-bit hint field.
def displacement (pc target : Nat) :=
  if target - pc ≤ 65535 then target - pc else 0

theorem read_target (pc target : Nat) (n : Int)
    (h : displacement pc target ≠ 0) :
    pc + (if n = 0 then displacement pc target else 1) =
      (if n = 0 then target else pc + 1) := by
  unfold displacement at *
  split at h <;> simp_all <;> split <;> omega

-- The operator may return none to signal arithmetic failure. On that
-- terminal error only the operation location is observable, not temporaries.
inductive UnaryResult where
  | limitValues
  | limitOps (stack : List Int)
  | arithmetic (pc : Nat)
  | done (s : State)

def scalarUnary (s : State) (n : Int) (f : Int → Option Int) (maxOps cap : Nat) : UnaryResult :=
  if s.stack.length ≥ cap then .limitValues else
  let loaded := { s with stack := n::s.stack, ops := s.ops+1, pc := s.pc+1 }
  if loaded.ops ≥ maxOps then .limitOps loaded.stack else
  match loaded.stack with
  | [] => .limitValues
  | v::xs => match f v with
    | none => .arithmetic loaded.pc
    | some y => .done ⟨loaded.pc+1,y::xs,loaded.ops+1,loaded.instructions⟩

def fusedUnary (s : State) (n : Int) (f : Int → Option Int) (maxOps cap : Nat) : UnaryResult :=
  if s.stack.length ≥ cap then .limitValues else
  if s.ops+1 < maxOps then
    match f n with
    | none => .arithmetic (s.pc+1)
    | some y => .done ⟨s.pc+2,y::s.stack,s.ops+2,s.instructions⟩
  else .limitOps (n::s.stack)

theorem parameter_fusion (s : State) (n : Int) (f : Int → Option Int) (maxOps cap : Nat) :
    fusedUnary s n f maxOps cap = scalarUnary s n f maxOps cap := by
  by_cases h : s.ops+1 < maxOps
  · simp [scalarUnary,fusedUnary,h,Nat.not_le.mpr h]
  · simp [scalarUnary,fusedUnary,h,Nat.le_of_not_lt h]

-- Frames store their individual memory cost. The VM caches the sum.
structure Frames where
  costs : List Nat
  memory : Nat

structure Limits where
  depth : Nat
  memory : Nat
  args : Nat

def pushFrame (b : Limits) (s : Frames) (argc : Nat) : Option Frames :=
  let cost := max argc 1
  if s.costs.length + 1 ≥ b.depth then none
  else if s.memory + cost ≥ b.memory then none
  else if argc > b.args then none
  else some ⟨cost :: s.costs, s.memory + cost⟩

def pop (s : Frames) : Frames :=
  match s.costs with
  | [] => s
  | c::cs => ⟨cs,s.memory-c⟩

theorem admitted (b : Limits) (s t : Frames) (argc : Nat) (ha : pushFrame b s argc = some t) :
    t.costs.length < b.depth ∧ t.memory < b.memory ∧ argc ≤ b.args ∧ pop t = s := by
  simp [pushFrame] at ha
  obtain ⟨_,_,_,rfl⟩ := ha
  simp_all [pop]

inductive Event where
  | call (argc : Nat)
  | ret

def update (b : Limits) (s : Frames) : Event → Frames
  | .call n => (pushFrame b s n).getD s
  | .ret => pop s

theorem exact_memory (b : Limits) (s : Frames) (es : List Event) (he : s.memory = s.costs.sum) :
    let t := es.foldl (update b) s
    t.memory = t.costs.sum := by
  induction es generalizing s with
  | nil => exact he
  | cons e es ih =>
    apply ih (update b s e)
    cases e with
    | call n =>
      simp only [update,pushFrame]
      split <;> simp_all [Nat.add_comm]
      split <;> simp_all [Nat.add_comm]
      split <;> simp_all [Nat.add_comm]
    | ret =>
      rcases s with ⟨cs,m⟩
      cases cs <;> simp_all [update,pop] <;> omega

end Karel
