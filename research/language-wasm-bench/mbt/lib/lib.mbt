///|
let prog : FixedArray[Int32] = [
  0xA2, 0xFF, 0xA5, 0x10, 0x69, 0x03, 0x85, 0x10, 0x45, 0x11, 0x85, 0x11, 0xE6, 0x12,
  0xCA, 0xD0, 0xF1, 0x4C, 0x00, 0x02,
]

///|
pub fn run(n : Int64) -> Int64 {
  let mem : FixedArray[Byte] = FixedArray::make(65536, b'\x00')
  for i = 0; i < prog.length(); i = i + 1 {
    mem[0x200 + i] = prog[i].to_byte()
  }
  let mut a = 0
  let mut x = 0
  let mut c = 0
  let mut z = false
  let mut nf = false
  let mut pc = 0x200
  let mut cyc : Int64 = 0L
  while cyc < n {
    match mem[pc].to_int() {
      0xA2 => {
        x = mem[(pc + 1) & 0xFFFF].to_int()
        z = x == 0
        nf = (x & 0x80) != 0
        pc = (pc + 2) & 0xFFFF
        cyc = cyc + 2L
      }
      0xA5 => {
        a = mem[mem[(pc + 1) & 0xFFFF].to_int()].to_int()
        z = a == 0
        nf = (a & 0x80) != 0
        pc = (pc + 2) & 0xFFFF
        cyc = cyc + 3L
      }
      0x69 => {
        let s = a + mem[(pc + 1) & 0xFFFF].to_int() + c
        c = if s > 0xFF { 1 } else { 0 }
        a = s & 0xFF
        z = a == 0
        nf = (a & 0x80) != 0
        pc = (pc + 2) & 0xFFFF
        cyc = cyc + 2L
      }
      0x85 => {
        mem[mem[(pc + 1) & 0xFFFF].to_int()] = a.to_byte()
        pc = (pc + 2) & 0xFFFF
        cyc = cyc + 3L
      }
      0x45 => {
        a = a ^ mem[mem[(pc + 1) & 0xFFFF].to_int()].to_int()
        z = a == 0
        nf = (a & 0x80) != 0
        pc = (pc + 2) & 0xFFFF
        cyc = cyc + 3L
      }
      0xE6 => {
        let zp = mem[(pc + 1) & 0xFFFF].to_int()
        let v = (mem[zp].to_int() + 1) & 0xFF
        mem[zp] = v.to_byte()
        z = v == 0
        nf = (v & 0x80) != 0
        pc = (pc + 2) & 0xFFFF
        cyc = cyc + 5L
      }
      0xCA => {
        x = (x - 1) & 0xFF
        z = x == 0
        nf = (x & 0x80) != 0
        pc = (pc + 1) & 0xFFFF
        cyc = cyc + 2L
      }
      0xD0 => {
        let mut off = mem[(pc + 1) & 0xFFFF].to_int()
        if off > 127 {
          off = off - 256
        }
        pc = (pc + 2) & 0xFFFF
        if !z {
          pc = (pc + off) & 0xFFFF
          cyc = cyc + 3L
        } else {
          cyc = cyc + 2L
        }
      }
      0x4C => {
        pc = mem[(pc + 1) & 0xFFFF].to_int() |
          (mem[(pc + 2) & 0xFFFF].to_int() << 8)
        cyc = cyc + 3L
      }
      _ => return 0xDEADL
    }
  }
  ignore(nf)
  (mem[0x10].to_int() | (mem[0x11].to_int() << 8) | (mem[0x12].to_int() << 16)).to_int64() ^
  cyc
}
