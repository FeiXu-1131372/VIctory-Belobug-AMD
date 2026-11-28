// The launch of one mesh draw by the card (`launch.rs`,
// `VICTORY_MESH_LAUNCH`): an amplification shader of ours in front of every
// translated mesh shader. It reads the title's record where the title's
// passes wrote it, bounds it as the clamp of `indirect.rs` bounds a mesh
// record, charges the list's budget the same way, and launches the mesh
// groups. Nothing runs between the draws: no pass of ours, no wait for every
// earlier shader write.
//
// After fxceless/VIctory-fork b1d777a (`launch.hlsl`, from fork PR #1381;
// GPL-3) and kelvaroq's patch 0041. Changed to do what our clamp does to a
// mesh record (`indirect.rs`, `SOURCE`): a record of more than 65,535 groups
// runs empty and is not counted (theirs cut it to 65,535),
// `VICTORY_INDIRECT_REST` is followed (the `direct` word says which), and the
// records refused and the largest cost are noted where the clamp notes them.
//
// Compiled by the build (`build.rs`, the Windows SDK's dxc, signed by its
// dxil.dll): `dxc -T as_6_6 -E main`. No compiled code is kept in the tree.
// `pipeline::host`'s test `mesh_records_are_launched_by_the_amplification_stage`
// runs it on the card.

// The payload every translated mesh shader declares under the switch and
// never reads (`victory_shader::emit::mesh_payload_bytes`, 4 bytes).
struct Payload {
    uint unused;
};
groupshared Payload payload;

// `direct`: the group count of a mesh dispatch the CPU knows (the title's
// DispatchMesh, at most 65,535), or RECORD_REST / RECORD_KEEP for a record
// the card reads at `record` (`launch.rs`).
cbuffer Launch : register(b0, space9) {
    uint direct;
};
// The record: three words, x, y, z (the console's mesh dispatches are
// one-dimensional).
ByteAddressBuffer record : register(t0, space9);
// The list's budget (`HostList::budget`): its work so far in word 0; the
// largest group count a mesh record asked for (4), the groups asked in all
// (8), the records refused (12) and the largest cost (16), as the clamp
// leaves them.
RWByteAddressBuffer budget : register(u0, space9);

static const uint BUDGET = 1u << 27;
// A record that does not fit takes the rest of the budget
// (`VICTORY_INDIRECT_REST`, on by default) ...
static const uint RECORD_REST = 0xffffffffu;
// ... or takes nothing (`VICTORY_INDIRECT_REST=0`).
static const uint RECORD_KEEP = 0xfffffffeu;

[numthreads(1, 1, 1)]
void main() {
    uint3 g = uint3(0, 0, 0);
    if (direct < RECORD_KEEP) {
        // Known on the CPU, as before: no budget, the host's limit only.
        g = uint3(min(direct, 65535u), 1u, 1u);
    } else {
        bool rest = direct == RECORD_REST;
        uint3 r = record.Load3(0);
        // Over the most a dispatch runs: a slot the title has not filled
        // (all ones there); empty, and not counted below either.
        if (r.x > 65535u) {
            r = uint3(0, 0, 0);
        }
        uint asked = r.x;
        g = uint3(r.x, min(r.y, 1u), min(r.z, 1u));
        uint cost = g.x * g.y * g.z * 128u;
        uint was;
        budget.InterlockedMax(4, asked, was);
        budget.InterlockedAdd(8, min(asked, 1u << 24), was);
        if (cost > 0) {
            uint before;
            budget.InterlockedOr(0, 0, before);
            [allow_uav_condition]
            while (before < BUDGET) {
                uint next = (BUDGET - before < cost) ? (rest ? BUDGET : before) : (before + cost);
                if (next == before) {
                    break;
                }
                uint prev;
                budget.InterlockedCompareExchange(0, before, next, prev);
                if (prev == before) {
                    break;
                }
                before = prev;
            }
            // A record that does not fit whole runs empty.
            if (before >= BUDGET || BUDGET - before < cost) {
                g = uint3(0, 0, 0);
                budget.InterlockedAdd(12, 1, was);
            }
            if (cost >= (1u << 22)) {
                budget.InterlockedMax(16, cost, was);
            }
        }
    }
    payload.unused = 0;
    DispatchMesh(g.x, g.y, g.z, payload);
}
