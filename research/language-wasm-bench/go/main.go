package main

import (
	"fmt"
	"os"
	"strconv"
	"time"
)

var prog = []byte{0xA2, 0xFF, 0xA5, 0x10, 0x69, 0x03, 0x85, 0x10, 0x45, 0x11, 0x85, 0x11, 0xE6, 0x12, 0xCA, 0xD0, 0xF1, 0x4C, 0x00, 0x02}
var mem [65536]byte

func run(n uint64) uint64 {
	copy(mem[0x200:], prog)
	mem[0x10], mem[0x11], mem[0x12] = 0, 0, 0
	var a, x uint8
	var c, z, nf bool
	var pc uint16 = 0x200
	var cyc uint64
	for cyc < n {
		switch mem[pc] {
		case 0xA2:
			x = mem[pc+1]; z = x == 0; nf = x&0x80 != 0; pc += 2; cyc += 2
		case 0xA5:
			a = mem[mem[pc+1]]; z = a == 0; nf = a&0x80 != 0; pc += 2; cyc += 3
		case 0x69:
			s := uint16(a) + uint16(mem[pc+1])
			if c { s++ }
			c = s > 0xFF; a = uint8(s); z = a == 0; nf = a&0x80 != 0; pc += 2; cyc += 2
		case 0x85:
			mem[mem[pc+1]] = a; pc += 2; cyc += 3
		case 0x45:
			a ^= mem[mem[pc+1]]; z = a == 0; nf = a&0x80 != 0; pc += 2; cyc += 3
		case 0xE6:
			zp := mem[pc+1]; v := mem[zp] + 1; mem[zp] = v; z = v == 0; nf = v&0x80 != 0; pc += 2; cyc += 5
		case 0xCA:
			x--; z = x == 0; nf = x&0x80 != 0; pc++; cyc += 2
		case 0xD0:
			off := int8(mem[pc+1]); pc += 2
			if !z { pc += uint16(int16(off)); cyc += 3 } else { cyc += 2 }
		case 0x4C:
			pc = uint16(mem[pc+1]) | uint16(mem[pc+2])<<8; cyc += 3
		default:
			return 0xDEAD
		}
	}
	_ = nf
	return (uint64(mem[0x10]) | uint64(mem[0x11])<<8 | uint64(mem[0x12])<<16) ^ cyc
}

func main() {
	n := uint64(500_000_000)
	if len(os.Args) > 1 { v, _ := strconv.ParseUint(os.Args[1], 10, 64); n = v }
	t := time.Now()
	r := run(n)
	dt := time.Since(t).Seconds()
	fmt.Printf("go chk=%d %.3fs %.1f Mcyc/s\n", r, dt, float64(n)/dt/1e6)
}
