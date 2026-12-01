const PROG: u8[] = [0xA2,0xFF,0xA5,0x10,0x69,0x03,0x85,0x10,0x45,0x11,0x85,0x11,0xE6,0x12,0xCA,0xD0,0xF1,0x4C,0x00,0x02];
const mem = new StaticArray<u8>(65536);
export function run(n: u64): u64 {
  for (let i = 0; i < 20; i++) unchecked(mem[0x200 + i] = PROG[i]);
  mem[0x10] = 0; mem[0x11] = 0; mem[0x12] = 0;
  let a: u32 = 0, x: u32 = 0, c: u32 = 0, z = false, nf = false, pc: u32 = 0x200, cyc: u64 = 0;
  while (cyc < n) {
    switch (<u32>unchecked(mem[pc])) {
      case 0xA2: { x = unchecked(mem[(pc+1)&0xFFFF]); z = x==0; nf = (x&0x80)!=0; pc = (pc+2)&0xFFFF; cyc += 2; break; }
      case 0xA5: { a = unchecked(mem[unchecked(mem[(pc+1)&0xFFFF])]); z = a==0; nf = (a&0x80)!=0; pc = (pc+2)&0xFFFF; cyc += 3; break; }
      case 0x69: { const s = a + unchecked(mem[(pc+1)&0xFFFF]) + c; c = s > 0xFF ? 1 : 0; a = s & 0xFF; z = a==0; nf = (a&0x80)!=0; pc = (pc+2)&0xFFFF; cyc += 2; break; }
      case 0x85: { unchecked(mem[unchecked(mem[(pc+1)&0xFFFF])] = <u8>a); pc = (pc+2)&0xFFFF; cyc += 3; break; }
      case 0x45: { a ^= unchecked(mem[unchecked(mem[(pc+1)&0xFFFF])]); z = a==0; nf = (a&0x80)!=0; pc = (pc+2)&0xFFFF; cyc += 3; break; }
      case 0xE6: { const zp = unchecked(mem[(pc+1)&0xFFFF]); const v: u32 = (<u32>unchecked(mem[zp]) + 1) & 0xFF; unchecked(mem[zp] = <u8>v); z = v==0; nf = (v&0x80)!=0; pc = (pc+2)&0xFFFF; cyc += 5; break; }
      case 0xCA: { x = (x-1)&0xFF; z = x==0; nf = (x&0x80)!=0; pc = (pc+1)&0xFFFF; cyc += 2; break; }
      case 0xD0: { const off = <i32><i8>unchecked(mem[(pc+1)&0xFFFF]); pc = (pc+2)&0xFFFF; if (!z) { pc = (pc + off)&0xFFFF; cyc += 3; } else cyc += 2; break; }
      case 0x4C: { pc = <u32>unchecked(mem[(pc+1)&0xFFFF]) | (<u32>unchecked(mem[(pc+2)&0xFFFF]) << 8); cyc += 3; break; }
      default: return 0xDEAD;
    }
  }
  return (<u64>mem[0x10] | (<u64>mem[0x11] << 8) | (<u64>mem[0x12] << 16)) ^ cyc;
}
