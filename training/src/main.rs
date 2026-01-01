use cleave_core::{Config, World, Strategy};
use cleave_core::strategy::all_strategies;
use std::collections::BTreeMap;

fn rps_config() -> Config {
    Config {
        food_spawn_rate: 1,
        max_food: 20,
        prey_spawn_interval: 40,
        max_prey: 6,
        prey_value: 20,
        prey_segments: 25,
        predator_damage: 6,
        predator_spawn_interval: 60,
        max_predators: 2,
        link_attack_bonus: 1.8,
        kill_loot_fraction: 0.8,
        unlink_delay: 2,
        unlink_cost: 0,
        combat_damage: 3,
        ..Config::default()
    }
}

fn run_matchup(strat_a: usize, strat_b: usize, agents_each: usize, ticks: u32, seed: u64) -> (u32, u32) {
    let strategies = all_strategies();
    let mut world = World::with_seed(rps_config(), seed);
    let mut agent_strats = BTreeMap::new();

    for _ in 0..agents_each {
        agent_strats.insert(world.spawn_agent(strat_a), strat_a);
        agent_strats.insert(world.spawn_agent(strat_b), strat_b);
    }

    for _ in 0..ticks {
        let mut actions = BTreeMap::new();
        for (&id, &idx) in &agent_strats {
            if let Some(p) = world.get_perception(id) {
                actions.insert(id, strategies[idx].decide(&p));
            }
        }
        world.step(&actions);
    }

    let (mut a, mut b) = (0, 0);
    for agent in world.agents.values() {
        if agent.strategy_idx == strat_a { a += agent.segments; }
        else { b += agent.segments; }
    }
    (a, b)
}

struct Tournament {
    world: World,
    strategies: Vec<Box<dyn Strategy>>,
    agent_strategies: BTreeMap<u32, usize>,
}

impl Tournament {
    fn new(config: Config, agents_per_strategy: usize, seed: u64) -> Self {
        let strategies = all_strategies();
        let mut world = World::with_seed(config, seed);
        let mut agent_strategies = BTreeMap::new();

        for (idx, _) in strategies.iter().enumerate() {
            for _ in 0..agents_per_strategy {
                agent_strategies.insert(world.spawn_agent(idx), idx);
            }
        }
        for _ in 0..30 { world.spawn_food(); }

        Self { world, strategies, agent_strategies }
    }

    fn step(&mut self) {
        let mut actions = BTreeMap::new();
        for (&id, &idx) in &self.agent_strategies {
            if let Some(p) = self.world.get_perception(id) {
                actions.insert(id, self.strategies[idx].decide(&p));
            }
        }
        self.world.step(&actions);
    }

    fn stats(&self) -> Vec<(String, u32, usize, usize)> {
        let mut by_strat: BTreeMap<usize, (u32, usize, usize)> = BTreeMap::new();
        for idx in 0..self.strategies.len() {
            by_strat.insert(idx, (0, 0, 0));
        }
        for agent in self.world.agents.values() {
            let e = by_strat.get_mut(&agent.strategy_idx).unwrap();
            e.0 += agent.segments;
            if agent.alive { e.1 += 1; } else { e.2 += 1; }
        }
        let mut result: Vec<_> = self.strategies.iter().enumerate()
            .map(|(i, s)| {
                let (segs, alive, dead) = by_strat[&i];
                (s.name().to_string(), segs, alive, dead)
            })
            .collect();
        result.sort_by(|a, b| b.1.cmp(&a.1));
        result
    }
}

fn main() {
    println!("=== Cleave Tournament ===\n");

    println!("--- Full Tournament (3 agents each, 2000 ticks) ---");
    let mut t = Tournament::new(rps_config(), 3, 1);
    for _ in 0..2000 { t.step(); }

    println!("{:<18} {:>8} {:>6} {:>6}", "Strategy", "Segments", "Alive", "Dead");
    println!("{}", "-".repeat(44));
    for (name, segs, alive, dead) in t.stats() {
        println!("{:<18} {:>8} {:>6} {:>6}", name, segs, alive, dead);
    }

    println!("\n=== New Strategies vs RPS Triangle ===\n");
    let new_strats = [(6, "Adaptive"), (7, "Bully"), (8, "GenerousTFT"), (9, "SuspiciousTFT"), (10, "Scavenger")];
    let rps_strats = [(0, "Loner"), (1, "Coop"), (2, "Defect")];

    let mut seed = 100u64;
    for (new_idx, new_name) in new_strats {
        let mut wins = 0;
        for (rps_idx, rps_name) in rps_strats {
            let (a, b) = run_matchup(new_idx, rps_idx, 5, 1500, seed);
            seed += 1;
            let winner = if a > b { wins += 1; new_name } else { rps_name };
            println!("  {} vs {}: {} wins ({} vs {})", new_name, rps_name, winner, a, b);
        }
        println!("  -> {}/3 wins\n", wins);
    }

    println!("=== RPS Triangle Verification ===\n");
    for (i, (name, a, b)) in [("Coop > Loner", 1, 0), ("Defect > Coop", 2, 1), ("Loner > Defect", 0, 2)].iter().enumerate() {
        let (seg_a, seg_b) = run_matchup(*a, *b, 5, 1000, 200 + i as u64);
        let ok = seg_a > seg_b;
        println!("{}: {} ({} vs {}) {}", name, if ok { "✓" } else { "✗" }, seg_a, seg_b, if ok { "" } else { "BROKEN" });
    }
}
