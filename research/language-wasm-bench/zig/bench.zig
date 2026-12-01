const PROG = [_]u8{ 0xA2, 0xFF, 0xA5, 0x10, 0x69, 0x03, 0x85, 0x10, 0x45, 0x11, 0x85, 0x11, 0xE6, 0x12, 0xCA, 0xD0, 0xF1, 0x4C, 0x00, 0x02 };
var mem: [65536]u8 = @splat(0);

pub export fn run(n: u64) u64 {
    for (PROG, 0..) |b, i| mem[0x200 + i] = b;
    mem[0x10] = 0;
    mem[0x11] = 0;
    mem[0x12] = 0;
    var a: u8 = 0;
    var x: u8 = 0;
    var c: u1 = 0;
    var z = false;
    var nf = false;
    _ = &nf;
    var pc: u16 = 0x200;
    var cyc: u64 = 0;
    while (cyc < n) {
        switch (mem[pc]) {
            0xA2 => { x = mem[pc +% 1]; z = x == 0; nf = x & 0x80 != 0; pc +%= 2; cyc += 2; },
            0xA5 => { a = mem[mem[pc +% 1]]; z = a == 0; nf = a & 0x80 != 0; pc +%= 2; cyc += 3; },
            0x69 => { const s: u16 = @as(u16, a) + mem[pc +% 1] + c; c = @intFromBool(s > 0xFF); a = @truncate(s); z = a == 0; nf = a & 0x80 != 0; pc +%= 2; cyc += 2; },
            0x85 => { mem[mem[pc +% 1]] = a; pc +%= 2; cyc += 3; },
            0x45 => { a ^= mem[mem[pc +% 1]]; z = a == 0; nf = a & 0x80 != 0; pc +%= 2; cyc += 3; },
            0xE6 => { const zp = mem[pc +% 1]; const v = mem[zp] +% 1; mem[zp] = v; z = v == 0; nf = v & 0x80 != 0; pc +%= 2; cyc += 5; },
            0xCA => { x -%= 1; z = x == 0; nf = x & 0x80 != 0; pc +%= 1; cyc += 2; },
            0xD0 => { const off: i8 = @bitCast(mem[pc +% 1]); pc +%= 2; if (!z) { pc +%= @bitCast(@as(i16, off)); cyc += 3; } else cyc += 2; },
            0x4C => { pc = @as(u16, mem[pc +% 1]) | (@as(u16, mem[pc +% 2]) << 8); cyc += 3; },
            else => return 0xDEAD,
        }
    }
    return (@as(u64, mem[0x10]) | (@as(u64, mem[0x11]) << 8) | (@as(u64, mem[0x12]) << 16)) ^ cyc;
}
