import Base
import ./math.bend as Math
import ./LAWS.bend as Laws

def Laws.add_zero(x):
  match x:
    case 0n:
      {==}
    case 1n+p:
      %Laws.add_zero(p) : {1n+Math.add(p, 0n) == 1n+_ : Nat}
      {==}
