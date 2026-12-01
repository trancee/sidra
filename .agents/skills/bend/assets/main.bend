import Base
import ./math.bend as Math

def main() -> IO(Unit):
  result = Math.add(40n, 2n)
  IO.print("sum=" ++ Nat.show(result))
