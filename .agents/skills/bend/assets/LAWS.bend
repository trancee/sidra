import Base
import ./math.bend as Math

law add_zero:
  for x: Nat
  {Math.add(x, 0n) == x : Nat}
