#![cfg_attr(target_arch = "wasm32", no_std)]
#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn ph(_: &core::panic::PanicInfo) -> ! { loop {} }
static PROG: [u8; 20] = [0xA2,0xFF,0xA5,0x10,0x69,0x03,0x85,0x10,0x45,0x11,0x85,0x11,0xE6,0x12,0xCA,0xD0,0xF1,0x4C,0x00,0x02];
static mut MEM: [u8; 65536] = [0; 65536];

#[no_mangle]
pub extern "C" fn run(n: u64) -> u64 {
    let mem = unsafe { &mut *core::ptr::addr_of_mut!(MEM) };
    for (i, b) in PROG.iter().enumerate() { mem[0x200 + i] = *b; }
    mem[0x10] = 0; mem[0x11] = 0; mem[0x12] = 0;
    let (mut a, mut x): (u8, u8) = (0, 0);
    let (mut c, mut z, mut nf) = (false, false, false);
    let mut pc: u16 = 0x200;
    let mut cyc: u64 = 0;
    while cyc < n {
        let op = mem[pc as usize];
        match op {
            0xA2 => { x = mem[pc.wrapping_add(1) as usize]; z = x == 0; nf = x & 0x80 != 0; pc = pc.wrapping_add(2); cyc += 2; }
            0xA5 => { a = mem[mem[pc.wrapping_add(1) as usize] as usize]; z = a == 0; nf = a & 0x80 != 0; pc = pc.wrapping_add(2); cyc += 3; }
            0x69 => { let v = mem[pc.wrapping_add(1) as usize] as u16; let s = a as u16 + v + c as u16; c = s > 0xFF; a = s as u8; z = a == 0; nf = a & 0x80 != 0; pc = pc.wrapping_add(2); cyc += 2; }
            0x85 => { mem[mem[pc.wrapping_add(1) as usize] as usize] = a; pc = pc.wrapping_add(2); cyc += 3; }
            0x45 => { a ^= mem[mem[pc.wrapping_add(1) as usize] as usize]; z = a == 0; nf = a & 0x80 != 0; pc = pc.wrapping_add(2); cyc += 3; }
            0xE6 => { let zp = mem[pc.wrapping_add(1) as usize] as usize; let v = mem[zp].wrapping_add(1); mem[zp] = v; z = v == 0; nf = v & 0x80 != 0; pc = pc.wrapping_add(2); cyc += 5; }
            0xCA => { x = x.wrapping_sub(1); z = x == 0; nf = x & 0x80 != 0; pc = pc.wrapping_add(1); cyc += 2; }
            0xD0 => { let off = mem[pc.wrapping_add(1) as usize] as i8; pc = pc.wrapping_add(2); if !z { pc = pc.wrapping_add(off as i16 as u16); cyc += 3; } else { cyc += 2; } }
            0x4C => { pc = mem[pc.wrapping_add(1) as usize] as u16 | (mem[pc.wrapping_add(2) as usize] as u16) << 8; cyc += 3; }
            _ => { return 0xDEAD; }
        }
    }
    let _ = nf;
    (mem[0x10] as u64 | (mem[0x11] as u64) << 8 | (mem[0x12] as u64) << 16) ^ cyc
}
