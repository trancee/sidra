const std = @import("std");
const bench = @import("bench.zig");
pub fn main() void {
    std.debug.print("zig-native chk={d}\n", .{bench.run(2_000_000_000)});
}
