import Std

namespace Karel

inductive Direction where
  | north | west | south | east

def left : Direction → Direction
  | .north => .west
  | .west => .south
  | .south => .east
  | .east => .north

def scalar : Nat → Direction → Direction
  | 0, d => d
  | n+1, d => left (scalar n d)

theorem period (n : Nat) (d : Direction) : scalar (n+4) d = scalar n d := by
  simp only [scalar]
  cases scalar n d <;> rfl

theorem batch (n : Nat) (d : Direction) : scalar n d = scalar (n%4) d := by
  induction n using Nat.strongRecOn with
  | ind n ih =>
    by_cases h : n < 4
    · rw [Nat.mod_eq_of_lt h]
    · calc
        scalar n d = scalar (n-4+4) d := congrArg (fun m => scalar m d) (by omega)
        _ = scalar (n-4) d := period _ _
        _ = scalar ((n-4)%4) d := ih (n-4) (by omega)
        _ = scalar (n%4) d := by rw [show (n-4)%4 = n%4 by omega]

-- Each complete iteration includes Next and Count. Keep the most recent
-- iterations available to the debugger for reversal.
def count (n k turns instr ops keep : Nat) :=
  min n (min (turns/k) (min (instr/(k+2)) (ops/(2*k+2)))) - keep

theorem withinBudget (n k turns instr ops keep : Nat) (hk : 0 < k) :
    let t := count n k turns instr ops keep
    t ≤ n ∧ t*k ≤ turns ∧ t*(k+2) ≤ instr ∧ t*(2*k+2) ≤ ops := by
  dsimp [count]
  rw [← Nat.le_div_iff_mul_le hk, ← Nat.le_div_iff_mul_le (by omega : 0 < k+2),
      ← Nat.le_div_iff_mul_le (by omega : 0 < 2*k+2)]
  simp only [← Nat.le_min]
  exact Nat.sub_le _ _

end Karel
