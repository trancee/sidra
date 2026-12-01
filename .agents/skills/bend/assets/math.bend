import Base

def add(x: Nat, y: Nat) -> Nat:
  match x:
    case 0n:
      y
    case 1n+p:
      1n+add(p, y)
