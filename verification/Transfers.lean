import Engine

namespace Karel
open Qty

-- One direction covers both picking and putting. Stop at the first error.
def repeated (limit : Nat) : Nat → Qty → Qty → Option (Qty × Qty)
  | 0, s, d => some (s, d)
  | n+1, s, d =>
    match transfer limit s d with
    | (.ok, s', d') => repeated limit n s' d'
    | _ => none

def available (n : Nat) : Qty → Prop
  | infinite => True
  | finite s => n ≤ s

def space (limit n : Nat) : Qty → Prop
  | infinite => True
  | finite d => d+n ≤ limit

def minus (n : Nat) : Qty → Qty
  | infinite => infinite
  | finite s => finite (s-n)

def plus (n : Nat) : Qty → Qty
  | infinite => infinite
  | finite d => finite (d+n)

theorem transfer_prefix (limit n : Nat) (s d : Qty)
    (hs : available n s) (hd : space limit n d) :
    repeated limit n s d = some (minus n s, plus n d) := by
  induction n generalizing s d with
  | zero => cases s <;> cases d <;> simp [repeated, minus, plus]
  | succ n ih =>
    cases s with
    | infinite =>
      cases d with
      | infinite => exact ih infinite infinite trivial trivial
      | finite d =>
        simp [space] at hd
        have ok : d < limit := by omega
        simp only [repeated, transfer, if_pos ok]
        rw [ih infinite (finite (d+1)) trivial (by simp [space]; omega)]
        simp [minus, plus]; omega
    | finite s =>
      cases s with
      | zero => simp [available] at hs
      | succ s =>
        simp [available] at hs
        cases d with
        | infinite =>
          simp only [repeated, transfer, Nat.add_sub_cancel]
          rw [ih (finite s) infinite hs trivial]
          simp [minus, plus]
        | finite d =>
          simp [space] at hd
          have ok : d < limit := by omega
          simp only [repeated, transfer, if_pos ok, Nat.add_sub_cancel]
          rw [ih (finite s) (finite (d+1)) hs (by simp [space]; omega)]
          simp [minus, plus]; omega

-- Costs from Count through the next Count, or from Read through the
-- next Read. A fresh Read requires an unspent language instruction.
theorem counted_cost (n actions instructions ops : Nat)
    (h : n ≤ min actions (min (instructions/3) (ops/4))) :
    n ≤ actions ∧ 3*n ≤ instructions ∧ 4*n ≤ ops := by omega

theorem sensor_cost (n actions instructions ops : Nat) (hi : 0 < instructions)
    (h : n ≤ min actions (min ((instructions-1)/3) (ops/6))) :
    n ≤ actions ∧ 3*n < instructions ∧ 6*n ≤ ops := by omega

theorem pair_cost (n picks puts instructions ops : Nat)
    (h : n ≤ min picks (min puts (min (instructions/4) (ops/6)))) :
    n ≤ picks ∧ n ≤ puts ∧ 4*n ≤ instructions ∧ 6*n ≤ ops := by omega

end Karel
