import Engine

namespace Karel.Compiler

-- Side-effect free sensor expressions. The trace observes order, repetitions
-- and whether the right operand was skipped, even for identical truth values.
inductive Expr where
  | read (id : Nat)
  | neg (x : Expr)
  | both (x y : Expr)
  | either (x y : Expr)

def eval (env : Nat → Bool) : Expr → Bool × List Nat
  | .read i => (env i, [i])
  | .neg x => let (b,t) := eval env x; (!b,t)
  | .both x y =>
    let (b,t) := eval env x
    if b then let (c,u) := eval env y; (c,t ++ u) else (false,t)
  | .either x y =>
    let (b,t) := eval env x
    if b then (true,t) else let (c,u) := eval env y; (c,t ++ u)

-- Jump targets as continuations, abstracting away physical offsets.
inductive Plan where
  | done (label : Nat)
  | test (id : Nat) (yes no : Plan)

def lower : Expr → Plan → Plan → Plan
  | .read i, a, b => .test i a b
  | .neg x, a, b => lower x b a
  | .both x y, a, b => lower x (lower y a b) b
  | .either x y, a, b => lower x a (lower y a b)

def run (env : Nat → Bool) : Plan → List Nat → Nat × List Nat
  | .done k, t => (k,t)
  | .test i a b, t =>
    if env i then run env a (t ++ [i]) else run env b (t ++ [i])

theorem lowering (env : Nat → Bool) (e : Expr) (a b : Plan) (t : List Nat) :
    run env (lower e a b) t =
    run env (if (eval env e).1 then a else b) (t ++ (eval env e).2) := by
  induction e generalizing a b t with
  | read i => cases h : env i <;> simp [lower, eval, run, h]
  | neg x ih => simp only [lower, ih, eval]; by_cases h : (eval env x).1 = true <;> simp [h]
  | both x y ix iy =>
    simp only [lower, ix, eval]
    cases h : (eval env x).1 <;> simp [iy]
  | either x y ix iy =>
    simp only [lower, ix, eval]
    cases h : (eval env x).1 <;> simp [iy]

theorem branch_trace (env : Nat → Bool) (e : Expr) :
    run env (lower e (.done 1) (.done 0)) [] =
    (if (eval env e).1 then 1 else 0, (eval env e).2) := by
  rw [lowering]
  cases (eval env e).1 <;> simp [run]

end Karel.Compiler
