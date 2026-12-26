"""Independent success-path and pressure accounting from ordered kernel receipts."""
from prepare import require


class Ledger:
    def __init__(self, lines):
        self.rows = []
        for line in lines:
            if line.startswith("PAIR "):
                _, arm, owner, op, src, dst, rc, value = line.split()
                fields = tuple(map(int, (src, dst, rc, value)))
                require(all(0 <= x < 2**64 for x in fields), line)
                self.rows.append((int(arm), int(owner), op, *fields))
        self.index = 0
        self.arm = 0
        self.slots = set()
        self.children = {}
        self.leases = {}
        self.pages = []
        self.regions = {}
        self.reserved_slots = {}

    def read(self, owner, op, src=None, dst=None, rc=0, value=0):
        expect = (self.arm, owner, op, src, dst, rc, value)
        require(self.index < len(self.rows), ("missing", self.index, expect))
        row = self.rows[self.index]
        require(all(a == b or a is None for a, b in zip(expect, row)), (self.index, expect, row))
        self.index += 1
        return row[3:]

    def take(self, owner):
        _, slot, _, _ = self.read(owner, "take", self.root)
        require(slot > 0 and slot not in self.slots, slot)
        self.slots.add(slot)
        return slot

    def release(self, owner, slot):
        self.read(owner, "delete", self.root, slot)
        self.read(owner, "free", self.root, slot)
        self.slots.remove(slot)

    def start(self, owner, requested):
        node, first, _, _ = self.read(owner, "open", value=requested)
        require(node > 0 and node not in self.slots and first > 0, node)
        self.slots.add(node)
        self.children[owner] = node
        self.reserved_slots[owner] = requested + self.arm
        if self.arm:
            self.read(owner, "delegate", self.regions[min(owner, 2)], first)
            first += 1

        def request(i):
            _, _, code, _ = self.read(owner, "local" if self.arm else "central",
                                      node, first + i, rc=None, value=0)
            # Only the last page of the partial request and the replacement
            # may be denied. Error 10 is NotEnoughMemory with zero bytes left.
            if owner == 3:
                require(code in (0, 10), code)
            else:
                require(code == (10 if owner == 2 and i == 2 else 0), code)
            return code == 0

        # Parent creates its batch before spawning. A delegated child reports
        # each retype immediately followed by its own address lookup.
        granted = []
        if not self.arm:
            granted = [i for i in range(requested) if request(i)]
        live = {}
        for i in range(requested):
            if not (request(i) if self.arm else i in granted):
                break
            slot = first + i
            _, _, _, addr = self.read(owner, "address", node, slot, value=None)
            if not self.pages:
                require(addr % 16384 == 0, addr)
                self.pages = [addr + 4096 * j for j in range(4)]
            offset = i if owner == 1 else 2 + i
            require(addr == self.pages[offset], (owner, addr))
            require(all(addr not in other.values() for other in self.leases.values()), addr)
            live[slot] = addr
        self.leases[owner] = live
        self.read(owner, "pending", node, first + requested, value=len(live))
        require(sum(map(len, self.leases.values())) <= 4, "overcommitted")
        return len(live)

    def retire(self, owner):
        node = self.children[owner]
        live = self.leases[owner]
        for slot, addr in live.items():
            self.read(owner, "reread", node, slot, value=addr)
        self.read(owner, "join", node, 0, value=len(live))
        if self.arm:
            self.read(owner, "revoke", self.regions[min(owner, 2)], node, value=len(live))
            live.clear()
        else:
            for slot in list(live):
                self.read(owner, "cancel", node, slot)
                del live[slot]
        require(not live, "outstanding frames")
        self.read(owner, "close", node, 0)
        del self.reserved_slots[owner], self.children[owner], self.leases[owner]
        self.slots.remove(node)

    def compare(self):
        _, pool, _, cookie = self.read(0, "reserve", 14, value=None)
        require(pool > 0, pool)
        self.slots.add(pool)
        outcomes = []
        for arm in (0, 1):
            self.arm = arm
            root, _, _, _ = self.read(0, "begin", dst=pool, value=cookie)
            if arm == 0:
                self.root = root
                require(root > 0 and pool != root, root)
                self.slots.add(root)
            require(root == self.root, root)
            if arm:
                for owner in (1, 2):
                    slot = self.take(owner)
                    self.read(owner, "partition", pool, slot, value=13)
                    self.regions[owner] = slot
            require(self.start(1, 2) == 2 and self.start(2, 3) == 2, "partial construction")
            require(sum(self.reserved_slots.values()) == 5 + 2 * arm, "slot reservation")
            self.retire(2)
            outcomes.append(self.start(3, 1))
            self.retire(3)
            require(len(self.leases[1]) == 2, "sibling")
            self.retire(1)
            require(not (self.children or self.leases or self.reserved_slots), "live service")
            if arm:
                for owner in (2, 1):
                    self.release(owner, self.regions.pop(owner))
            refill = []
            for i, addr in enumerate(self.pages):
                slot = self.take(0)
                self.read(0, "refill", pool, slot, value=i)
                self.read(0, "reuse", root, slot, value=addr)
                refill.append(slot)
            require(len(refill) == 4, "incomplete refill")
            for slot in refill:
                self.release(0, slot)
            require(self.slots == {root, pool}, "unreturned slots")
            self.read(0, "end", root, pool, value=cookie)
        self.release(0, pool)
        self.read(0, "return", pool, 0, value=cookie)
        require(self.index == len(self.rows) and self.slots == {self.root}, "suffix or balance")
        return dict(receipts=self.index, frame_addresses=self.pages, replacement_pages=outcomes,
                    pool_bytes_in_completed_free_call=16384)
