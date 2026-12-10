//! The homelab hardware rack and the terminal shop.
//!
//! Slice 02.1 (issues #17, #18, #279): the player views their rack,
//! orders hardware with credits from a shop in the terminal, and
//! installs it into rack slots.
//!
//! Every item carries the stats later slices consume, so the rack means
//! something before they arrive: Compute (daemons and scripts, milestone
//! 03), Sandbox speed (shard task duration, #143 in 02.4), power supply
//! and draw, heat and cooling (03.3). Power is enforced now: the rack's
//! draw can never exceed what its PSUs supply. Heat and cooling are shown
//! but have no effect until 03.3.

/// What kind of hardware an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Blade,
    Tensor,
    Psu,
    Cooling,
}

/// One piece of rack hardware, as listed in the catalog.
#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub compute: u32,
    pub sandbox: u32,
    pub supply_w: u32,
    pub draw_w: u32,
    pub heat: u32,
    pub cooling: u32,
    /// Credits. Zero for starter hardware, which the shop doesn't sell.
    pub price: u64,
}

impl Item {
    pub fn in_shop(&self) -> bool {
        self.price > 0
    }

    /// "2 Compute · 120 W" — the stats that matter for this item.
    pub fn stats(&self) -> String {
        let main = match self.kind {
            Kind::Blade => format!("{} Compute", self.compute),
            Kind::Tensor => format!("{} Sandbox", self.sandbox),
            Kind::Psu => format!("+{} W supply", self.supply_w),
            Kind::Cooling => format!("{} Cooling", self.cooling),
        };
        if self.draw_w > 0 {
            format!("{main} · {} W", self.draw_w)
        } else {
            main
        }
    }
}

const fn item(id: &'static str, name: &'static str, kind: Kind, price: u64) -> Item {
    Item {
        id,
        name,
        kind,
        compute: 0,
        sandbox: 0,
        supply_w: 0,
        draw_w: 0,
        heat: 0,
        cooling: 0,
        price,
    }
}

/// Every piece of hardware in the game. Starter items (price 0) come
/// with the homelab; the rest are sold in the shop.
pub const CATALOG: &[Item] = &[
    Item {
        compute: 1,
        draw_w: 80,
        heat: 1,
        ..item("blade-j1", "Junk blade", Kind::Blade, 0)
    },
    Item {
        supply_w: 300,
        ..item("psu-300", "Scrap PSU", Kind::Psu, 0)
    },
    Item {
        compute: 2,
        draw_w: 120,
        heat: 2,
        ..item("blade-r2", "Refurb blade", Kind::Blade, 400)
    },
    Item {
        compute: 4,
        draw_w: 200,
        heat: 3,
        ..item("blade-d4", "Dense blade", Kind::Blade, 1_100)
    },
    Item {
        sandbox: 1,
        draw_w: 150,
        heat: 2,
        ..item("tensor-s1", "Salvage tensor card", Kind::Tensor, 700)
    },
    Item {
        sandbox: 3,
        draw_w: 300,
        heat: 4,
        ..item("tensor-l3", "Lab tensor card", Kind::Tensor, 2_000)
    },
    Item {
        supply_w: 500,
        ..item("psu-500", "500 W PSU", Kind::Psu, 250)
    },
    Item {
        supply_w: 1_000,
        ..item("psu-1k", "1 kW PSU", Kind::Psu, 900)
    },
    Item {
        cooling: 2,
        draw_w: 20,
        ..item("fan-wall", "Fan wall", Kind::Cooling, 150)
    },
];

/// Look an item up by id.
pub fn find(id: &str) -> Option<&'static Item> {
    CATALOG.iter().find(|i| i.id == id)
}

pub const SLOTS: usize = 6;

/// The rack's totals across its installed hardware.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub compute: u32,
    pub sandbox: u32,
    pub supply_w: u32,
    pub draw_w: u32,
    pub heat: u32,
    pub cooling: u32,
}

/// The rack (installed hardware) and storage (owned, not installed).
/// Invariant: total draw never exceeds total supply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rack {
    pub slots: [Option<&'static Item>; SLOTS],
    pub storage: Vec<&'static Item>,
}

impl Rack {
    /// The rack every homelab starts with: a scrap PSU and a junk blade.
    pub fn starter() -> Self {
        let mut slots = [None; SLOTS];
        slots[0] = find("psu-300");
        slots[1] = find("blade-j1");
        Rack {
            slots,
            storage: Vec::new(),
        }
    }

    pub fn totals(&self) -> Totals {
        let mut t = Totals::default();
        for i in self.slots.iter().flatten() {
            t.compute += i.compute;
            t.sandbox += i.sandbox;
            t.supply_w += i.supply_w;
            t.draw_w += i.draw_w;
            t.heat += i.heat;
            t.cooling += i.cooling;
        }
        t
    }

    pub fn powered(&self) -> bool {
        let t = self.totals();
        t.draw_w <= t.supply_w
    }

    /// Move an item from storage into a slot (1-based; the first free
    /// slot if none given). Refused if it would overdraw the PSUs.
    pub fn install(&mut self, id: &str, slot: Option<usize>) -> Result<String, String> {
        let Some(pos) = self.storage.iter().position(|i| i.id == id) else {
            return Err(match find(id) {
                Some(_) => format!("no {id} in storage — 'buy {id}' first"),
                None => format!("no hardware called {id} — 'shop' lists what exists"),
            });
        };
        let idx = match slot {
            Some(n) if n == 0 || n > SLOTS => {
                return Err(format!("no slot {n} — the rack has slots 1 to {SLOTS}"))
            }
            Some(n) if self.slots[n - 1].is_some() => {
                return Err(format!("slot {n} is taken — 'uninstall {n}' first"))
            }
            Some(n) => n - 1,
            None => self
                .slots
                .iter()
                .position(Option::is_none)
                .ok_or("the rack is full — 'uninstall <slot>' to make room")?,
        };
        let item = self.storage[pos];
        let t = self.totals();
        let draw = t.draw_w + item.draw_w;
        let supply = t.supply_w + item.supply_w;
        if draw > supply {
            return Err(format!(
                "not enough power: {} needs {} W, and the rack would draw {draw} of {supply} W — install a bigger PSU first",
                item.id, item.draw_w
            ));
        }
        self.storage.remove(pos);
        self.slots[idx] = Some(item);
        Ok(format!(
            "installed {} ({}) in slot {}",
            item.name,
            item.id,
            idx + 1
        ))
    }

    /// Move an item from a slot (1-based) back to storage. Refused if
    /// pulling a PSU would leave the rest of the rack without power.
    pub fn uninstall(&mut self, slot: usize) -> Result<String, String> {
        if slot == 0 || slot > SLOTS {
            return Err(format!("no slot {slot} — the rack has slots 1 to {SLOTS}"));
        }
        let Some(item) = self.slots[slot - 1] else {
            return Err(format!("slot {slot} is empty"));
        };
        let t = self.totals();
        if t.draw_w - item.draw_w > t.supply_w - item.supply_w {
            return Err(format!(
                "can't pull {}: the rest of the rack draws {} W and would have {} W — uninstall other hardware first",
                item.id,
                t.draw_w - item.draw_w,
                t.supply_w - item.supply_w
            ));
        }
        self.slots[slot - 1] = None;
        self.storage.push(item);
        Ok(format!(
            "pulled {} ({}) from slot {slot} into storage",
            item.name, item.id
        ))
    }

    /// The `rack` readout (#17).
    pub fn status_lines(&self) -> Vec<String> {
        let used = self.slots.iter().flatten().count();
        let mut lines = vec![format!("rack — {SLOTS} slots, {used} in use")];
        for (n, slot) in self.slots.iter().enumerate() {
            lines.push(match slot {
                Some(i) => format!("  [{}] {:<10} {:<20} {}", n + 1, i.id, i.name, i.stats()),
                None => format!("  [{}] —", n + 1),
            });
        }
        let t = self.totals();
        lines.push(format!(
            "power {} / {} W · compute {} · sandbox {} · heat {} · cooling {}",
            t.draw_w, t.supply_w, t.compute, t.sandbox, t.heat, t.cooling
        ));
        lines.push("  (heat and cooling have no effect yet)".to_string());
        if self.storage.is_empty() {
            lines.push("storage: empty".to_string());
        } else {
            lines.push("storage:".to_string());
            for i in &self.storage {
                lines.push(format!("  {:<10} {:<20} {}", i.id, i.name, i.stats()));
            }
        }
        lines
    }
}

/// The `shop` readout (#279).
pub fn shop_lines(credits: u64) -> Vec<String> {
    let mut lines = vec!["hardware shop — 'buy <id>' to order:".to_string()];
    for i in CATALOG.iter().filter(|i| i.in_shop()) {
        lines.push(format!(
            "  {:<10} {:<20} {:<20} {:>6} cr",
            i.id,
            i.name,
            i.stats(),
            fmt_credits(i.price)
        ));
    }
    lines.push(format!("wallet: {} credits", fmt_credits(credits)));
    lines
}

/// "1,100" — thousands separators for prices.
pub fn fmt_credits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_storage(ids: &[&str]) -> Rack {
        let mut rack = Rack::starter();
        rack.storage = ids.iter().map(|id| find(id).unwrap()).collect();
        rack
    }

    #[test]
    fn catalog_ids_are_unique() {
        for (n, a) in CATALOG.iter().enumerate() {
            assert!(
                CATALOG[n + 1..].iter().all(|b| b.id != a.id),
                "duplicate {}",
                a.id
            );
        }
    }

    #[test]
    fn starter_rack_is_powered_with_four_free_slots() {
        let rack = Rack::starter();
        assert!(rack.powered());
        assert_eq!(rack.slots.iter().filter(|s| s.is_none()).count(), 4);
        let t = rack.totals();
        assert_eq!((t.compute, t.draw_w, t.supply_w), (1, 80, 300));
    }

    #[test]
    fn install_takes_the_first_free_slot() {
        let mut rack = with_storage(&["blade-r2"]);
        let msg = rack.install("blade-r2", None).unwrap();
        assert!(msg.contains("slot 3"));
        assert_eq!(rack.slots[2].unwrap().id, "blade-r2");
        assert!(rack.storage.is_empty());
        assert_eq!(rack.totals().compute, 3);
    }

    #[test]
    fn install_into_a_named_slot() {
        let mut rack = with_storage(&["fan-wall"]);
        rack.install("fan-wall", Some(6)).unwrap();
        assert_eq!(rack.slots[5].unwrap().id, "fan-wall");
    }

    #[test]
    fn install_refuses_taken_and_missing_slots() {
        let mut rack = with_storage(&["fan-wall"]);
        assert!(rack
            .install("fan-wall", Some(1))
            .unwrap_err()
            .contains("taken"));
        assert!(rack
            .install("fan-wall", Some(7))
            .unwrap_err()
            .contains("no slot 7"));
        assert!(rack
            .install("fan-wall", Some(0))
            .unwrap_err()
            .contains("no slot 0"));
        assert_eq!(rack.storage.len(), 1);
    }

    #[test]
    fn install_refuses_items_not_in_storage() {
        let mut rack = Rack::starter();
        assert!(rack
            .install("blade-r2", None)
            .unwrap_err()
            .contains("buy blade-r2"));
        assert!(rack
            .install("toaster", None)
            .unwrap_err()
            .contains("no hardware called"));
    }

    #[test]
    fn install_refuses_to_overdraw_the_psus() {
        // 80 W drawn of 300 W; a lab tensor card needs 300 W more.
        let mut rack = with_storage(&["tensor-l3"]);
        let err = rack.install("tensor-l3", None).unwrap_err();
        assert!(err.contains("not enough power"), "{err}");
        assert_eq!(rack.storage.len(), 1);
        assert!(rack.powered());
    }

    #[test]
    fn a_bigger_psu_makes_room() {
        let mut rack = with_storage(&["psu-500", "tensor-l3"]);
        rack.install("psu-500", None).unwrap();
        rack.install("tensor-l3", None).unwrap();
        assert!(rack.powered());
        assert_eq!(rack.totals().sandbox, 3);
    }

    #[test]
    fn install_refuses_a_full_rack() {
        let mut rack = with_storage(&["fan-wall"; 5]);
        for _ in 0..4 {
            rack.install("fan-wall", None).unwrap();
        }
        assert!(rack.install("fan-wall", None).unwrap_err().contains("full"));
    }

    #[test]
    fn uninstall_moves_hardware_to_storage() {
        let mut rack = Rack::starter();
        let msg = rack.uninstall(2).unwrap();
        assert!(msg.contains("blade-j1"));
        assert!(rack.slots[1].is_none());
        assert_eq!(rack.storage[0].id, "blade-j1");
    }

    #[test]
    fn uninstall_refuses_to_unpower_the_rack() {
        let mut rack = Rack::starter();
        assert!(rack
            .uninstall(1)
            .unwrap_err()
            .contains("can't pull psu-300"));
        assert!(rack.slots[0].is_some());
        // With the blade out, the PSU can come out too.
        rack.uninstall(2).unwrap();
        rack.uninstall(1).unwrap();
        assert!(rack.slots.iter().all(Option::is_none));
    }

    #[test]
    fn uninstall_refuses_empty_and_missing_slots() {
        let mut rack = Rack::starter();
        assert!(rack.uninstall(4).unwrap_err().contains("empty"));
        assert!(rack.uninstall(9).unwrap_err().contains("no slot 9"));
    }

    #[test]
    fn shop_lists_only_shop_items_with_prices() {
        let lines = shop_lines(1_200).join("\n");
        assert!(lines.contains("blade-d4") && lines.contains("1,100"));
        assert!(!lines.contains("blade-j1") && !lines.contains("psu-300"));
        assert!(lines.contains("wallet: 1,200 credits"));
    }

    #[test]
    fn credits_get_thousands_separators() {
        assert_eq!(fmt_credits(0), "0");
        assert_eq!(fmt_credits(999), "999");
        assert_eq!(fmt_credits(2_000), "2,000");
        assert_eq!(fmt_credits(1_234_567), "1,234,567");
    }

    #[test]
    fn any_single_vault_buys_something() {
        let smallest_vault = crate::gen::VAULT_SPECS.iter().map(|&(_, c)| c).min().unwrap();
        let cheapest = CATALOG.iter().filter(|i| i.in_shop()).map(|i| i.price).min().unwrap();
        assert!(cheapest <= smallest_vault, "{cheapest} > {smallest_vault}");
    }

}
