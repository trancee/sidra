#include <stdint.h>
static const uint8_t PROG[20] = {0xA2,0xFF,0xA5,0x10,0x69,0x03,0x85,0x10,0x45,0x11,0x85,0x11,0xE6,0x12,0xCA,0xD0,0xF1,0x4C,0x00,0x02};
static uint8_t mem[65536];
__attribute__((export_name("run")))
uint64_t run(uint64_t n) {
  for (int i = 0; i < 20; i++) mem[0x200 + i] = PROG[i];
  mem[0x10] = mem[0x11] = mem[0x12] = 0;
  uint8_t a = 0, x = 0; int c = 0, z = 0, nf = 0; uint16_t pc = 0x200; uint64_t cyc = 0;
  while (cyc < n) {
    switch (mem[pc]) {
    case 0xA2: x = mem[(uint16_t)(pc+1)]; z = x==0; nf = x&0x80; pc += 2; cyc += 2; break;
    case 0xA5: a = mem[mem[(uint16_t)(pc+1)]]; z = a==0; nf = a&0x80; pc += 2; cyc += 3; break;
    case 0x69: { unsigned s = a + mem[(uint16_t)(pc+1)] + c; c = s > 0xFF; a = (uint8_t)s; z = a==0; nf = a&0x80; pc += 2; cyc += 2; break; }
    case 0x85: mem[mem[(uint16_t)(pc+1)]] = a; pc += 2; cyc += 3; break;
    case 0x45: a ^= mem[mem[(uint16_t)(pc+1)]]; z = a==0; nf = a&0x80; pc += 2; cyc += 3; break;
    case 0xE6: { uint8_t zp = mem[(uint16_t)(pc+1)]; uint8_t v = mem[zp] + 1; mem[zp] = v; z = v==0; nf = v&0x80; pc += 2; cyc += 5; break; }
    case 0xCA: x--; z = x==0; nf = x&0x80; pc += 1; cyc += 2; break;
    case 0xD0: { int8_t off = (int8_t)mem[(uint16_t)(pc+1)]; pc += 2; if (!z) { pc += off; cyc += 3; } else cyc += 2; break; }
    case 0x4C: pc = mem[(uint16_t)(pc+1)] | (mem[(uint16_t)(pc+2)] << 8); cyc += 3; break;
    default: return 0xDEAD;
    }
  }
  (void)nf;
  return ((uint64_t)mem[0x10] | (uint64_t)mem[0x11] << 8 | (uint64_t)mem[0x12] << 16) ^ cyc;
}
